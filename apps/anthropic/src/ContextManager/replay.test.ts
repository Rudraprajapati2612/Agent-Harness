// Preserve the original opt-in matrix for historical fixtures.
const contextConfig = (env: Record<string, string | undefined>) =>
  defaults({ ORBIT_PROFILE: "legacy", ...env });
import { test, expect, afterAll } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type Anthropic from "@anthropic-ai/sdk";
import { ContextManager } from "./manager";
import { contextConfig as defaults, MODEL } from "./config";
import { estimateTokens } from "./budget";
import { assemble, validatePairs } from "./assembler";
import { runAgent } from "../agent/agent";
import { createRegistry } from "../tools";
import { standardResult } from "../tools/core/format";

const dir = await mkdtemp(join(tmpdir(), "orbit-replay-"));
afterAll(() => rm(dir, { recursive: true, force: true }));
const task =
  "How many files are present in this repository? Explain the responsibility of each file, understand the architecture, and identify three potential bugs that are still unfixed. Provide file paths and line numbers as evidence. Do not modify any files.";
const bytes = (v: unknown) => Buffer.byteLength(JSON.stringify(v));
function call(
  id: string,
  path: string,
  name = "read_file",
): Anthropic.ToolUseBlock {
  return {
    type: "tool_use",
    id,
    name,
    caller: { type: "direct" },
    input: { path },
  };
}

// Frozen wire sizes from diagnostics/orbit-v3-p1-q1/replay.json. Substitute
// inert bytes for private blocks and source so edits to Orbit don't move Q1.
test("Q1 defaults send request five after 30,582 tokens of unfitted input", async () => {
  const root = join(dir, "q1");
  await Bun.write(join(root, "AGENTS.md"), "x".repeat(3180));
  const config = contextConfig({});
  const sizes = [13907, 8806, 9370, 13681, 8472, 7867, 1430, 848];
  const paths = [
    "apps/orbit-tui/src/tests.rs",
    "apps/orbit-tui/src/agent.rs",
    "apps/anthropic/src/memory/evidence.ts",
    "apps/anthropic/src/orbit.ts",
    "apps/anthropic/src/retrieval/repository.ts",
    "apps/anthropic/src/agent/agent.ts",
    "package.json",
    "turbo.json",
  ];
  const manager = await ContextManager.initialize({
    root,
    task,
    config,
    registry: createRegistry({ memory: true }),
    measure: (req) =>
      estimateTokens({ model: MODEL, max_tokens: 4096, ...req, stream: true }),
  });
  // Freeze the navigation index before creating the eight files. Use the
  // real read_file executor with UTF-8 fixtures sized to each archived block.
  for (const [i, path] of paths.entries()) {
    const target = sizes[i]!;
    const chars = Math.min(11000, target - 400);
    const metadata = {
      source: path,
      offset: 0,
      totalChars: chars,
      retrievable: true,
      truncated: false,
    };
    const empty = standardResult({
      id: "",
      name: "read_file",
      durationMs: 0,
      isError: false,
      content: "",
      metadata,
    });
    const extra =
      target -
      bytes({
        type: "tool_result",
        tool_use_id: "x".repeat(30),
        is_error: false,
        content: empty,
      }) -
      chars;
    await Bun.write(
      join(root, path),
      "é".repeat(extra) + "x".repeat(chars - extra),
    );
  }
  let sends = 0;
  const result = await runAgent({
    root,
    task,
    interactive: {
      manager,
      signal: new AbortController().signal,
      execute: async (c, run) => {
        if (c.name === "read_file") return run();
        const path = (c.input as { path: string }).path;
        const r = {
          id: c.id,
          name: c.name,
          content: "",
          isError: false,
          durationMs: 0,
          metadata: { source: path, retrievable: true, truncated: false },
        };
        const target = c.id.endsWith("000") ? 283 : 284;
        r.content = "x".repeat(
          target -
            bytes({
              type: "tool_result",
              tool_use_id: c.id,
              is_error: false,
              content: standardResult(r),
            }),
        );
        return r;
      },
    },
    send: async (req) => {
      expect(estimateTokens({ ...req, stream: true })).toBeLessThanOrEqual(
        26880,
      );
      const i = sends++;
      validatePairs({ messages: req.messages, tools: [], system: "" });
      if (i === 4) {
        expect(req.messages).toHaveLength(9);
        const latest = req.messages[8]!.content;
        if (!Array.isArray(latest)) throw Error("missing results");
        expect(latest.filter((b) => b.type === "tool_result")).toHaveLength(8);
        expect(JSON.stringify(latest)).toContain("Partial result");
        expect(JSON.stringify(latest)).not.toContain("read_tool_output");
        // Reconstruct the old single-hint candidate from the same raw executions.
        const { messages } = assemble(
          manager.state,
          manager.repository,
          manager.repository.map(),
          "",
          false,
          false,
        );
        for (const m of messages)
          if (Array.isArray(m.content))
            for (const b of m.content)
              if (b.type === "tool_result") {
                const r = manager.state.executions.find(
                  (r) => r.id === b.tool_use_id,
                )!;
                b.content = standardResult(r);
              }
        const tools = structuredClone(req.tools!)
          .filter(
            (t) =>
              "name" in t &&
              ![
                "read_tool_output",
                "read_evidence",
                "read_pending_work",
                "update_progress",
              ].includes(t.name),
          )
          .map((t) =>
            "name" in t && t.name === "read_notes"
              ? {
                  ...t,
                  description:
                    "Read recent session notes, tool observations and evidence IDs.",
                }
              : t,
          );
        for (const tool of tools)
          if (
            "name" in tool &&
            tool.name.startsWith("search_") &&
            "input_schema" in tool
          ) {
            const props = tool.input_schema.properties as Record<
              string,
              unknown
            >;
            for (const key of ["extension", "ignoreCase", "exact"])
              delete props[key];
          }
        expect(estimateTokens({ ...req, tools, messages, stream: true })).toBe(
          30582,
        );
        return { stop_reason: "end_turn", content: [] };
      }
      const batch =
        i === 3
          ? paths
          : Array.from({ length: [4, 8, 10][i]! }, (_, j) => "dir" + j);
      const thinking = {
        type: "thinking" as const,
        thinking: "",
        signature: "fixture",
      };
      thinking.thinking = "x".repeat(
        [1392, 1584, 1416, 2196][i]! - bytes(thinking),
      );
      return {
        stop_reason: "tool_use",
        content: [
          thinking,
          { type: "text", text: "a".repeat(160), citations: null },
          ...batch.map((path, j) =>
            call(
              "toolu_" + String(i * 100 + j).padStart(24, "0"),
              path,
              i === 3 ? "read_file" : "list_files",
            ),
          ),
        ],
      };
    },
  });
  expect(config.input).toBe(26880);

  expect(result.reason).toBe("end_turn");
  expect(sends).toBe(5);
});

