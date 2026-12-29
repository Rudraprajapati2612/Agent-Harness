import { page } from "../../memory/pages";
import { z } from "zod";
import { defineTool } from "../core/define-tool";
import type { ToolContext } from "../core/types";
import { readText, FileReadError } from "./document";

const read = defineTool({
  name: "read_file",
  description:
    "Read one workspace file as text, including PDF, Word, Excel, PowerPoint, OpenDocument, RTF, EPUB, Markdown and code. Pass offset and limit to page through text. Offsets are zero-based UTF-16 units. Use nextOffset to continue.",
  schema: z.object({
    fresh: z
      .boolean()
      .optional()
      .describe("Bypass cached pages for explicit verification"),
    path: z.string().min(1),
    offset: z.number().int().nonnegative().default(0),
    limit: z.number().int().min(2).max(12000).default(12000),
  }),
  async execute(request, { root, evidence }) {
    return evidence
      ? evidence.read(root, request)
      : page(await readText(root, request.path), request);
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
    if (legacy.success) return readText(context.root, legacy.data.path);
    return read.execute(input, context);
  },
};

export const lineReadTool = defineTool({
  name: "read_file",
  description:
    "Read workspace text or documents. Default offset is line 1. limit counts whole lines. Omit limit for a bounded page, continue at nextOffset. For very long lines use unit=utf16 (zero-based characters). fresh bypasses cache.",
  schema: z.object({
    path: z.string().min(1),
    offset: z.number().int().nonnegative().optional(),
    limit: z.number().int().positive().optional(),
    fresh: z.boolean().optional(),
    unit: z.enum(["lines", "utf16"]).optional(),
  }),
  async execute(input, context) {
    if ((context.pageBudget ?? 1) < 1)
      throw new FileReadError(
        "Batch budget exhausted. Request this page separately.",
      );
    if (input.unit === "utf16") return read.executeResult(input, context);
    if (!context.evidence || !context.config)
      throw Error("Missing line context");
    const offset = input.offset ?? 1,
      explicit = input.limit !== undefined;
    if (offset < 1) throw new FileReadError("Line offsets begin at 1.");
    const tokens = Math.min(
      explicit ? context.config.range : context.config.page,
      context.pageBudget ?? context.config.input,
    );
    return context.evidence.read(context.root, {
      ...input,
      offset,
      limit: input.limit ?? 0,
      lines: { explicit, tokens },
    });
  },
});
