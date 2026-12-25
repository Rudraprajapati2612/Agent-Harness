import { test, expect, afterAll } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import type Anthropic from "@anthropic-ai/sdk";
import { runAgent } from "./agent";
import { ContextManager } from "../ContextManager/manager";
import { executeCall } from "../tools/core/executor";
import { createRegistry } from "../tools";
import {
  BudgetExceeded,
  fitContext,
  estimateTokens,
  OUTPUT_TOKENS,
} from "../ContextManager/budget";

const base = await mkdtemp(join(tmpdir(), "agent-tests-"));
const root = join(base, "project");
await Bun.write(join(root, "main.ts"), "export const value=42");
await Bun.write(join(root, "long.txt"), "x".repeat(13000));
afterAll(() => rm(base, { recursive: true, force: true }));

function call(
  id: string,
  name: string,
  input: unknown,
): Anthropic.ToolUseBlock {
  return { type: "tool_use", id, name, input, caller: { type: "direct" } };
}
const task = "Read main.ts";
const entry = call("r1", "read_file", { path: "main.ts" });
const done = {
  stop_reason: "end_turn",
  content: [{ type: "text", text: "42", citations: null }],
} as const;
const final = () => structuredClone({ ...done, content: [...done.content] });

test("agent prepares each turn and records usage, evidence and raw history", async () => {
  let turn = 0;
  const result = await runAgent({
    root,
    task,
    logDir: join(base, "run"),
    cache: true,
    send: async (req) => {
      expect(req.max_tokens).toBe(4096);
      expect(
        req.tools?.map((t) => ("name" in t ? t.name : undefined)),
      ).toContain("update_notes");
      expect(
        req.tools?.map((t) => ("name" in t ? t.name : undefined)),
      ).not.toContain("web_search");
      const blocks = req.messages.at(-1)!.content;
      if (typeof blocks === "string") throw new Error("Missing context");
      expect(blocks.at(-2)).toMatchObject({
        cache_control: { type: "ephemeral" },
      });
      expect(blocks.at(-1)).not.toHaveProperty("cache_control");
      turn++;
      if (turn === 1)
        return {
          content: [entry],
          stop_reason: "tool_use",
          usage: {
            input_tokens: 30,
            cache_creation_input_tokens: 10,
            output_tokens: 5,
          },
        };
      if (turn === 2)
        return {
          content: [
            call("n", "update_notes", {
              text: "value is 42",
              evidence: ["r1"],
            }),
          ],
          stop_reason: "tool_use",
        };
      expect(JSON.stringify(blocks)).toContain("value is 42");
      return {
        ...final(),
        usage: {
          input_tokens: 25,
          cache_read_input_tokens: 20,
          output_tokens: 4,
        },
      };
    },
  });
  expect(result.output).toBe("42");
  expect(result.state.filesRead).toEqual(["main.ts"]);
  expect(result.state.tokens).toMatchObject({
    peakInput: 45,
    totalInput: 85,
    output: 9,
  });
  expect(result.state.messages).toHaveLength(6);
  expect(JSON.stringify(result.state.messages)).not.toContain(
    "Repository navigation hints",
  );
  expect(result.state.memory.recent().notes[0]?.evidence).toEqual(["r1"]);
  const second = await ContextManager.initialize({ root, task });
  expect(second.state.sessionId).not.toBe(result.state.sessionId);
  expect(second.state.memory.notes).toHaveLength(0);
  const bad = await executeCall(
    second.toolContext,
    call("n2", "update_notes", { text: "wrong session", evidence: ["r1"] }),
    second.registry,
  );
  expect(bad.isError).toBe(true);
  const notes = await executeCall(
    second.toolContext,
    call("n3", "read_notes", {}),
    second.registry,
  );
  expect(JSON.parse(notes.content).observations).toEqual([]);
});

test("pending calls cannot be skipped, mismatched or recorded twice", async () => {
  const m = await ContextManager.initialize({ root, task });
  m.recordAssistant({ content: [entry], stop_reason: "tool_use" });
  expect(() => m.build()).toThrow();
  const result = await executeCall(m.toolContext, entry, m.registry);
  expect(() => m.recordToolResults([{ ...result, id: "other" }])).toThrow();
  m.recordToolResults([result]);
  expect(() => m.recordToolResults([result])).toThrow();
  expect(m.build().messages).toHaveLength(3);
});