const large = "export const test = '🚲';\r\n".repeat(600);
const root = join(dir, "batches");
for (let i = 0; i < 40; i++) await Bun.write(join(root, i + ".ts"), large);
await Bun.write(join(root, "small"), "tiny");
function batch(n: number, round: number) {
  return Array.from({ length: n }, (_, i) =>
    call("call" + round + "-" + i, i + round * 4 + ".ts"),
  );
}
const done = { stop_reason: "end_turn" as const, content: [] };
for (const lines of [false, true])
  for (const n of [8, 20]) {
    test(
      n +
        " large parallel reads share space in " +
        (lines ? "line" : "character") +
        " mode",
      async () => {
        const config = contextConfig({ ORBIT_LINE_READS: lines ? "1" : "0" });
        let calls = 0;
        const result = await runAgent({
          root,
          task,
          config,
          logDir: join(dir, "large" + n + lines),
          send: async (req) => {
            expect(estimateTokens(req)).toBeLessThanOrEqual(config.input);
            if (!calls++)
              return {
                stop_reason: "tool_use",
                content: [...batch(n, 0), call("last", "small")],
              };
            const blocks = req.messages[2]!.content;
            if (!Array.isArray(blocks)) throw Error("missing batch");
            const results = blocks.flatMap((b) =>
              b.type === "tool_result" ? [b] : [],
            );
            expect(results).toHaveLength(n + 1);
            expect(results.at(-1)!.content).toContain("tiny");
            for (const [i, b] of results.slice(0, n).entries()) {
              expect(b.tool_use_id).toBe("call0-" + i);
              const text = String(b.content);
              if (!text.includes("Partial result")) {
                expect(text).toContain("nextOffset");
                continue;
              }
              const { content, next } = JSON.parse(text);
              expect(next.name).toBe("read_file");
              expect(next.input.path).toBe(i + ".ts");
              expect(content.length).toBeGreaterThan(500);
              expect(
                large.startsWith(
                  lines
                    ? content.replace(/^\d+: /gm, "").replaceAll("\n", "\r\n")
                    : content,
                ),
              ).toBe(true);
              if (lines) expect(content.startsWith("1: ")).toBe(true);
              expect(next.input.offset).toBe(
                lines ? content.split("\n").length : content.length,
              );
            }
            return done;
          },
        });
        expect(result.reason).toBe("end_turn");
        expect(calls).toBe(2);
      },
    );
  }
