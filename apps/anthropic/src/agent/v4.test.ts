import { test, expect, afterAll } from "bun:test";
import { mkdtemp, writeFile, rename, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { contextConfig, GATEWAY, MODEL } from "../ContextManager/config";
import { Estimator } from "../ContextManager/estimator";
import { rollCache } from "../ContextManager/cache";
import { ContextManager } from "../ContextManager/manager";
import { RepositoryIndex } from "../retrieval/repository";
import { executeCall } from "../tools/core/executor";
import { schedule } from "../tools/core/schedule";
import { numbered, citations } from "../tools/filesystem/citations";
import { capabilities, decide } from "./policy";
import { runAgent } from "./agent";

const root = await mkdtemp(join(tmpdir(), "orbit-v4-"));
afterAll(() => rm(root, { recursive: true, force: true }));
const config = contextConfig({});
const call = (id: string, name: string, input = {}) => ({
  id,
  name,
  input,
  type: "tool_use" as const,
  caller: { type: "direct" as const },
});
test("provider controls fail closed on unknown route and cache can be removed", () => {
  expect(capabilities(GATEWAY, MODEL).disableThinking).toBe(true);
  expect(capabilities("other", MODEL).disableThinking).toBe(false);
  expect(capabilities(GATEWAY, "other").cacheSlots).toBe(0);
  const r = {
    system: [
      {
        type: "text" as const,
        text: "a",
        cache_control: { type: "ephemeral" as const },
      },
    ],
    tools: [],
    messages: [],
  };
  expect(rollCache(r, 0)).toEqual([]);
  expect(JSON.stringify(r)).not.toContain("cache_control");
});
test("cold calibrated estimates recover historical undercounts", async () => {
  const csv = await Bun.file(
    join(import.meta.dir, "../../../../docs/orbit-v4/requests.csv"),
  ).text();
  const rows = csv.trim().split("\n").slice(1);
  expect(rows).toHaveLength(46);
  const model = new Estimator();
  let error = 0;
  for (const row of rows) {
    const [, , size, input] = row.split(",");
    const actual = Number(input),
      estimate = model.estimate(Number(size));
    error += Math.abs(estimate - actual) / actual;
    expect(estimate + 2048).toBeGreaterThanOrEqual(actual);
  }
  expect(error / rows.length).toBeLessThan(0.05);
  for (let i = 0; i < 40; i++) model.observe(10000, 15000);
  expect(model.snapshot().ratios).toHaveLength(24);
  expect(model.factor).toBeGreaterThan(1.3);
});
test("coverage is reversible and pending objectives override pressure", () => {
  const x = {
    complete: false,
    missing: false,
    failed: false,
    repeated: 0,
    stalled: 0,
    pressure: false,
    covered: false,
    gaps: 0,
    final: false,
  };
  expect(decide({ ...x, complete: true })).toBe("objectives satisfied");
  expect(
    decide({ ...x, missing: true, pressure: true, covered: true }),
  ).toBeUndefined();
  expect(decide({ ...x, covered: true, stalled: 2 })).toBe(
    "stalled investigation",
  );
  expect(decide({ ...x, covered: true, pressure: true })).toBe(
    "budget pressure",
  );
  expect(decide({ ...x, covered: true, gaps: 1 })).toBeUndefined();
  expect(decide({ ...x, repeated: 2 })).toBe("repeated reads");
});
test("multiple cutoffs preserve Markdown and stop on echo", async () => {
  let n = 0;
  const seen: string[] = [];
  const r = await runAgent({
    root,
    task: "show code",
    config: { ...config, continuations: 3 },
    send: async (req) => {
      seen.push(JSON.stringify(req));
      const text = [
        "## Result\n~~~ts\n",
        "const x = 1;",
        "## Result\n~~~ts\nconst x = 1;",
      ][n++]!;
      return {
        stop_reason: "max_tokens",
        content: [{ type: "text", text, citations: null }],
      };
    },
  });
  expect(n).toBe(3);
  expect(r.reason).toBe("max_tokens");
  expect(r.output).toBe("## Result\n~~~ts\nconst x = 1;");
  expect(seen[2]).toContain("openFence");
  expect(seen[2]).toContain("disabled");
  expect(seen[2]!.split("Generation stopped")).toHaveLength(2);
});
test("timeout and session cap bound sends", async () => {
  await expect(
    runAgent({
      root,
      task: "timeout",
      config: { ...config, timeout: 10 },
      send: () => new Promise(() => {}),
    }),
  ).rejects.toThrow("Model request failed");
  let sent = false;
  const r = await runAgent({
    root,
    task: "budget",
    config: { ...config, sessionTokens: 1 },
    send: async () => {
      sent = true;
      throw Error();
    },
  });
  expect(sent).toBe(false);
  expect(r.reason).toBe("session_budget");
});
test("numbered CRLF, empty and no trailing newline", () => {
  expect(numbered("🚲\r\n\r\nx", 62)).toBe("62: 🚲\n63: \n64: x");
  expect(numbered("one\n", 3)).toBe("3: one\n");
  expect(numbered("", 1)).toBe("");
});
test("overlapping pages reuse only delivered lines and verify citations", async () => {
  const path = "file.ts";
  await writeFile(
    join(root, path),
    Array.from(
      { length: 150 },
      (_, i) => "const line" + (i + 1) + " = true;",
    ).join("\n"),
  );
  const m = await ContextManager.initialize({
    root,
    task: "inspect file.ts",
    config,
  });
  m.startRun();
  m.build();
  for (const [id, offset, limit] of [
    ["a", 1, 100],
    ["b", 20, 31],
    ["c", 80, 71],
  ] as const) {
    const c = call(id, "read_file", { path, offset, limit });
    const r = await executeCall(m.toolContext, c);
    expect(r.content.startsWith("const line" + offset + " ")).toBe(true);
    m.recordTurn([c], [r]);
    const wire = JSON.stringify(m.build().messages.at(-1));
    if (id !== "a") expect(wire).toContain("unchanged");
    if (id === "c") {
      expect(wire).toContain("101: const line101");
      expect(wire).not.toContain("100: const line100");
    }
  }
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(2);
  expect(
    citations("file.ts:1-100 file.ts#L122 file.ts:151", m.state.evidence).map(
      (x) => x.verified,
    ),
  ).toEqual([true, true, false]);
  const restored = await m.registry
    .get("read_evidence")
    .execute({ id: "b" }, m.toolContext);
  expect(restored).toContain("20: const line20");
  await writeFile(join(root, path), "new");
  expect(
    await m.registry.get("read_evidence").execute({ id: "a" }, m.toolContext),
  ).toContain("stale");
  expect(citations("file.ts:2", m.state.evidence)[0]?.verified).toBe(false);
});
test("incremental index follows external edits and renames", async () => {
  const name = join(root, "foo.ts");
  await writeFile(name, "one\nHELLO");
  const index = await RepositoryIndex.create(root);
  expect((await RepositoryIndex.create(root)).reused).toBeGreaterThan(0);
  expect(
    [
      ...index.search("content", "hello", undefined, true, {
        ignoreCase: true,
        extension: "ts",
        exact: true,
      }),
    ][0]?.line,
  ).toBe(2);
  await writeFile(name, "bye");
  await rename(name, join(root, "bar.ts"));
  await index.refresh();
  expect([...index.search("content", "bye")][0]?.path).toBe("bar.ts");
  expect([...index.search("content", "HELLO")]).toHaveLength(0);
  await rm(join(root, "bar.ts"));
  await index.refresh();
  expect([...index.search("content", "bye")]).toHaveLength(0);
});
test("ordered reads overlap, mutations fence batches and abort stops scheduling", async () => {
  let active = 0,
    peak = 0;
  const calls = ["read_file", "list_files", "write_file", "read_file"].map(
    (n, i) => call(String(i), n),
  );
  const run = async (c: (typeof calls)[number]) => {
    if (c.name === "write_file") expect(active).toBe(0);
    peak = Math.max(peak, ++active);
    await Bun.sleep(c.id === "0" ? 15 : 1);
    active--;
    return {
      id: c.id,
      name: c.name,
      content: "",
      isError: false,
      durationMs: 1,
      metadata: { truncated: false, retrievable: false },
    };
  };
  const result = await schedule(calls, config, (c) =>
    run(c as (typeof calls)[number]),
  );
  expect(peak).toBe(2);
  expect(result.map((r) => r.id)).toEqual(["0", "1", "2", "3"]);
  await expect(
    schedule(
      calls,
      config,
      async () => {
        throw Error();
      },
      AbortSignal.abort(),
    ),
  ).rejects.toThrow();
});
test("a partially reviewed test suite blocks synthesis until the missing page arrives", async () => {
  const path = "sample.test.ts";
  await writeFile(join(root, path), "a\nb\nc");
  const m = await ContextManager.initialize({
    root,
    task: "compare against existing tests",
    config,
  });
  const { testCoverage } = await import("./policy");
  const page = async (offset: number) =>
    executeCall(
      m.toolContext,
      call(String(offset), "read_file", { path, offset, limit: 1 }),
    );
  const pages = [await page(1), await page(3)];
  expect(testCoverage(m.state.task, pages)).toBe(false);
  pages.push(await page(2));
  expect(testCoverage(m.state.task, pages)).toBe(true);
});
test("duplicate tool IDs fail before any execution", async () => {
  const c = call("same", "read_file", { path: "file.ts" });
  const r = await runAgent({
    root,
    task: "read",
    send: async () => ({ stop_reason: "tool_use", content: [c, c] }),
  });
  expect(r.reason).toBe("invalid_tool_call");
  expect(r.state.executions).toHaveLength(0);
});
test("stale evidence is replaced in the wire copy after an external edit", async () => {
  const path = "changed.ts";
  await writeFile(join(root, path), "old value to retire");
  const m = await ContextManager.initialize({
    root,
    task: "inspect changed.ts",
    config,
  });
  m.startRun();
  m.build();
  const c = call("old", "read_file", { path });
  m.recordTurn([c], [await executeCall(m.toolContext, c)]);
  await writeFile(join(root, path), "new");
  await m.validateSources();
  const serialized = JSON.stringify(m.build().messages);
  expect(serialized).not.toContain("old value to retire");
  expect(serialized).toContain("stale");
  expect(m.state.executions[0]!.content).toBe("old value to retire");
});
test("a tool request during provisional synthesis reopens investigation", async () => {
  const m = await ContextManager.initialize({
    root,
    task: "inspect source",
    config,
  });
  m.startRun();
  m.build();
  for (let i = 1; i <= 4; i++) {
    const path = "source" + i + ".ts";
    await writeFile(join(root, path), "source " + i);
    const c = call(String(i), "read_file", { path });
    m.recordTurn([c], [await executeCall(m.toolContext, c)]);
    const req = m.build();
    if (i === 3) {
      expect(m.state.phase).toBe("synthesis");
      expect(req.tool_choice).toBeUndefined();
    }
  }
  expect(m.state.phase).toBe("investigation");
  expect(m.state.gaps).toBe(1);
});
test("in-flight provider cancellation interrupts an uncooperative sender", async () => {
  const m = await ContextManager.initialize({ root, task: "wait", config });
  const controller = new AbortController();
  await expect(
    runAgent({
      root,
      task: "wait",
      interactive: {
        manager: m,
        signal: controller.signal,
        execute: (_, run) => run(),
      },
      send: async () => {
        setTimeout(() => controller.abort(), 5);
        return new Promise(() => {});
      },
    }),
  ).rejects.toThrow();
  expect(m.state.traces[0]?.termination).toBe("cancelled");
});
test("reset skips invalid pairs and keeps intact neighbors, with fresh evidence first", async () => {
  const m = await ContextManager.initialize({
    root,
    task: "check files",
    config,
    measure: (req) =>
      req.messages.length >= 7
        ? 30000
        : Math.ceil(JSON.stringify(req).length / 3),
  });
  m.startRun();
  m.build();
  for (const path of ["before.ts", "invalid.ts", "after.ts"]) {
    await writeFile(join(root, path), "export const value = true;");
    const c = call(path, "read_file", { path });
    m.recordTurn([c], [await executeCall(m.toolContext, c)]);
    if (path === "after.ts") m.state.evidence.invalidate("invalid.ts");
    const r = m.build();
    if (path === "after.ts") {
      const pairs = JSON.stringify(r.messages.slice(1));
      expect(pairs).toContain("before.ts");
      expect(pairs).toContain("after.ts");
      expect(pairs).not.toContain("invalid.ts");
      expect(m.state.resets).toBe(1);
    }
  }
});
test("cost controls, small output requests, provider counts and final request invariant", async () => {
  const m = await ContextManager.initialize({ root, task: "briefly", config });
  m.startRun();
  const req = { ...m.build(), model: MODEL, max_tokens: config.output };
  const estimate = m.preflight(req, "standalone");
  m.applyCount(estimate, req);
  expect(req.max_tokens).toBe(2048);
  expect(estimate + config.margin + req.max_tokens).toBeLessThanOrEqual(
    config.window,
  );
  expect(() => m.applyCount(config.input + 1, req)).toThrow();
  expect(() =>
    m.preflight({ ...req, system: "x".repeat(100000) }, "redacted"),
  ).toThrow();
  const { allocation } = await import("./policy");
  const old = process.env.ORBIT_USD_PER_MTOK;
  try {
    process.env.ORBIT_USD_PER_MTOK = "1,10,1,1";
    m.state.config.sessionUSD = 0.01;
    expect(allocation(m.state, 1000, config.input)).toBe(900);
  } finally {
    delete m.state.config.sessionUSD;
    if (old === undefined) delete process.env.ORBIT_USD_PER_MTOK;
    else process.env.ORBIT_USD_PER_MTOK = old;
  }
});
