import { afterAll, beforeAll, expect, test } from "bun:test";
import {
  copyFile,
  mkdir,
  mkdtemp,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { executeCall, runTool, runToolResult } from "../core/executor";

const root = await mkdtemp(join(tmpdir(), "orbit-docs-"));
const dir = join(root, "reports");
beforeAll(async () => {
  await mkdir(dir);
  for (const ext of ["pdf", "docx"])
    await copyFile(
      join(import.meta.dir, "fixtures", "sample." + ext),
      join(dir, "April." + ext.toUpperCase()),
    );
  await writeFile(join(dir, "notes.md"), "# April\n");
});
afterAll(() => rm(root, { recursive: true, force: true }));

test("discover and page through workspace documents alongside Markdown", async () => {
  const listing = await runTool(root, "list_files", { path: "reports" });
  for (const [name, expected] of [
    ["April.PDF", "PDF sample text"],
    ["April.DOCX", "Word sample text"],
    ["notes.md", "# April\n"],
  ] as const) {
    const path = "reports/" + name;
    expect(listing).toContain(name);
    const hits = await runTool(root, "search_files", {
      query: name.toLowerCase(),
      path: "reports",
    });
    expect(JSON.parse(hits)).toEqual([{ path }]);
    const first = await runToolResult({ root }, "read_file", {
      path,
      limit: 5,
    });
    expect(first.metadata).toMatchObject({
      source: path,
      nextOffset: 5,
      truncated: true,
    });
    const rest = await runToolResult({ root }, "read_file", {
      path,
      offset: first.metadata.nextOffset,
    });
    expect(first.content + rest.content).toBe(expected);
    expect(await runTool(root, "read_files", { path })).toBe(expected);
  }
});

test("unreadable files produce safe tool errors", async () => {
  await writeFile(join(root, "broken.pdf"), "not a PDF");
  await writeFile(join(root, "binary.bin"), "\0abc");
  await symlink(
    join(import.meta.dir, "fixtures/sample.pdf"),
    join(root, "outside.pdf"),
  );
  for (const [path, message] of [
    ["reports", "list_files"],
    ["broken.pdf", "Cannot extract text"],
    ["binary.bin", "Unsupported binary"],
    ["outside.pdf", "Tool failed"],
  ] as const) {
    const result = await executeCall(
      { root },
      { name: "read_file", id: "r", input: { path } },
    );
    expect(result.isError).toBe(true);
    expect(result.content).toContain(message);
    expect(result.content).not.toContain(root);
  }
});
