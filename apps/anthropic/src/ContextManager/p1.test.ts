// Preserve the original opt-in matrix for historical fixtures.
const contextConfig = (env: Record<string, string | undefined>) =>
  defaults({ ORBIT_PROFILE: "legacy", ...env });
import { test, expect, afterAll } from "bun:test";
import type Anthropic from "@anthropic-ai/sdk";
import { mkdtemp, rm, writeFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  contextConfig as defaults,
  GATEWAY,
  MODEL,
  requestOutput,
} from "./config";
import { ContextManager } from "./manager";
import { BudgetExceeded, estimateTokens } from "./budget";
import { validatePairs } from "./assembler";
import { executeCall } from "../tools/core/executor";
import { formatResult } from "../tools/core/format";
import { runAgent } from "../agent/agent";
import { fresh, restoreDialogue } from "../orbit/session";
const dir = await mkdtemp(join(tmpdir(), "orbit-p1-"));
const root = join(dir, "repo");
await mkdir(root);
const small = "  export function verifyLogin() {\r\n    return '🚲';\r\n}\r\n";
const big = Array.from({ length: 920 }, (_, i) => "  value " + (i + 1) + "\n");
const files: Record<string, string> = {
  "AGENTS.md": "Never change permissions",
  "main.ts": small,
  "big.ts": big.join(""),
  empty: "",
  "long.ts": "x".repeat(16000),
  "match.ts": "ignore\n   target target\nnext\n",
  "auth.ts": "export const AuthToken = true;\n" + "a".repeat(3000),
  "other.ts": "b".repeat(3000),
};
for (const [p, s] of Object.entries(files)) await writeFile(join(root, p), s);
afterAll(() => rm(dir, { recursive: true, force: true }));
const lines = { ORBIT_LINE_READS: "1" },
  filter = { ORBIT_FILTER_TOOLS: "1" },
  dynamic = { ORBIT_DYNAMIC_CONTEXT: "1" },
  relevance = { ORBIT_RELEVANCE: "1" };
