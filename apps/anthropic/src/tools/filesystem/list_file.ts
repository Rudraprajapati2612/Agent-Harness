import { relative } from "node:path";
import { realpath } from "node:fs/promises";
import z from "zod";
import { readdir } from "node:fs/promises";
import { defineTool } from "../core/define-tool";
import { safePath } from "./safe_path";

export function listingTool(filtered: boolean) {
  return defineTool({
    name: "list_files",
    description: `
   List files and folders inside a project directory.
    Use '.' for the project root.
`,
    schema: z.object({
      ...(filtered
        ? { offset: z.number().int().nonnegative().optional() }
        : {}),
      path: z.string().min(1),
    }),

    async execute({ path, offset: cursor }, context) {
      const offset = typeof cursor === "number" ? cursor : 0;
      const sp = await safePath(context.root, path);

      const entries = await readdir(sp, {
        withFileTypes: true,
      });

      if (filtered) {
        const visible = entries.filter(
          (e) => !["node_modules", "target", ".git"].includes(e.name),
        );
        visible.sort((a, b) =>
          a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
        );
        const dirs = visible.filter((e) => e.isDirectory()).length;
        const names: string[] = [];
        let bytes = 0;
        for (const e of visible.slice(offset)) {
          const name =
            JSON.stringify(e.name).slice(1, -1) + (e.isDirectory() ? "/" : "");
          bytes += Buffer.byteLength(name) + 1;
          if (bytes > 6000 && names.length) break;
          names.push(name);
        }
        const next = offset + names.length,
          truncated = next < visible.length;
        return {
          content: names.join("\n"),
          metadata: {
            source: relative(await realpath(context.root), sp) || ".",
            offset,
            retrievable: true,
            truncated,
            ...(truncated && { nextOffset: next }),
            listing: {
              files: visible.length - dirs,
              dirs,
              ignored: entries.length - visible.length,
              shown: names.length,
            },
          },
        };
      }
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
}
export const listFileTool = listingTool(false);
