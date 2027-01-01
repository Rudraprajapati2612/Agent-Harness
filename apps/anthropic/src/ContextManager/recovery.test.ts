// Preserve the original opt-in matrix for historical fixtures.
const contextConfig = (env: Record<string, string | undefined>) =>
  defaults({ ORBIT_PROFILE: "legacy", ...env });
import { test, expect, afterAll } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type Anthropic from "@anthropic-ai/sdk";
import { executeCall } from "../tools/core/executor";
import { ContextManager } from "./manager";
import { GATEWAY, MODEL, contextConfig as defaults } from "./config";
import { estimateTokens } from "./budget";
import { validatePairs } from "./assembler";

const root = await mkdtemp(join(tmpdir(), "orbit-recovery-"));
afterAll(() => rm(root, { recursive: true, force: true }));
const task = "Review all source files for issues";
const config = contextConfig({
  ORBIT_EXPANDED_CONTEXT: "1",
  ORBIT_EXPANDED_OUTPUT: "1",
  ORBIT_VERIFIED_ROUTE: GATEWAY + "/v1/messages#" + MODEL,
  ORBIT_VERIFIED_WINDOW: "65536",
  ORBIT_VERIFIED_OUTPUT: "8192",
});
function call(id: string, name: string, input: object): Anthropic.ToolUseBlock {
  return { type: "tool_use", caller: { type: "direct" }, id, name, input };
}
async function exchange(
  m: ContextManager,
  calls: Anthropic.ToolUseBlock[],
  size = 0,
) {
  const content: Anthropic.ContentBlock[] = size
    ? [
        { type: "thinking", thinking: "x".repeat(size), signature: "opaque" },
        ...calls,
      ]
    : calls;
  m.recordAssistant({ content, stop_reason: "tool_use" });
  m.recordToolResults(
    await Promise.all(calls.map((c) => executeCall(m.toolContext, c))),
  );
  const request = m.build();
  validatePairs(request);
  return request;
}
function lookup(m: ContextManager, name: string, input = {}) {
  return m.registry.get(name).execute(input, m.toolContext).then(JSON.parse);
}

for (const cache of [true, false])
  test(
    "64K retains large signed exchange and paged results, cache=" + cache,
    async () => {
      const m = await ContextManager.initialize({
        root,
        task,
        cache,
        config,
        measure: (req) =>
          req.messages.length >= 5 ? 60000 : estimateTokens(req),
      });
      m.startRun();
      m.build();
      const paths = Array.from({ length: 6 }, (_, i) => "source" + cache + i);
      for (const path of paths)
        await Bun.write(join(root, path), "abc".repeat(5000));
      await exchange(m, [call("seed", "list_files", {})]);
      const req = await exchange(
        m,
        paths.map((path, i) => call("r" + i, "read_file", { path })),
        6424 * 3,
      );
      expect(m.state.lastReset?.pairs).toBe(1);
      expect(m.state.lastReset!.retainedTokens).toBeGreaterThan(
        config.input * 0.22,
      );
      expect(m.state.lastReset!.retainedTokens).toBeLessThanOrEqual(
        Math.floor(config.input * 0.45) + 1,
      );
      expect(req.messages[1]).toEqual(m.state.messages.at(-2)!);
      expect(estimateTokens(req)).toBeLessThan(config.input * 0.9);
      const results = req.messages[2]!.content;
      if (!Array.isArray(results)) throw Error("Missing results");
      for (const b of results) {
        if (b.type !== "tool_result") throw Error("Expected tool result");
        const slice = JSON.parse(String(b.content));
        expect(slice.content.length).toBeGreaterThan(0);
        expect(slice.next.input.offset).toBe(slice.content.length);
      }
      const page = await lookup(m, "read_pending_work", { limit: 3 });
      expect(page.total).toBe(6);
      expect(page.nextOffset).toBe(3);
      expect(
        (await lookup(m, "read_pending_work", { offset: 3 })).items,
      ).toHaveLength(3);
    },
  );

test("checkpoint-only overflow preserves all continuation IDs and no unseen bytes are skipped", async () => {
  const m = await ContextManager.initialize({
    root,
    task,
    config: contextConfig({}),
  });
  m.startRun();
  m.build();
  const paths = Array.from(
    { length: 40 },
    (_, i) => "file" + i + "a".repeat(120),
  );
  for (const path of paths) await Bun.write(join(root, path), "source");
  const req = await exchange(
    m,
    paths.map((path, i) => call("f" + i, "read_file", { path })),
    78000,
  );
  expect(req.messages).toHaveLength(1);
  expect(JSON.stringify(req)).not.toContain("opaque");
  expect(JSON.stringify(req.messages)).toContain("read_pending_work");
  const ids = new Set<string>();
  for (let offset = 0; offset < 40; offset += 10) {
    const page = await lookup(m, "read_pending_work", { offset, limit: 10 });
    for (const row of page.items) {
      expect(row.next.input.offset).toBe(0);
      ids.add(row.id);
    }
  }
  expect(ids.size).toBe(40);
  await exchange(m, [
    call("resume", "read_file", { path: paths[0], offset: 0 }),
  ]);
  expect((await lookup(m, "read_pending_work")).total).toBe(39);
});

