import { contextConfig } from "../ContextManager/config";
import { EvidenceStore } from "./evidence";
import { test, expect, afterAll } from "bun:test";
import {
  chmod,
  mkdtemp,
  rm,
  writeFile,
  symlink,
  realpath,
} from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import type Anthropic from "@anthropic-ai/sdk";
import { ContextManager } from "../ContextManager/manager";
import {
  BudgetExceeded,
  estimateTokens,
  fitContext,
  type RequestContext,
} from "../ContextManager/budget";
import { executeCall } from "../tools/core/executor";
import { PageCache } from "./pages";

const root = await realpath(await mkdtemp(join(tmpdir(), "p0-")));
const body =
  "export function check() {\n" + "unique_content".repeat(320) + "\n}";
await writeFile(join(root, "a.ts"), body);
await writeFile(join(root, "b.ts"), "other");
afterAll(() => rm(root, { recursive: true, force: true }));
const create = (
  evidenceBudget = 512,
  evidence = new EvidenceStore(new PageCache(root), evidenceBudget),
) =>
  ContextManager.initialize({
    config: contextConfig({ ORBIT_PROFILE: "legacy" }),
    root,
    task: "check a.ts",
    evidence,
  });
type Input = {
  path?: string;
  offset?: number;
  limit?: number;
  fresh?: boolean;
};
async function batch(m: ContextManager, ...inputs: Input[]) {
  const calls = inputs.map((input, i): Anthropic.ToolUseBlock => ({
    type: "tool_use",
    caller: { type: "direct" },
    id: "c" + (m.state.executions.length + i),
    name: "read_file",
    input: { path: "a.ts", ...input },
  }));
  const results = await Promise.all(
    calls.map((c) => executeCall(m.toolContext, c, m.registry)),
  );
  m.recordTurn(calls, results);
  return results;
}
function payload(req: RequestContext) {
  return req.messages.flatMap((m) => {
    const out = [];
    if (Array.isArray(m.content))
      for (const b of m.content)
        if (b.type === "tool_result") out.push(JSON.parse(String(b.content)));
    return out;
  });
}
function pressure(m: ContextManager, compact = false) {
  const request = m.build();
  const minimal = {
    ...request,
    messages: [request.messages[0]!, ...request.messages.slice(-2)],
  };
  const available = compact
    ? estimateTokens(minimal)
    : estimateTokens(request) - 600;
  const report = fitContext(request, m.state, available + 5120);
  expect(report.estimatedInput).toBeLessThanOrEqual(available);
  return { request, report };
}
test("same page uses canonical identity and one final copy", async () => {
  const m = await create();
  await batch(m, {});
  m.build();
  await batch(m, { path: "./a.ts" });
  const req = m.build();
  expect(payload(req)[1]).toEqual({ unchanged: "c0" });
  expect(payload(req)[0].content).toBe(body);
  expect(m.build()).toEqual(req);
  expect(m.state.evidence.stats).toMatchObject({
    filesystemCacheHits: 1,
    duplicateReads: 1,
  });
  expect(
    m.state.evidence.stats.estimatedDuplicateTokensAvoided,
  ).toBeGreaterThan(0);
  expect(m.state.evidence.entries.get("c0")?.result).toBe(
    m.state.executions[0]!,
  );
});
test("parallel batch preserves all IDs with one full payload", async () => {
  const m = await create();
  await batch(m, {}, {}, {});
  expect(payload(m.build()).filter((x) => x.content)).toHaveLength(1);
  expect(m.state.evidence.stats).toMatchObject({
    filesystemCacheHits: 2,
    duplicatePayloadsPrevented: 2,
  });
});
test("explicit verification bypasses cache and supplies the newest result", async () => {
  const m = await create();
  await batch(m, {});
  m.build();
  await batch(m, { fresh: true });
  expect(payload(m.build())[1].content).toBe(body);
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(0);
});
test("contained and extending overlaps retain exact offsets and lines", async () => {
  const m = await create();
  const results = await batch(
    m,
    { limit: 100 },
    { offset: 30, limit: 50 },
    { offset: 85, limit: 200 },
  );
  expect(results[1]!.file).toMatchObject({ range: [30, 80], line: 2 });
  expect(results[2]!.metadata.nextOffset).toBe(285);
  expect(results[2]!.content).toBe(body.slice(85, 285));
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(1);
  expect(m.state.evidence.stats.overlaps).toBe(2);
});
for (const compact of [false, true])
  test("restore after " + (compact ? "compaction" : "mask"), async () => {
    const m = await create();
    await batch(m, {});
    await batch(m, { path: "b.ts" });
    const { report } = pressure(m, compact);
    expect(compact ? report.compacted : report.pruned).toBe(1);
    await batch(m, {});
    const p = payload(m.build());
    expect(p.at(-1).content).toBe(body);
    expect(m.state.evidence.stats.evidenceRestored).toBe(1);
  });