const all = {
  ...lines,
  ...filter,
  ...dynamic,
  ...relevance,
  ORBIT_CONTEXT_DIAGNOSTICS: "1",
};
const caps = {
  ORBIT_VERIFIED_ROUTE: GATEWAY + "/v1/messages#" + MODEL,
  ORBIT_VERIFIED_WINDOW: "65536",
  ORBIT_VERIFIED_OUTPUT: "8192",
};
function manager(
  task: string,
  env: Record<string, string> = all,
  budget?: number,
) {
  return ContextManager.initialize({
    root,
    task,
    config: contextConfig(env),
    budget,
  });
}
function call(
  id: string,
  input: unknown,
  name = "read_file",
): Anthropic.ToolUseBlock {
  return { type: "tool_use", caller: { type: "direct" }, id, name, input };
}
async function tool(
  m: ContextManager,
  input: unknown,
  name = "read_file",
  opaque = false,
) {
  const c = call("r" + m.state.executions.length, input, name);
  const r = await executeCall(m.toolContext, c, m.registry);
  const a: Anthropic.ContentBlock[] = opaque
    ? [{ type: "thinking", thinking: "opaque fixture", signature: "signed" }, c]
    : [c];
  m.recordTurn(a, [r]);
  return r;
}
function wire(m: ContextManager) {
  return JSON.stringify(m.build().messages);
}
test("budget caps are verified separately and bound to the exact route", () => {
  expect(contextConfig({}).input).toBe(26880);
  expect(() => contextConfig({ ORBIT_EXPANDED_CONTEXT: "1" })).toThrow();
  expect(() =>
    contextConfig({
      ...caps,
      ORBIT_VERIFIED_ROUTE: "different",
      ORBIT_EXPANDED_OUTPUT: "1",
    }),
  ).toThrow();
  expect(contextConfig({ ...caps, ORBIT_EXPANDED_OUTPUT: "1" }).input).toBe(
    22784,
  );
  expect(contextConfig({ ...caps, ORBIT_EXPANDED_CONTEXT: "1" }).input).toBe(
    59392,
  );
  expect(
    contextConfig({
      ...caps,
      ORBIT_EXPANDED_CONTEXT: "1",
      ORBIT_EXPANDED_OUTPUT: "1",
    }).input,
  ).toBe(55296);
  expect(() => contextConfig({ ...caps, AGENT_BUDGET: "65537" })).toThrow();
});
test("simple request keeps mandatory instructions and schemas without navigation", async () => {
  const m = await manager("What is 2+2?", dynamic);
  const r = m.build();
  expect(r.system).toContain("Never change permissions");
  expect(r.system).not.toContain("top_level_files");
  expect(r.tools.length).toBeGreaterThan(0);
  expect(wire(m)).not.toContain("navigation hints");
  expect(wire(m)).toContain("What is 2+2?");
});
test("inventory and multi-objective investigations get different context", async () => {
  const inventory = await manager("How many files are present?", dynamic);
  expect(wire(inventory)).toContain("groups");
  expect(wire(inventory)).not.toContain("candidates");
  const m = await manager(
    "List modules and investigate verifyLogin implementation errors",
  );
  expect(wire(m)).toContain("groups");
  expect(wire(m)).toContain("candidates");
  expect(wire(m)).toContain("main.ts");
});
test("follow-up keeps antecedent, earlier constraints and drops unrelated history", async () => {
  const d = fresh();
  d.messages = [
    { user: true, text: "Never edit this project" },
    { user: false, text: "ok" },
    { user: true, text: "unrelated weather" },
    { user: false, text: "warm" },
    { user: true, text: "review" },
    {
      user: false,
      text: "Possible defect",
      incomplete: true,
      reason: "max_tokens",
    },
  ];
  const m = await manager("Explain those findings");
  restoreDialogue(d, m.state);
  const x = wire(m);
  expect(x).toContain("Possible defect");
  expect(x).toContain("Never edit");
  expect(x).not.toContain("weather");
});
test("small file exact Unicode CRLF, empty and explicit final range", async () => {
  const m = await manager("check main.ts", lines);
  const r = await tool(m, { path: "main.ts" });
  expect(r.content).toBe(small);
  expect(r.metadata.lines).toMatchObject({ start: 1, end: 3, total: 3 });
  expect(
    (await tool(m, { path: "main.ts", offset: 2, limit: 1 })).content,
  ).toBe("    return '🚲';\r\n");
  expect((await tool(m, { path: "empty" })).metadata.lines?.total).toBe(0);
  expect(wire(m)).toContain("complete");
});
test("page continuation and 100 through 179 use one-based lines", async () => {
  const m = await manager("Read big.ts", lines);
  const first = await tool(m, { path: "big.ts" });
  expect(first.metadata.truncated).toBe(true);
  const start = first.metadata.nextOffset!;
  const next = await tool(m, { path: "big.ts", offset: start });
  expect(first.content + next.content).toBe(big.join(""));
  const targeted = await tool(m, { path: "big.ts", offset: 100, limit: 80 });
  expect(targeted.content).toBe(big.slice(99, 179).join(""));
  expect(targeted.file?.line).toBe(100);
  expect(targeted.metadata.nextOffset).toBe(180);
});
test("malformed and oversized explicit ranges are actionable errors", async () => {
  const m = await manager("Read big.ts", {
    ...lines,
    ORBIT_RANGE_TOKENS: "100",
  });
  for (const args of [
    { offset: 0 },
    { offset: 9999 },
    { limit: -1 },
    { limit: 0 },
  ])
    expect((await tool(m, { path: "big.ts", ...args })).isError).toBe(true);
  const r = await tool(m, { path: "big.ts", offset: 1, limit: 100 });
  expect(r.isError).toBe(true);
  expect(r.content).toContain("limit=");
});
test("long line fails safely with a working UTF16 escape", async () => {
  const m = await manager("read long.ts");
  const r = await tool(m, { path: "long.ts" });
  expect(r.isError).toBe(true);
  expect(r.content).toContain("unit=utf16");
  expect(
    (await tool(m, { path: "long.ts", unit: "utf16", offset: 0, limit: 10 }))
      .content,
  ).toBe("xxxxxxxxxx");
});
test("line reads use P0 cache, duplicates and invalidation", async () => {
  const m = await manager("explain edit.ts");
  const path = "edit.ts";
  await writeFile(join(root, path), "one\ntwo\n");
  await tool(m, { path });
  m.build();
  await tool(m, { path });
  expect(wire(m)).toContain("unchanged");
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(1);
  await writeFile(join(root, path), "one\nnew\n");
  expect((await tool(m, { path })).content).toContain("new");
  expect(wire(m)).not.toContain("two");
  expect((await tool(m, { path: "../private" })).isError).toBe(true);
});
test("search lines deduplicate and feed directly into reads", async () => {
  const m = await manager("locate target");
  const r = await tool(m, { query: "target" }, "search_content");
  const hits = JSON.parse(r.content);
  expect(hits).toHaveLength(1);
  expect(hits[0].line).toBe(2);
  expect(wire(m)).toContain("2    target target");
  expect(
    (await tool(m, { path: hits[0].path, offset: hits[0].line, limit: 1 }))
      .content,
  ).toBe("   target target\n");
});
test("filter alone preserves character offsets and paginates directory counts", async () => {
  const m = await manager("list files", filter);
  const path = "list";
  await mkdir(join(root, path));
  for (let i = 0; i < 80; i++)
    await writeFile(join(root, path, i + "x".repeat(90)), "");
  const r = await tool(m, { path }, "list_files");
  expect(r.metadata.truncated).toBe(true);
  expect(wire(m)).toContain("files=80");
  const last = await tool(
    m,
    { path, offset: r.metadata.nextOffset },
    "list_files",
  );
  expect(last.metadata.truncated).toBe(false);
  expect(
    (await tool(m, { path: "main.ts", offset: 0, limit: 4 })).content,
  ).toBe("  ex");
});
test("command filtering retains failures and recoverable capture reference", () => {
  const out = formatResult(
    {
      name: "run_command",
      id: "abc",
      isError: true,
      metadata: { retrievable: false, truncated: false },
      durationMs: 0,
      content: JSON.stringify({
        status: 1,
        output: "progress\n".repeat(600) + "FAIL login\nExpected 42",
      }),
    },
    contextConfig(filter),
  );
  expect(out).toContain("exit 1");
  expect(out).toContain("FAIL login");
  expect(out).toContain(":orbit-output abc");
  expect(out.length).toBeLessThan(300);
});
test("dynamic assembly drops low value exchanges without mutating history", async () => {
  const m = await manager("Investigate AuthToken in auth.ts", dynamic);
  await tool(m, { path: "auth.ts" });
  await tool(m, { path: "other.ts" });
  await tool(m, { path: "empty" });
  const before = JSON.stringify(m.state.messages);
  const req = m.build();
  validatePairs(req);
  expect(JSON.stringify(req)).toContain("a".repeat(200));
  expect(JSON.stringify(req)).not.toContain("b".repeat(200));
  expect(JSON.stringify(m.state.messages)).toBe(before);
});
test("pressure removes newer irrelevant content before older relevant evidence", async () => {
  const m = await manager(
    "Investigate AuthToken in auth.ts",
    { ...relevance, ORBIT_CONTEXT_DIAGNOSTICS: "1" },
    8000,
  );
  await tool(m, { path: "auth.ts" });
  await tool(m, { path: "other.ts" });
  await tool(m, { path: "empty" });
  const req = m.build();
  expect(JSON.stringify(req)).toContain("a".repeat(200));
  expect(JSON.stringify(req)).not.toContain("b".repeat(200));
  expect(m.state.budgets.at(-1)!.estimatedInput).toBeLessThanOrEqual(2880);
  expect(wire(m)).not.toContain("b".repeat(200));
  await tool(m, { path: "other.ts" });
  expect(wire(m)).toContain("b".repeat(200));
});
test("protected assistant group remains verbatim and paired", async () => {
  const m = await manager("count files");
  await tool(m, { path: "other.ts" }, "read_file", true);
  const protectedMessage = structuredClone(m.state.messages[1]);
  await tool(m, { path: "empty" });
  const request = m.build();
  validatePairs(request);
  expect(request.messages[1]).toEqual(protectedMessage!);
  request.messages.pop();
  expect(() => validatePairs(request)).toThrow();
});
test("oversized mandatory batch stops before send", async () => {
  const m = await manager("Read big.ts", filter, 7300);
  await tool(m, { path: "big.ts" });
  expect(() => m.build()).toThrow(BudgetExceeded);
});
test("offline agent uses exactly two requests and records numeric diagnostics", async () => {
  let n = 0;
  const result = await runAgent({
    root,
    task: "inspect main.ts",
    logDir: join(dir, "logs"),
    config: contextConfig({
      ...all,
      ...caps,
      ORBIT_EXPANDED_OUTPUT: "1",
      ORBIT_OUTPUT_CONTINUATION: "0",
    }),
    send: async (req) => {
      n++;
      expect(req.max_tokens).toBe(8192);
      expect(JSON.stringify(req)).not.toContain("estimatedTokens");
      expect(estimateTokens(req)).toBeLessThanOrEqual(22784);
      return n === 1
        ? {
            stop_reason: "tool_use",
            content: [call("private-id", { path: "main.ts" })],
            usage: { input_tokens: 100, output_tokens: 9 },
          }
        : {
            stop_reason: "max_tokens",
            content: [],
            usage: { input_tokens: 200, output_tokens: 21 },
          };
    },
  });
  expect(n).toBe(2);
  expect(result.reason).toBe("max_tokens");
  const t = result.state.traces[1]!;
  expect(t.actualInput).toBe(200);
  expect(t.actualOutput).toBe(21);
  expect(t.estimationError).toBe(t.selected - 200);
  expect(t.components.some((x) => x.tool?.unit === "lines")).toBe(true);
  expect(JSON.stringify(t)).not.toContain("private-id");
  expect(JSON.stringify(t)).not.toContain("main.ts");
});

