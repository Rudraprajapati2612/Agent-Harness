import z from "zod";
import { readdir } from "node:fs/promises";
import { defineTool } from "../core/define-tool";
import { safePath } from "./safe_path";

export const listFileTool = defineTool({
  name: "list_files",
  description: `
   List files and folders inside a project directory.
    Use '.' for the project root.
`,
  schema: z.object({
    path: z.string().min(1),
  }),

  async execute({ path }, context) {
    const sp = await safePath(context.root, path);

    const entries = await readdir(sp, {
      withFileTypes: true,
    });

    const content =
      entries
        .filter((e) => !["node_modules", "target", ".git"].includes(e.name))
        .map((e) => (e.isDirectory() ? e.name + "/" : e.name))
        .join("\n") || "(empty)";
    return {
      content,
      metadata: { source: path, retrievable: true, truncated: false },
    };
  },
});