test("repeated mask and restoration cycles", async () => {
  const m = await create();
  await batch(m, {});
  for (let i = 0; i < 3; i++) {
    await batch(m, { path: "b.ts" });
    pressure(m);
    await batch(m, {});
    expect(payload(m.build()).at(-1).content).toBe(body);
  }
  expect(m.state.evidence.stats.repeatedRestores).toBe(2);
});
test("final compaction removes original without dangling a stub", async () => {
  const m = await create();
  await batch(m, {});
  m.build();
  await batch(m, {});
  expect(() => pressure(m, true)).toThrow(BudgetExceeded);
  const request = m.build();
  const report = fitContext(
    request,
    m.state,
    estimateTokens(request) + 5120 - 20,
  );
  expect(report.compacted).toBe(1);
  expect(payload(request)).toHaveLength(1);
  expect(payload(request)[0].content).toBe(body);
});
test("both copies masked during final fit cannot reference one another", async () => {
  const m = await create();
  await batch(m, {});
  m.build();
  await batch(m, {});
  await batch(m, { path: "b.ts" });
  const p = payload(pressure(m).request);
  expect(p.slice(0, 2).every((x) => x.omitted)).toBe(true);
});
test("ranked excerpts and linked notes survive reconstruction within budget", async () => {
  const m = await create(160);
  await batch(m, {});
  m.state.memory.add("check is an inference", ["c0"]);
  m.state.evidence.link("a.ts:1 check is an inference");
  m.state.memory.notes.length = 0;
  await batch(m, { path: "b.ts" });
  for (let i = 0; i < 2; i++) {
    const before = m.state.evidence.stats.evidenceTokens;
    const p = payload(pressure(m).request)[0];
    expect(p.observation).toContain("1:export function check");
    expect(p.unverified).toContain("inference");
    expect(m.state.evidence.stats.evidenceTokens - before).toBeLessThanOrEqual(
      160,
    );
  }
});
test("zero evidence allowance preserves store only", async () => {
  const m = await create(0);
  await batch(m, {});
  await batch(m, { path: "b.ts" });
  expect(payload(pressure(m).request)[0]).toEqual({ omitted: true });
  expect(m.state.evidence.entries.get("c0")!.observation).toContain("check");
  expect(m.state.evidence.stats.evidenceTokens).toBe(0);
});
test("same-size edits invalidate previous results and ranges", async () => {
  const m = await create();
  const path = "edit.ts";
  await writeFile(join(root, path), "old");
  await batch(m, { path });
  await writeFile(join(root, path), "new");
  const [r] = await batch(m, { path });
  expect(r!.content).toBe("new");
  expect(payload(m.build())[0].stale).toBe(true);
  expect(m.state.evidence.stats.staleCacheInvalidations).toBe(1);
});
for (const action of ["delete", "chmod", "symlink"])
  test(action + " rechecks accessibility", async () => {
    const m = await create();
    const path = action + ".txt",
      dest = join(root, path);
    await writeFile(dest, "old");
    await batch(m, { path });
    if (action === "chmod") await chmod(dest, 0);
    else await rm(dest);
    if (action === "symlink") {
      await writeFile(join(root, ".env"), "secret");
      await symlink(".env", dest);
    }
    const [r] = await batch(m, { path });
    expect(r!.isError).toBe(true);
    expect(m.state.evidence.stats.filesystemCacheHits).toBe(0);
    expect(m.state.evidence.entries.get("c0")!.status).toBe("invalid");
  });