test("pruning and compaction operate only on prepared complete exchanges", async () => {
  const m = await ContextManager.initialize({ root, task, budget: false });
  for (let i = 0; i < 5; i++) {
    const c = call("c" + i, "read_file", {
      path: i === 0 ? "long.txt" : "main.ts",
    });
    m.recordTurn([c], [await executeCall(m.toolContext, c, m.registry)]);
  }
  const raw = JSON.stringify(m.state.messages);
  const request = m.build();
  const reserved = OUTPUT_TOKENS + 1024;
  const prune = fitContext(
    request,
    m.state,
    estimateTokens(request) + reserved - 500,
  );
  expect(prune.pruned).toBe(1);
  expect(prune.compacted).toBe(0);
  expect(m.state.truncations).toHaveLength(1);
  const compact = fitContext(
    request,
    m.state,
    estimateTokens(request) + reserved - 40,
  );
  expect(compact.compacted).toBeGreaterThan(0);
  expect(compact.estimatedInput).toBeLessThanOrEqual(compact.availableInput);
  expect(request.messages.slice(-2)).toEqual(m.build().messages.slice(-2));
  expect(request.messages.length % 2).toBe(1);
  expect(JSON.stringify(m.state.messages)).toBe(raw);
  expect(() => fitContext(m.build(), m.state, reserved + 1)).toThrow(
    BudgetExceeded,
  );
});

test("budget overflow stops before sending a request", async () => {
  let sent = false;
  const result = await runAgent({
    root,
    task,
    budget: 5121,
    logDir: join(base, "overflow"),
    send: async () => {
      sent = true;
      return final();
    },
  });
  expect(sent).toBe(false);
  expect(result.reason).toBe("context_budget");
});

test("retrieval-only evaluation omits memory, web and cache and records truncation", async () => {
  const result = await runAgent({
    root,
    task,
    memory: false,
    budget: false,
    logDir: join(base, "benchmark"),
    send: async (req) => {
      expect(req.tools?.map((t) => ("name" in t ? t.name : undefined))).toEqual(
        ["list_files", "read_file", "search_files", "search_content"],
      );
      expect(JSON.stringify(req)).not.toContain("cache_control");
      return { stop_reason: "max_tokens", content: [entry] };
    },
  });
  expect(result.reason).toBe("max_tokens");
  expect(result.state.executions).toHaveLength(0);
  expect(result.state.truncations).toHaveLength(1);
  expect(result.state.budgets).toHaveLength(0);
});

test("web scrape validates URLs and pages mocked Markdown offline", async () => {
  const registry = createRegistry({ web: true });
  const saved = globalThis.fetch,
    key = process.env.FIRECRAWL_API_KEY;
  let count = 0;
  try {
    process.env.FIRECRAWL_API_KEY = "fixture";
    globalThis.fetch = Object.assign(
      async () => {
        count++;
        return Response.json({
          success: true,
          data: { markdown: "z".repeat(12345) },
        });
      },
      { preconnect: saved.preconnect },
    );
    for (const url of [
      "file:///tmp/doc",
      "http://127.0.0.1",
      "https://user:pass@example.org",
    ]) {
      expect(
        (
          await executeCall(
            { root },
            call("w", "web_scrape", { url }),
            registry,
          )
        ).isError,
      ).toBe(true);
    }
    expect(count).toBe(0);
    const page = await executeCall(
      { root },
      call("w", "web_scrape", { url: "https://example.org/guide" }),
      registry,
    );
    expect(page.metadata.nextOffset).toBe(12000);
    expect(count).toBe(1);
  } finally {
    globalThis.fetch = saved;
    if (key === undefined) delete process.env.FIRECRAWL_API_KEY;
    else process.env.FIRECRAWL_API_KEY = key;
  }
});

test("turn limit, failed tools and model errors are captured without leaking secrets", async () => {
  let turn = 0;
  const stopped = await runAgent({
    root,
    task,
    logDir: join(base, "limit"),
    send: async () => {
      turn++;
      return {
        stop_reason: "tool_use",
        content: [call("f" + turn, "read_file", { path: "missing.ts" })],
      };
    },
  });
  expect(stopped.reason).toBe("turn_limit");
  expect(stopped.state.errors).toHaveLength(20);
  expect(stopped.state.messages).toHaveLength(41);

  const logDir = join(base, "failure");
  const previous = process.env.AICREDITS_API_KEY;
  const secret = "fake-for-redaction-only";
  process.env.AICREDITS_API_KEY = secret;
  try {
    await expect(
      runAgent({
        root,
        task: secret,
        logDir,
        send: async () => {
          throw new Error(secret);
        },
      }),
    ).rejects.toThrow("Model request failed");
    for (const name of ["turn-1", "turn-1-error", "session"]) {
      const raw = await Bun.file(join(logDir, name + ".json")).text();
      expect(raw.includes(secret)).toBe(false);
      expect(() => JSON.parse(raw)).not.toThrow();
    }
  } finally {
    if (previous === undefined) delete process.env.AICREDITS_API_KEY;
    else process.env.AICREDITS_API_KEY = previous;
  }
});
