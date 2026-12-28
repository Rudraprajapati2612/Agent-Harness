import { z } from "zod";
import { defineTool } from "../core/define-tool";
import type { ToolContext } from "../core/types";
import { readText } from "./document";

const read = defineTool({
  name: "read_file",
  description:
    "Read one workspace file as text, including PDF, Word, Excel, PowerPoint, OpenDocument, RTF, EPUB, Markdown and code. Pass offset and limit to page through text. Offsets are zero-based UTF-16 units. Use nextOffset to continue.",
  schema: z.object({
    path: z.string().min(1),
    offset: z.number().int().nonnegative().default(0),
    limit: z.number().int().min(2).max(12000).default(12000),
  }),
  async execute({ path, offset, limit }, { root }) {
    const text = await readText(root, path);
    if (offset > text.length) throw new Error("Offset exceeds file length");
    let end = Math.min(text.length, offset + limit);
    // Avoid splitting a supplementary character between consecutive pages.
    if (end < text.length && /[\uD800-\uDBFF]/.test(text.charAt(end - 1)))
      end--;
    return {
      content: text.slice(offset, end),
      metadata: {
        source: path,
        offset,
        totalChars: text.length,
        retrievable: true,
        truncated: end < text.length,
        ...(end < text.length && { nextOffset: end }),
      },
    };
  },
});

// Preserve unpaged reads for existing string callers. Model-facing calls use
// executeResult, which always reports a continuation when more text exists.
export const readfileTool = {
  ...read,
  async execute(input: unknown, context: ToolContext) {
    const legacy = z
      .object({ path: z.string().min(1) })
      .strict()
      .safeParse(input);
    if (legacy.success)
      return readText(context.root, legacy.data.path);
    return read.execute(input, context);
  },
};