test("page eviction, task reuse, and independent session isolation", async () => {
  const pages = new EvidenceStore(new PageCache(root, 1));
  const m = await create(100, pages);
  await batch(m, {}, { path: "b.ts" }, {});
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(0);
  pages.finishTask();
  const next = await create(100, pages);
  await batch(next, {});
  expect(next.state.evidence.stats.filesystemCacheHits).toBe(1);
  expect(next.state.evidence.stats.duplicateReads).toBe(1);
  expect(payload(next.build())[0].content).toBe(body);
  const other = await create();
  await batch(other, {});
  expect(other.state.evidence.stats.filesystemCacheHits).toBe(0);
  const wrong = await executeCall(
    { ...other.toolContext, root: tmpdir() },
    { id: "bad", name: "read_file", input: { path: "a.ts" } },
  );
  expect(wrong.isError).toBe(true);
});
test("compaction keeps cited findings and prior dialogue when space permits", async () => {
  const m = await create();
  m.state.messages[0]!.content = [
    { type: "text", text: "Prior visible dialogue: incomplete" },
    { type: "text", text: m.state.task },
  ];
  await batch(m, {});
  const c: Anthropic.ToolUseBlock = {
    type: "tool_use",
    caller: { type: "direct" },
    id: "note",
    name: "update_notes",
    input: { text: "Possible issue", evidence: ["c0"] },
  };
  m.recordTurn([c], [await executeCall(m.toolContext, c, m.registry)]);
  await batch(m, { path: "b.ts" });
  const req = m.build();
  const minimal = {
    ...req,
    messages: [req.messages[0]!, ...req.messages.slice(-2)],
  };
  const report = fitContext(req, m.state, estimateTokens(minimal) + 5120 + 190);
  expect(report.compacted).toBeGreaterThan(0);
  const first = JSON.stringify(req.messages[0]);
  expect(first).toContain("Possible issue");
  expect(first).toContain("incomplete");
  expect(first).toContain("a.ts");
});
test("search hits, command failures and unknown citations remain observations", async () => {
  const m = await create();
  const c: Anthropic.ToolUseBlock = {
    type: "tool_use",
    caller: { type: "direct" },
    id: "find",
    name: "search_content",
    input: { query: "function check" },
  };
  m.recordTurn([c], [await executeCall(m.toolContext, c, m.registry)]);
  expect(m.state.evidence.entries.get("find")!.observation).toContain("a.ts:1");
  m.state.evidence.link("data.ts:1 unrelated");
  expect(m.state.evidence.entries.get("find")!.finding).toBeUndefined();
  const fail = { ...c, id: "failed", name: "run_command" };
  m.recordTurn(
    [fail],
    [
      {
        id: fail.id,
        name: fail.name,
        isError: true,
        durationMs: 0,
        metadata: { retrievable: false, truncated: false },
        content: JSON.stringify({ output: "log\nFAIL case 2" }),
      },
    ],
  );
  expect(m.state.evidence.entries.get("failed")!.observation).toBe(
    "FAIL case 2",
  );
});

test("an action invalidates cache and previously recorded evidence", async () => {
  const m = await create();
  await batch(m, {});
  const { ToolRegistry } = await import("../tools/core/registry");
  const registry = new ToolRegistry();
  registry.register({
    definition: { name: "write_file", input_schema: { type: "object" } },
    async execute() {
      return "ok";
    },
  });
  const result = await executeCall(
    m.toolContext,
    { id: "w", name: "write_file", input: {} },
    registry,
  );
  expect(result.isError).toBe(false);
  expect(m.state.evidence.entries.get("c0")!.status).toBe("invalid");
  await batch(m, {});
  expect(m.state.evidence.stats.filesystemCacheHits).toBe(0);
  expect(payload(m.build()).at(-1).content).toBe(body);
});

test("declarations matching the task outrank boilerplate", async () => {
  const path = "rank.ts";
  await writeFile(
    join(root, path),
    "export const a=1;\nexport const b=2;\nfunction check() { return false; }",
  );
  const m = await create();
  await batch(m, { path });
  expect(m.state.evidence.entries.get("c0")!.observation).toContain(
    "3:function check",
  );
});