test("successive signed batches append exactly or start one clean checkpoint", async () => {
  let previous: Anthropic.MessageParam[] = [];
  let sends = 0,
    resets = 0;
  const config = contextConfig({
    ORBIT_DYNAMIC_CONTEXT: "1",
    ORBIT_RELEVANCE: "1",
    ORBIT_CONTEXT_DIAGNOSTICS: "1",
    ORBIT_CONTEXT_WATERMARK_PERCENT: "75",
    ORBIT_MAX_CONTEXT_RESETS: "3",
  });
  const r = await runAgent({
    root,
    task,
    config,
    cache: true,
    logDir: join(dir, "series"),
    send: async (req) => {
      validatePairs({ messages: req.messages, tools: [], system: "" });
      expect(estimateTokens(req)).toBeLessThanOrEqual(20160);
      expect(
        JSON.stringify(req).match(/"cache_control":/g)?.length,
      ).toBeLessThanOrEqual(4);
      if (
        previous.length &&
        JSON.stringify(req.messages[0]) !== JSON.stringify(previous[0])
      ) {
        resets++;
        const text = JSON.stringify(req.messages[0]);
        for (const term of [
          task,
          "Checkpoint",
          "unverified",
          "0.ts:1",
          "Open",
          "Excerpt",
          "UTF16",
          "partial finding",
        ])
          expect(text).toContain(term);
        for (const term of ["private-thinking", "tool_use", "tool_result"])
          expect(text).not.toContain(term);
        expect(req.messages.length).toBeLessThanOrEqual(9);
        expect(
          estimateTokens(req) -
            estimateTokens({ ...req, messages: req.messages.slice(0, 1) }),
        ).toBeLessThanOrEqual(20160);
        expect(JSON.stringify(req.messages[1])).toContain("private-thinking");
      } else {
        const data = (v: unknown) =>
          JSON.stringify(v, (k, x) => (k === "cache_control" ? undefined : x));
        expect(data(req.messages.slice(0, previous.length))).toEqual(
          data(previous),
        );
      }
      previous = structuredClone(req.messages);
      if (sends === 6) return done;
      return {
        stop_reason: "tool_use",
        content: [
          {
            type: "thinking",
            signature: "private-thinking",
            thinking: "private-thinking",
          },
          { type: "text", text: "0.ts:1 partial finding", citations: null },
          ...batch(8, sends++),
        ],
      };
    },
  });
  expect(r.reason).toBe("end_turn");
  expect(resets).toBeGreaterThan(0);
  expect(r.state.resets).toBe(r.state.traces.filter((t) => t.recovery).length);
  expect(r.state.resets).toBeLessThanOrEqual(3);
  const reset = r.state.traces.find((t) =>
    t.components.some((c) => c.type === "checkpoint"),
  );
  expect(reset).toBeDefined();
  expect(
    reset!.components.some(
      (c) => c.type === "assistant" || c.type === "result",
    ),
  ).toBe(true);
  expect(JSON.stringify(r.state.traces)).not.toContain("private-thinking");
});

