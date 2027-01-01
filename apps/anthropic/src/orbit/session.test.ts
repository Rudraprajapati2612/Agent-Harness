import { test, expect } from "bun:test";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { AgentState } from "../agent/state";
import { fresh, commitDialogue, restoreDialogue } from "./session";

test("max_tokens without visible text commits once without private or tool blocks", () => {
  const data = fresh(),
    s = new AgentState("question");
  s.recordAssistant({
    stop_reason: "max_tokens",
    content: [
      { type: "thinking", thinking: "private", signature: "secret" },
      {
        type: "tool_use",
        id: "pending",
        name: "read_file",
        caller: { type: "direct" },
        input: { path: "private.ts" },
      },
    ],
  });
  expect(commitDialogue(data, s, "", "max_tokens")).toBe(true);
  expect(commitDialogue(data, s, "", "max_tokens")).toBe(false);
  expect(data.messages).toHaveLength(2);
  expect(data.messages[1]).toMatchObject({
    incomplete: true,
    text: "",
    reason: "max_tokens",
  });
  expect(JSON.stringify(data)).not.toContain("private");
  const next = new AgentState("continue");
  restoreDialogue(data, next);
  expect(JSON.stringify(next.messages)).toContain("max_tokens");
  expect(next.messages).toHaveLength(1);
});
test("end_turn and old visible dialogue retain the same pair format", () => {
  const data = fresh();
  commitDialogue(data, new AgentState("one"), "done", "end_turn");
  expect(data.messages).toEqual([
    { user: true, text: "one" },
    { user: false, text: "done" },
  ]);
  const next = new AgentState("two");
  restoreDialogue(JSON.parse(JSON.stringify(data)), next);
  expect(JSON.stringify(next.messages)).toContain("done");
});
test("bounded replay retains cutoff and redacts credential assignments", () => {
  const data = fresh();
  commitDialogue(
    data,
    new AgentState("question"),
    "password=hidden\n" + "a".repeat(50000),
    "max_tokens",
  );
  expect(JSON.stringify(data)).not.toContain("hidden");
  const next = new AgentState("continue");
  restoreDialogue(data, next);
  expect(JSON.stringify(next.messages)).toContain("max_tokens");
  expect(data.messages[1]!.text.length).toBeGreaterThan(49000);
});

test("offline SDK cutoff, disk resume and follow-up make exactly three provider calls", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-resume-"));
  await writeFile(join(root, "input.txt"), "fixture value");
  const child = spawn(
    process.execPath,
    [
      "--no-env-file",
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      env: {
        HOME: root,
        PATH: process.env.PATH,
        ORBIT_ROOT: root,
        ORBIT_HISTORY: "1",
        ORBIT_FIXTURE_CUTOFF: "1",
        ORBIT_OUTPUT_CONTINUATION: "0",
        ORBIT_CONTEXT_DIAGNOSTICS: "1",
        AICREDITS_API_KEY: "offline-fixture",
      },
    },
  );
  const lines = createInterface({ input: child.stdout })[
    Symbol.asyncIterator
  ]();
  const logs = createInterface({ input: child.stderr })[Symbol.asyncIterator]();
  const send = (data: object) =>
    child.stdin.write(JSON.stringify({ v: 1, ...data }) + "\n");
  async function until(type: string) {
    for (let i = 0; i < 30; i++) {
      const line = await lines.next();
      if (line.done) throw Error("EOF");
      const e = JSON.parse(line.value);
      if (e.type === type) return e;
      if (e.type === "error") throw Error(e.text);
    }
    throw Error("No event");
  }
  try {
    send({ type: "initialize" });
    const { session } = await until("ready");
    send({ type: "submit", id: 1, text: "read input" });
    expect((await until("error")).text).toContain("max_tokens");
    expect(JSON.parse((await logs.next()).value!)).toMatchObject({
      incompleteSaved: 1,
      persistence: "saved",
    });
    send({ type: "resume", session });
    const { messages } = await until("history");
    expect(messages).toHaveLength(2);
    expect(messages[1]).toMatchObject({
      text: "input.txt:1 partial claim",
      incomplete: true,
      reason: "max_tokens",
    });
    expect(JSON.stringify(messages)).not.toContain("fixture value");
    await until("ready");
    send({ type: "submit", id: 2, text: "explain" });
    let usage;
    for (let i = 0; i < 20; i++) {
      const e = JSON.parse((await lines.next()).value!);
      if (e.type === "usage") usage = e.usage;
      if (e.type === "error") throw Error(e.text);
      if (e.type === "done") break;
    }
    expect(usage).toMatchObject({
      requests: 3,
      cached: 12,
      cacheWrite: 6,
      input: 78,
      peak: 31,
      resets: 0,
    });
    const path = join(
      root,
      ".local",
      "state",
      "orbit",
      new Bun.CryptoHasher("sha256").update(root).digest("hex"),
    );
    const saved = await Bun.file(join(path, session + ".json")).json();
    expect(saved.requestUsage).toHaveLength(3);
    expect(saved.requestUsage[2]).toMatchObject({
      request: 3,
      iteration: 1,
      uncachedInput: 20,
      cacheRead: 4,
      cacheWrite: 2,
      output: 5,
      cacheEnabled: true,
    });
    const files = await Array.fromAsync(
      new Bun.Glob("*.json").scan(join(path, "diagnostics")),
    );
    expect(files).toHaveLength(2);
    for (const name of files) {
      const text = await Bun.file(join(path, "diagnostics", name)).text();
      expect(JSON.parse(text).requests[0]).toMatchObject({
        actualInput: 26,
        cacheRead: 4,
        cacheWrite: 2,
      });
      for (const secret of [
        "input.txt",
        "fixture value",
        "private",
        "offline-fixture",
      ])
        expect(text).not.toContain(secret);
    }
    expect(
      JSON.parse((await logs.next()).value!).previousFindingsRestored,
    ).toBe(1);
    // The V2 schema had no checkpoint fields. Exercise the on-disk loader too.
    const legacy = fresh();
    legacy.messages = [
      { user: true, text: "old question" },
      { user: false, text: "old answer" },
    ];
    const dir = new Bun.CryptoHasher("sha256").update(root).digest("hex");
    await writeFile(
      join(root, ".local", "state", "orbit", dir, legacy.session + ".json"),
      JSON.stringify(legacy),
    );
    send({ type: "resume", session: legacy.session });
    expect((await until("history")).messages).toEqual(legacy.messages);
  } finally {
    child.stdin.end();
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});

