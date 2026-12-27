import { test, expect } from "bun:test";
import { mkdtemp, rm, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Gate, actions, shell, type Patch } from "./actions";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";

test("correlated approval, exact grants, denial and disconnect", async () => {
  const gate = new Gate(),
    controller = new AbortController();
  let token = "";
  const ask = (key: string) =>
    gate.ask(
      1,
      controller.signal,
      (e) => {
        if (e.type === "permission") token = String(e.permission);
      },
      key,
      key,
      "purpose",
      "explanation",
    );
  const p = ask("one");
  gate.decide(2, token, "once");
  gate.decide(1, "wrong", "once");
  gate.decide(1, token, "explain");
  gate.decide(1, token, "session");
  await p;
  await ask("one");
  const denied = ask("two");
  gate.decide(1, token, "deny");
  await expect(denied).rejects.toThrow();
  gate.reset();
  const pending = ask("one");
  controller.abort();
  await expect(pending).rejects.toThrow();
});
test("write snapshots only the approved change and rejects paths outside root", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-test-"));
  try {
    const gate = new Gate(),
      patches = new Map<string, Patch>();
    const { write } = actions(
      root,
      1,
      new AbortController().signal,
      gate,
      (e) => {
        if (e.type === "permission")
          gate.decide(1, String(e.permission), "once");
      },
      patches,
    );
    await writeFile(join(root, "example"), "user change\n");
    await write.execute(
      { path: "example", content: "user change\nnew\n" },
      { root },
    );
    expect(patches.get("example")?.added).toBe(1);
    expect(patches.get("example")?.patch).toContain("+new");
    expect(await readFile(join(root, "example"), "utf8")).toBe(
      "user change\nnew\n",
    );
    await expect(
      write.execute({ path: "../outside", content: "invalid" }, { root }),
    ).rejects.toThrow();
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
test("abort waits for the shell process group", async () => {
  const controller = new AbortController();
  const running = shell(tmpdir(), "sleep 20", controller.signal);
  setTimeout(() => controller.abort(), 50);
  await expect(running).rejects.toThrow();
});
test("JSON Lines subprocess uses launch directory and fails closed", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-protocol-"));
  const child = spawn(
    process.execPath,
    [join(import.meta.dir, "../orbit.ts")],
    {
      env: {
        ...process.env,
        ORBIT_ROOT: root,
        ORBIT_TOOLS: "1",
        ORBIT_HISTORY: "0",
        AICREDITS_API_KEY: "",
      },
    },
  );

  const exited = new Promise((resolve) => child.on("exit", resolve));
  const lines = createInterface({ input: child.stdout })[
    Symbol.asyncIterator
  ]();
  const send = (type: string, body = {}) =>
    child.stdin.write(JSON.stringify({ v: 1, type, ...body }) + "\n");
  async function until(type: string) {
    for (let i = 0; i < 30; i++) {
      const line = await lines.next();
      if (line.done) throw Error("EOF");
      const e = JSON.parse(line.value);
      expect(e.v).toBe(1);
      if (e.type === type) return e;
    }
    throw Error("No event");
  }
  try {
    send("initialize");
    await until("ready");
    send("submit", { id: 1, text: "!pwd" });
    const p = await until("permission");
    send("decide", { id: 1, permission: p.permission, decision: "once" });
    expect((await until("delta")).text.trim()).toBe(root);
    await until("done");
    send("submit", { id: 2, text: "!sleep 20" });
    const sleep = await until("permission");
    send("decide", { id: 2, permission: sleep.permission, decision: "once" });
    await until("resolved");
    send("cancel", { id: 2 });
    expect((await until("cancelled")).id).toBe(2);
    send("submit", { id: 3, text: "!touch denied" });
    const blocked = await until("permission");
    send("decide", { id: 3, permission: blocked.permission, decision: "deny" });
    await until("error");
    send("submit", { id: 4, text: "!touch closed" });
    await until("permission");
    child.stdin.end();
    await exited;
    for (const file of ["denied", "closed"])
      expect(await Bun.file(join(root, file)).exists()).toBe(false);
  } finally {
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});

test("SDK streaming through runAgent returns real tool result and cache totals", async () => {
  const root = await mkdtemp(join(tmpdir(), "orbit-stream-"));
  await writeFile(join(root, "input.txt"), "fixture value");
  const child = spawn(
    process.execPath,
    [
      "--preload",
      join(import.meta.dir, "stream.fixture.ts"),
      join(import.meta.dir, "../orbit.ts"),
    ],
    {
      env: {
        ...process.env,
        ORBIT_ROOT: root,
        ORBIT_TOOLS: "0",
        ORBIT_HISTORY: "0",
        AICREDITS_API_KEY: "offline-fixture",
        ORBIT_USD_PER_MTOK: "1,2,3,4",
      },
    },
  );
  try {
    child.stdin.write('{"v":1,"type":"submit","id":1,"text":"read input"}\n');
    const events = [];
    for await (const line of createInterface({ input: child.stdout })) {
      const e = JSON.parse(line);
      events.push(e);
      if (e.type === "done" || e.type === "error") break;
    }
    expect(events.at(-1)?.type).toBe("done");
    expect(events.find((e) => e.type === "result")?.ok).toBe(true);
    expect(events.find((e) => e.type === "delta")?.text).toBe("Visible answer");
    const usage = events.filter((e) => e.type === "usage").at(-1).usage;
    expect(usage.input).toBe(52);
    expect(usage.cached).toBe(8);
    expect(usage.output).toBe(10);
    expect(usage.used).toBe(31);
    expect(usage.cost).toBeCloseTo(0.0001, 7);
  } finally {
    child.stdin.end();
    child.kill();
    await rm(root, { recursive: true, force: true });
  }
});