const expanded = {
  ...caps,
  ORBIT_EXPANDED_CONTEXT: "1",
  ORBIT_EXPANDED_OUTPUT: "1",
};
for (const [name, settings] of Object.entries({
  A: {},
  B: expanded,
  C: dynamic,
  D: relevance,
  E: filter,
  F: lines,
  G: all,
  H: { ...all, ...expanded },
})) {
  test(
    "ablation " + name + " builds valid independent batched requests",
    async () => {
      let sends = 0;
      const config = contextConfig({
        ...settings,
        ORBIT_CONTEXT_DIAGNOSTICS: "1",
      });
      const result = await runAgent({
        root,
        task: "Explain verifyLogin",
        config,
        logDir: join(dir, "logs-" + name),
        send: async (req) => {
          sends++;
          expect(req.max_tokens).toBe(["B", "H"].includes(name) ? 8192 : 4096);
          expect(estimateTokens(req)).toBeLessThanOrEqual(config.input);
          if (sends === 1)
            return {
              stop_reason: "tool_use",
              content: [
                call("s", { query: "verifyLogin" }, "search_content"),
                call("r", { path: "main.ts" }),
              ],
            };
          expect(req.messages).toHaveLength(3);
          expect(JSON.stringify(req.messages[2])).toContain("verifyLogin");
          return {
            stop_reason: "end_turn",
            content: [{ type: "text", text: "done", citations: null }],
          };
        },
      });
      expect(sends).toBe(2);
      expect(result.reason).toBe("end_turn");
      expect(result.state.traces[1]!.available).toBe(config.input);
      expect(result.state.executions[1]?.metadata.lines !== undefined).toBe(
        ["F", "G", "H"].includes(name),
      );
      const log = await Bun.file(
        join(dir, "logs-" + name, "session.json"),
      ).text();
      expect(log).not.toContain("verifyLogin");
    },
  );
}