test("repeated page loop requests a final answer", async () => {
  let i = 0;
  const r = await runAgent({
    root,
    task,
    logDir: join(dir, "loop"),
    send: async (req) => {
      if (i === 3) {
        expect(JSON.stringify(req.messages)).toContain("Answer now");
        return done;
      }
      return {
        stop_reason: "tool_use",
        content: [call("page" + i++, "small")],
      };
    },
  });
  expect(r.state.rereadLoops).toBe(1);
  expect(r.reason).toBe("end_turn");
});
test("iteration 20 asks for an answer and remains a distinct turn limit", async () => {
  let i = 0;
  const r = await runAgent({
    root,
    task,
    logDir: join(dir, "limit"),
    send: async (req) => {
      if (++i === 20)
        expect(JSON.stringify(req.messages.at(-1))).toContain("Answer now");
      return {
        stop_reason: "tool_use",
        content: [call("missing" + i, "missing")],
      };
    },
  });
  expect(i).toBe(20);
  expect(r.reason).toBe("turn_limit");
});

test("a mixed batch preserves the small result and can resume a cut action without rerunning it", async () => {
  const registry = createRegistry({ web: false });
  let actions = 0;
  registry.register({
    definition: { name: "capture", input_schema: { type: "object" } },
    async execute() {
      actions++;
      return "captured ".repeat(10500) + "END";
    },
  });
  const manager = await ContextManager.initialize({
    root,
    task,
    registry,
    config: contextConfig({}),
  });
  let step = 0,
    first = "",
    resume: Anthropic.ToolUseBlock;
  const result = await runAgent({
    root,
    task,
    interactive: {
      manager,
      signal: new AbortController().signal,
      execute: (_call, run) => run(),
    },
    send: async (req) => {
      expect(estimateTokens(req)).toBeLessThanOrEqual(26880);
      step++;
      if (step === 1)
        return {
          stop_reason: "tool_use",
          content: [call("action", "unused", "capture"), call("tiny", "small")],
        };
      if (step === 2) {
        const blocks = req.messages.at(-1)!.content;
        if (!Array.isArray(blocks) || blocks[0]?.type !== "tool_result")
          throw Error("missing output");
        const partial = JSON.parse(String(blocks[0].content));
        expect(JSON.stringify(blocks[1])).toContain("tiny");
        first = partial.content;
        expect(first.length).toBeGreaterThan(50000);
        expect(partial.next).toEqual({
          name: "read_tool_output",
          input: { id: "action", offset: first.length },
        });
        resume = { ...call("resume", ""), ...partial.next };
        return { stop_reason: "tool_use", content: [resume] };
      }
      if (step === 3) {
        expect(req.messages).toHaveLength(3);
        expect(req.messages[1]?.content).toEqual([resume]);
        const blocks = req.messages[2]!.content;
        if (!Array.isArray(blocks) || blocks[0]?.type !== "tool_result")
          throw Error("missing continuation");
        const partial = JSON.parse(String(blocks[0].content));
        expect(partial.content.length).toBeGreaterThan(0);
        first += partial.content;
        expect(partial.next.input).toEqual({
          id: "action",
          offset: first.length,
        });
        resume = { ...resume, ...partial.next };
        expect(JSON.stringify(req.messages)).toContain("Checkpoint");
        const checkpoint = req.messages[0]!.content;
        if (!Array.isArray(checkpoint) || checkpoint[1]?.type !== "text")
          throw Error("missing checkpoint");
        expect(checkpoint[1].text).toContain(JSON.stringify(resume.input));
        return {
          stop_reason: "tool_use",
          content: [{ ...resume, id: "resume2" }],
        };
      }
      const blocks = req.messages.at(-1)!.content;
      if (!Array.isArray(blocks) || blocks[0]?.type !== "tool_result")
        throw Error("missing output");
      expect(JSON.parse(first + blocks[0].content).content).toBe(
        "captured ".repeat(10500) + "END",
      );
      return done;
    },
  });
  expect(step).toBe(4);
  expect(result.reason).toBe("end_turn");
  expect(actions).toBe(1);
  expect(registry.list()).not.toContain("read_tool_output");
});

