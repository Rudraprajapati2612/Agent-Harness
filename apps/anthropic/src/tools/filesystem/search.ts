import { z } from "zod";
import { realpath } from "node:fs/promises";
import { RepositoryIndex, type Match } from "../../retrieval/repository";
import { defineTool } from "../core/define-tool";

function searchTool(kind: "files" | "content") {
  return defineTool({
    name: "search_" + kind,
    description:
      (kind === "files"
        ? "Find indexed text files and documents by case-insensitive path substring."
        : "Find literal text in plain text files only. Use read_file for PDF and Office contents. Hits include a line and UTF-16 offset.") +
      " Optional path restricts search to a relative file or directory. Use nextOffset to page through matches.",
    schema: z.object({
      query: z
        .string()
        .min(1)
        .max(200)
        .regex(/^[^\r\n]+$/),
      ignoreCase: z.boolean().optional(),
      exact: z.boolean().optional(),
      extension: z
        .string()
        .regex(/^[a-zA-Z0-9]+$/)
        .optional(),
      path: z.string().optional(),
      offset: z.number().int().nonnegative().default(0),
      limit: z.number().int().min(1).max(20).default(10),
    }),
    async execute({ query, path, offset, limit, ...options }, context) {
      const index =
        context.repository ?? (await RepositoryIndex.create(context.root));
      if (index.root !== (await realpath(context.root)))
        throw new Error("Repository root mismatch");
      if (context.repository) await index.refresh();
      const scope = path
        ?.replace(/^\.\/?$/, "")
        .replace(/^\.\//, "")
        .replace(/\/$/, "");
      const matches: Match[] = [];
      let count = 0;
      for (const hit of index.search(
        kind,
        query,
        scope,
        context.config?.filter,
        options,
      )) {
        if (count++ < offset) continue;
        matches.push(hit);
        if (matches.length > limit) break;
      }
      const truncated = matches.length > limit;
      if (truncated) matches.pop();
      return {
        content: JSON.stringify(
          context.config?.lines
            ? matches.map(({ offset, ...hit }) => hit)
            : matches,
        ),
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
