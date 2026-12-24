import { z } from "zod";
import { realpath } from "node:fs/promises";
import { RepositoryIndex, type Match } from "../../retrieval/repository";
import { defineTool } from "../core/define-tool";

function searchTool(kind: "files" | "content") {
  return defineTool({
    name: "search_" + kind,
    description:
      (kind === "files"
        ? "Find indexed text files by case-insensitive path substring."
        : "Find exact case-sensitive code or text. Each hit gives a line and a UTF-16 offset for read_files.") +
      " Optional path restricts search to a relative file or directory. Use nextOffset to page through matches.",
    schema: z.object({
      query: z
        .string()
        .min(1)
        .max(200)
        .regex(/^[^\r\n]+$/),
      path: z.string().optional(),
      offset: z.number().int().nonnegative().default(0),
      limit: z.number().int().min(1).max(20).default(10),
    }),
    async execute({ query, path, offset, limit }, context) {
      const index =
        context.repository ?? (await RepositoryIndex.create(context.root));
      if (index.root !== (await realpath(context.root)))
        throw new Error("Repository root mismatch");
      const scope = path
        ?.replace(/^\.\/?$/, "")
        .replace(/^\.\//, "")
        .replace(/\/$/, "");
      const matches: Match[] = [];
      let count = 0;
      for (const hit of index.search(kind, query, scope)) {
        if (count++ < offset) continue;
        matches.push(hit);
        if (matches.length > limit) break;
      }
      const truncated = matches.length > limit;
      if (truncated) matches.pop();
      return {
        content: JSON.stringify(matches),
        metadata: {
          sources: [...new Set(matches.map((hit) => hit.path))],
          retrievable: true,
          indexLimited: index.limited,
          truncated,
          offset,
          ...(truncated && { nextOffset: offset + limit }),
        },
      };
    },
  });
}

export const searchFilesTool = searchTool("files");
export const searchContentTool = searchTool("content");