test("context rejection reports size, persists safe diagnostics and restores visible findings", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-budget-"));
  await writeFile(join(root, "input.txt"), "fixture value");
  const child = spawn(
    process.execPath,
    [
      "--no-env-file",
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      env: {
        HOME: root,
        PATH: process.env.PATH,
        ORBIT_ROOT: root,
        ORBIT_FIXTURE_BUDGET: "1",
        ORBIT_MAX_CONTEXT_RESETS: "1",
        AICREDITS_API_KEY: "offline-fixture",
      },
    },
  );
  const lines = createInterface({ input: child.stdout })[
    Symbol.asyncIterator
  ]();
  const send = (data: object) =>
    child.stdin.write(JSON.stringify({ v: 1, ...data }) + "\n");
  async function until(type: string) {
    for (let i = 0; i < 60; i++) {
      const line = await lines.next();
      if (line.done) throw Error("EOF");
      const e = JSON.parse(line.value);
      if (e.type === type) return e;
      if (e.type === "error") throw Error(e.text);
    }
    throw Error("Missing event");
  }
  try {
    send({ type: "initialize" });
    const { session } = await until("ready");
    send({ type: "submit", id: 1, text: "read input" });
    const rejection = await until("error");
    expect(rejection.text).toMatch(/context_budget .*rejected \d+ \/ 26880/);
    const dir = join(
      root,
      ".local",
      "state",
      "orbit",
      new Bun.CryptoHasher("sha256").update(root).digest("hex"),
      "diagnostics",
    );
    const files = await Array.fromAsync(new Bun.Glob("*.json").scan(dir));
    expect(files).toHaveLength(2);
    const raw = await Bun.file(
      join(
        dir,
        files.find((f) => f.endsWith("-failure.json"))!,
      ),
    ).text();
    const failure = JSON.parse(raw);
    expect(failure).toMatchObject({
      guard: "append",
      availableInput: 26880,
      config: { dynamic: true, diagnostics: true },
      resets: 1,
    });
    expect(failure.components.opaque).toBeGreaterThan(26880);
    expect(failure.estimatedInput).toBeGreaterThan(26880);
    for (const secret of [
      "fixture value",
      "input.txt",
      "offline-fixture",
      "private",
      "partial claim",
    ])
      expect(raw).not.toContain(secret);
    send({ type: "resume", session });
    const { messages } = await until("history");
    expect(messages[0].text).toBe("read input");
    expect(messages[1].reason).toBe("context_budget");
    expect(messages[1].text).toContain("input.txt:1 partial claim");
    expect(JSON.stringify(messages)).not.toContain("private");
    await until("ready");
    send({ type: "submit", id: 2, text: "continue" });
    await until("done");
  } finally {
    child.stdin.end();
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});

test("streamed continuation joins the same message and persists one complete answer", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-continued-"));
  await writeFile(join(root, "input.txt"), "fixture value");
  const child = spawn(
    process.execPath,
    [
      "--no-env-file",
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      env: {
        HOME: root,
        PATH: process.env.PATH,
        ORBIT_ROOT: root,
        ORBIT_HISTORY: "1",
        ORBIT_FIXTURE_CONTINUE: "1",
        ORBIT_CONTEXT_DIAGNOSTICS: "1",
        AICREDITS_API_KEY: "offline-fixture",
      },
    },
  );
  try {
    child.stdin.write(
      JSON.stringify({ v: 1, type: "submit", id: 1, text: "read input" }) +
        "\n",
    );
    const events = [];
    for await (const line of createInterface({ input: child.stdout })) {
      const e = JSON.parse(line);
      events.push(e);
      if (e.type === "done" || e.type === "error") break;
    }
    expect(events.at(-1)?.type).toBe("done");
    expect(
      events.some(
        (e) => e.type === "phase" && e.label.includes("Continuing response 1"),
      ),
    ).toBe(true);
    expect(events.some((e) => e.usage?.upcoming && e.usage.reserved)).toBe(
      true,
    );
    const deltas = events.filter((e) => e.type === "delta");
    expect(new Set(deltas.map((e) => e.message)).size).toBe(1);
    const answer = "input.txt:1 partial claim completed.";
    expect(deltas.map((e) => e.text).join("")).toBe(answer);
    const path = join(
      root,
      ".local",
      "state",
      "orbit",
      new Bun.CryptoHasher("sha256").update(root).digest("hex"),
    );
    const files = await Array.fromAsync(new Bun.Glob("*.json").scan(path));
    expect(files).toHaveLength(1);
    const session = await Bun.file(join(path, files[0]!)).json();
    expect(session.messages).toHaveLength(2);
    expect(session.messages[1]).toEqual({ user: false, text: answer });
    expect(session.requestUsage.map((r: { stop: string }) => r.stop)).toEqual([
      "tool_use",
      "max_tokens",
      "end_turn",
    ]);
    expect(session.requestUsage[2].phase).toBe("continuation");
    expect(session.usage.tools).toBe(1);
  } finally {
    child.stdin.end();
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});