test("progress survives reset, tracks invalid evidence and guides synthesis without forcing a stop", async () => {
  const path = "finding.ts";
  await Bun.write(join(root, path), "const answer = 42;");
  const m = await ContextManager.initialize({
    root,
    task,
    config: contextConfig({}),
  });
  m.startRun();
  m.build();
  await exchange(m, [call("src", "read_file", { path })]);
  const item = {
    id: "check",
    status: "pending",
    text: "Verify answer",
    evidence: ["src"],
  };
  await exchange(m, [
    call("note", "update_progress", {
      phase: "verifying",
      items: [item],
      nextAction: "Check source",
    }),
  ]);
  const bad = await executeCall(
    m.toolContext,
    call("bad", "update_progress", {
      phase: "synthesizing",
      items: [{ ...item, evidence: ["unknown"] }],
    }),
  );
  expect(bad.isError).toBe(true);
  expect((await lookup(m, "read_notes")).progress.phase).toBe("verifying");
  const req = await exchange(
    m,
    [
      call("finish", "update_progress", {
        phase: "synthesizing",
        items: [{ ...item, status: "completed", text: "Found 42" }],
      }),
    ],
    78000,
  );
  const text = JSON.stringify(req.messages);
  expect(text).toContain("Found 42");
  expect(text).toContain("synthesize the answer now");
  expect((await lookup(m, "read_notes")).progress.items).toHaveLength(1);
  expect(
    (await lookup(m, "read_pending_work", { section: "evidence" })).items[0].id,
  ).toBe("src");
  const restored = await lookup(m, "read_evidence", { id: "src" });
  expect(restored.content).toBe("const answer = 42;");
  expect(restored.hash).toBeTruthy();
  expect(m.state.evidence.stats.evidenceRestored).toBe(1);
  await Bun.write(join(root, path), "const answer = 123;");
  expect((await lookup(m, "read_evidence", { id: "src" })).stale).toBe(true);
  expect((await lookup(m, "read_notes")).progress.items[0].stale).toBe(true);
  expect(
    (await lookup(m, "read_pending_work", { section: "evidence" })).total,
  ).toBe(0);
  const next = await ContextManager.initialize({ root, task, memory: false });
  next.startRun();
  expect(next.registry.list()).not.toContain("update_progress");
  expect((await lookup(next, "read_pending_work")).total).toBe(0);
  expect(
    (
      await executeCall(
        next.toolContext,
        call("x", "read_evidence", { id: "src" }),
      )
    ).isError,
  ).toBe(true);
});

test("invalid progress is actionable, atomic and never echoes arbitrary arguments", async () => {
  const m = await ContextManager.initialize({
    root,
    task,
    config: contextConfig({}),
  });
  m.startRun();
  m.build();
  const item = { id: "a", text: "sensitive text", status: "pending" };
  const save = (items: unknown[], phase = "verifying") =>
    executeCall(m.toolContext, call("u", "update_progress", { phase, items }));
  expect((await save([item])).isError).toBe(false);
  for (const [items, code] of [
    [[item, item], "duplicate_item"],
    [
      [
        { ...item, status: "completed" },
        { ...item, id: "b", evidence: ["secret-id"] },
      ],
      "unknown_source",
    ],
    [[{ ...item, status: "wrong" }], "invalid_progress"],
  ] as const) {
    const result = await save([...items], "synthesizing");
    expect(result.isError).toBe(true);
    expect(JSON.parse(result.content)).toMatchObject({ saved: false, code });
    expect(result.content).not.toContain("sensitive text");
    expect(result.content).not.toContain("secret-id");
  }
  const saved = (await lookup(m, "read_notes")).progress;
  expect(saved.phase).toBe("verifying");
  expect(saved.items).toHaveLength(1);
  expect(saved.items[0].status).toBe("pending");
});

test("pending progress allows further work until a ready synthesis prohibits tools", async () => {
  const m = await ContextManager.initialize({
    root,
    task,
    config: contextConfig({ ORBIT_CONTEXT_DIAGNOSTICS: "1" }),
  });
  m.startRun();
  m.build();
  const path = "verify-progress.ts";
  await Bun.write(join(root, path), "const value = 1;");
  await exchange(m, [call("read", "read_file", { path })]);
  const item = { id: "a", text: "Verify value", evidence: ["read"] };
  const change = (id: string, status: string) =>
    call(id, "update_progress", {
      phase: "synthesizing",
      items: [{ ...item, status }],
    });
  const pending = await exchange(m, [change("plan", "pending")]);
  expect(pending.tool_choice).toBeUndefined();
  const finished = await exchange(m, [change("done", "completed")]);
  expect(finished.tool_choice).toEqual({ type: "none" });
  expect(m.state.traces.at(-1)?.phase).toBe("synthesis");
  expect(JSON.stringify(finished.messages.at(-1))).toContain(
    "Cover each requested deliverable",
  );
  expect(
    m.state.traces
      .at(-1)
      ?.components.some(
        (c) => c.tool?.operation === "update_progress" && !c.tool.failed,
      ),
  ).toBe(true);
});
