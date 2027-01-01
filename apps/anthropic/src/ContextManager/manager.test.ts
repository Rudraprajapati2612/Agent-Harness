import { beforeAll, afterAll, expect, test } from "bun:test";
import { mkdtemp, mkdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type Anthropic from "@anthropic-ai/sdk";
import { ContextManager } from "./manager";
import { executeCall, runTool, runToolResult } from "../tools/core/executor";
import { webSearchTool } from "../tools/web_search/web";
import { ToolRegistry } from "../tools/core/registry";
import { readfileTool } from "../tools/filesystem/read_file";

const root = await mkdtemp(join(tmpdir(), "context-test-"));
const file = "apps/demo/main.ts";
const task = "Find dispatchJob in the demo app";
const large = "x".repeat(11999) + "🚲\n" + "x".repeat(10000) + "needle42";
let manager: ContextManager;

beforeAll(async () => {
  await mkdir(join(root, "apps/demo"), { recursive: true });
  await writeFile(join(root, "AGENTS.md"), "Project rules here");
  await writeFile(
    join(root, file),
    'import {run} from "./helper";\nexport function dispatchJob() {run()}',
  );
  await writeFile(
    join(root, "apps/demo/helper.ts"),
    "export function run() {}",
  );
  await writeFile(join(root, "large.lock"), large);
  await writeFile(join(root, "other.ts"), "export const uniqueFocus = 42");
  await writeFile(join(root, ".gitignore"), "skipped.txt\n");
  for (const path of [
    ".env",
    "skipped.txt",
    "bench/tasks.json",
    "node_modules/a.js",
    "logs/run.txt",
    "key.pem",
  ]) {
    await Bun.write(join(root, path), "neverIndexMe");
  }
  await writeFile(join(root, "binary.dat"), "\0neverIndexMe");
  await symlink(join(root, ".env"), join(root, "alias"));
  manager = await ContextManager.initialize({ root, task });
});
afterAll(async () => {
  await rm(root, { recursive: true, force: true });
});

test("map, local imports and focus are computed without mutating previous requests", () => {
  const first = manager.build();
  expect(first.system).toContain("Project rules here");
  expect(JSON.stringify(first.messages)).toContain(task);
  expect(JSON.stringify(first.messages)).toContain("apps/demo");
  expect(first.tools.map((t) => t.name)).toContain("search_content");
  expect(manager.repository.relevant(task).map((d) => d.path)).toEqual([
    file,
    "apps/demo/helper.ts",
  ]);
  const next = manager.build("uniqueFocus");
  expect(next.messages).not.toEqual(first.messages);
  expect(manager.build()).toEqual(first);
});

test("index skips ignored, sensitive, benchmark and binary files", async () => {
  expect([...manager.repository.search("content", "neverIndexMe")]).toEqual([]);
  expect([...manager.repository.search("files", "alias")]).toEqual([]);
  for (const path of [".env", "alias", ".."]) {
    await expect(
      runToolResult(manager.toolContext, "read_file", { path }),
    ).rejects.toThrow();
  }
  await expect(
    runToolResult({ ...manager.toolContext, root: tmpdir() }, "search_files", {
      query: "main",
    }),
  ).rejects.toThrow();
});

test("recover content beyond a page, with UTF-16 offsets and no broken pairs", async () => {
  const context = manager.toolContext;
  const path = "large.lock";
  const first = await runToolResult(context, "read_file", {
    path,
    unit: "utf16",
  });
  expect(first.metadata).toMatchObject({
    truncated: true,
    nextOffset: 11999,
    totalChars: large.length,
    source: path,
  });
  const second = await runToolResult(context, "read_file", {
    path,
    offset: first.metadata.nextOffset,
    unit: "utf16",
  });
  expect(first.content + second.content).toBe(large);
  expect(second.metadata.truncated).toBe(false);
  const search = await runToolResult(
    { ...context, config: { ...context.config, lines: false } },
    "search_content",
    {
      query: "needle42",
      path,
    },
  );
  const hit = JSON.parse(search.content)[0];
  expect(hit.line).toBe(2);
  const result = await runToolResult(context, "read_file", {
    path,
    unit: "utf16",
    offset: hit.offset,
  });
  expect(result.content).toBe("needle42");
  expect(await runTool(root, "read_file", { path })).toBe(large);
});

test("file search supports scoped pages and rejects invalid inputs", async () => {
  const params = { query: ".TS", path: "./apps/demo/", limit: 1 };
  const page = await runToolResult(manager.toolContext, "search_files", params);
  expect(page.metadata.nextOffset).toBe(1);
  const more = await runToolResult(manager.toolContext, "search_files", {
    ...params,
    offset: 1,
  });
  expect(more.metadata.sources).toEqual([file]);
  expect(more.metadata.truncated).toBe(false);
  await expect(
    runToolResult(manager.toolContext, "search_content", { query: "" }),
  ).rejects.toThrow();
});

test("complete batches preserve IDs, assistant blocks and errors across builds", async () => {
  const session = await ContextManager.initialize({ root, task });
  const calls: Anthropic.ToolUseBlock[] = [
    {
      type: "tool_use",
      caller: { type: "direct" },
      id: "a",
      name: "read_file",
      input: { path: file },
    },
    {
      type: "tool_use",
      caller: { type: "direct" },
      id: "b",
      name: "search_content",
      input: { query: "" },
    },
  ];
  const results = await Promise.all(
    calls.map((c) => executeCall(session.toolContext, c)),
  );
  expect(results[1]?.isError).toBe(true);
  expect(results[0]?.durationMs).toBeGreaterThanOrEqual(0);
  expect(() => session.recordTurn(calls, results.slice(1))).toThrow();
  expect(() => session.recordTurn(calls, [results[0]!, results[0]!])).toThrow();
  expect(session.build().messages).toHaveLength(1);
  session.recordTurn(calls, results.reverse());
  const prepared = session.build();
  expect(prepared.messages[1]?.content).toEqual(calls);
  expect(prepared.messages[2]?.content).toMatchObject([
    { type: "tool_result", tool_use_id: "a", is_error: false },
    { type: "tool_result", tool_use_id: "b", is_error: true },
    { type: "text" },
  ]);
  expect(JSON.stringify(prepared.messages)).toContain("dispatchJob");
  expect(session.build()).toEqual(prepared);
  expect(manager.build().messages).toHaveLength(1);
});

test("tools are pulled from the registry at build time", async () => {
  const registry = new ToolRegistry();
  registry.register(readfileTool);
  const session = await ContextManager.initialize({ root, task, registry });
  expect(session.build().tools).toHaveLength(1);
  registry.register(webSearchTool);
  expect(session.build().tools).toHaveLength(2);
});