test("filtered command recovery uses only an existing captured result", async () => {
  const { actions, Gate } = await import("../orbit/actions");
  const m = await manager("verify tests");
  const controller = new AbortController();
  const { run } = actions(
    root,
    1,
    controller.signal,
    new Gate(),
    () => {
      throw Error("unexpected execution");
    },
    new Map(),
  );
  m.registry.register(run);
  const c = call("orig", { command: "test" }, "run_command");
  const output = "progress\n".repeat(600) + "FAIL example";
  m.recordTurn(
    [c],
    [
      {
        id: c.id,
        name: c.name,
        content: JSON.stringify({ status: 1, output }),
        durationMs: 1,
        isError: true,
        metadata: { retrievable: false, truncated: false },
      },
    ],
  );
  const result = await tool(
    m,
    { command: ":orbit-output orig" },
    "run_command",
  );
  expect(JSON.parse(result.content).output).toBe(output);
  expect(
    (await tool(m, { command: ":orbit-output absent" }, "run_command")).isError,
  ).toBe(true);
});

test("adaptive mode uses exact route ceilings and preserves smaller explicit caps", () => {
  const env = {
    ...caps,
    ORBIT_BUDGET_MODE: "adaptive",
    ORBIT_VERIFIED_WINDOW: "1000000",
    ORBIT_VERIFIED_OUTPUT: "128000",
  };
  const c = contextConfig(env);
  expect(c.window).toBe(1000000);
  expect(requestOutput(c, 4000)).toBe(128000);
  expect(requestOutput(c, c.input)).toBe(c.reserve);
  expect(c.input + c.margin + c.reserve).toBe(c.window);
  expect(() =>
    contextConfig({ ...env, ORBIT_VERIFIED_ROUTE: "other" }),
  ).toThrow();
  expect(() =>
    contextConfig({ ...env, ORBIT_VERIFIED_OUTPUT: undefined }),
  ).toThrow();
  expect(() =>
    contextConfig({ ...env, ORBIT_OUTPUT_TOKENS: "128001" }),
  ).toThrow();
  const smaller = contextConfig({
    ...env,
    AGENT_BUDGET: "80000",
    ORBIT_OUTPUT_TOKENS: "18000",
  });
  expect(smaller.window).toBe(80000);
  expect(requestOutput(smaller, 1000)).toBe(18000);
  expect(requestOutput(smaller, 65000)).toBe(12500);
});

test("adaptive agent lowers the output ceiling as the measured input grows", async () => {
  const config = contextConfig({
    ...caps,
    ORBIT_BUDGET_MODE: "adaptive",
    ORBIT_VERIFIED_OUTPUT: "32768",
    ORBIT_CONTEXT_DIAGNOSTICS: "1",
  });
  const limits: number[] = [];
  const result = await runAgent({
    root,
    task: "inspect big.ts",
    config,
    logDir: join(dir, "adaptive"),
    send: async (req) => {
      limits.push(req.max_tokens);
      expect(
        estimateTokens(req) + req.max_tokens + config.margin,
      ).toBeLessThanOrEqual(config.window);
      return limits.length === 1
        ? {
            stop_reason: "tool_use",
            content: [
              {
                type: "thinking",
                thinking: "x".repeat(92000),
                signature: "fixture",
              },
              call("read", { path: "big.ts" }),
            ],
          }
        : { stop_reason: "end_turn", content: [] };
    },
  });
  expect(result.reason).toBe("end_turn");
  expect(limits[0]).toBe(32768);
  expect(limits[1]!).toBeLessThan(32768);
  expect(limits[1]!).toBeGreaterThan(config.reserve);
  expect(result.state.traces[1]?.window).toBe(config.window);
});