for (const oversized of [false, true]) {
  test(
    oversized
      ? "oversized assistant falls back to checkpoint only"
      : "cache rolls and reset retains five complete pairs",
    async () => {
      const manager = await ContextManager.initialize({
        root,
        task,
        cache: true,
        config: contextConfig({ ORBIT_CONTEXT_DIAGNOSTICS: "1" }),
        // Trigger pressure only on the sixth pair, before recovery.
        measure: (req) =>
          req.messages.length >= 13 ? 30000 : estimateTokens(req),
      });
      manager.startRun();
      const initial = manager.build();
      const system = JSON.stringify(initial.system);
      expect(system).toContain('"cache_control":{"type":"ephemeral"}');
      const first = initial.messages[0]!.content;
      if (!Array.isArray(first)) throw Error("missing task");
      expect(first[0]).toMatchObject({
        text: task,
        cache_control: { type: "ephemeral" },
      });
      let previous = initial;
      for (let i = 0; i < 6; i++) {
        const id = "read" + i;
        manager.recordAssistant({
          content: [
            {
              type: "text",
              text: oversized && i === 5 ? "x".repeat(60000) : "decision " + i,
              citations: null,
            },
            call(id, "small"),
          ],
          stop_reason: "tool_use",
          usage: {
            input_tokens: 10,
            cache_read_input_tokens: 100,
            cache_creation_input_tokens: 2,
          },
        });
        manager.recordToolResults([
          {
            id,
            name: "read_file",
            isError: false,
            content: "result " + i,
            durationMs: 1,
            metadata: { retrievable: true, truncated: false },
          },
        ]);
        const next = manager.build();
        expect(manager.build()).toEqual(next);
        expect(JSON.stringify(next.system)).toBe(system);
        expect(next.tools).toEqual(initial.tools);
        expect(
          (next.messages[0]!.content as Anthropic.ContentBlockParam[])[0],
        ).toEqual(first[0]);
        if (i < 5) {
          const data = (v: unknown) =>
            JSON.stringify(v, (k, x) =>
              k === "cache_control" ? undefined : x,
            );
          expect(
            data(next.messages.slice(0, previous.messages.length)),
          ).toEqual(data(previous.messages));
          expect(JSON.stringify(next.messages.at(-1))).toContain(
            "cache_control",
          );
          expect(JSON.stringify(next).match(/"cache_control":/g)?.length).toBe(
            Math.min(4, i + 3),
          );
        }
        previous = next;
      }
      expect(manager.state.resets).toBe(1);
      expect(manager.state.traces[6]?.recovery).toMatchObject({
        request: 7,
        reason: "watermark",
        pairs: oversized ? 0 : 5,
      });
      expect(manager.state.lastReset!.removedTokens).toBeGreaterThan(0);
      expect(manager.state.lastReset!.retainedTokens > 0).toBe(!oversized);
      expect(manager.state.traces[0]).toMatchObject({
        actualInput: 112,
        cacheRead: 100,
        cacheWrite: 2,
      });
      expect(
        JSON.parse(
          JSON.stringify(previous.messages.slice(1), (k, x) =>
            k === "cache_control" ? undefined : x,
          ),
        ),
      ).toEqual(oversized ? [] : manager.state.messages.slice(-10));
      expect(JSON.stringify(previous.messages[0])).toContain("Checkpoint.");
      expect(JSON.stringify(manager.state.messages)).not.toContain(
        "cache_control",
      );
      validatePairs(previous);
    },
  );
}

test("cache markers leave repeated navigation hints and tool history unchanged", async () => {
  const histories = [];
  for (const cache of [false, true]) {
    const m = await ContextManager.initialize({
      root,
      task,
      cache,
      config: contextConfig({}),
    });
    m.startRun();
    m.build();
    for (let i = 0; i < 3; i++) {
      const id = "r" + i;
      m.recordTurn(
        [call(id, "small")],
        [
          {
            id,
            name: "read_file",
            content: "same",
            durationMs: 1,
            isError: false,
            metadata: { retrievable: false, truncated: false },
          },
        ],
      );
      const { messages } = m.build();
      expect(
        JSON.stringify(messages).match(/Repository navigation hints/g),
      ).toHaveLength(1);
    }
    histories.push(
      JSON.stringify(m.build().messages, (key, v) =>
        key === "cache_control" ? undefined : v,
      ),
    );
  }
  expect(histories[0]).toEqual(histories[1]);
});
