import { FileReadError } from "./document";
import type { ReadRequest } from "../../memory/pages";
import type { ToolResult } from "../core/types";

export class RangeErrorForRead extends FileReadError {}
export interface LineRequest {
  tokens: number;
  explicit: boolean;
}

// Source is never split inside a line. Character positions stay internal so
// P0 can compare the exact same span across both range conventions.
export function linePage(
  text: string,
  request: ReadRequest,
  prior?: ToolResult,
) {
  const { offset, limit, path } = request;
  const { tokens, explicit } = request.lines!;
  const previous = prior?.metadata.lines;
  let total = previous?.total ?? 0;
  if (!previous) {
    for (let i = 0; i < text.length; i++) if (text[i] === "\n") total++;
    if (text && !text.endsWith("\n")) total++;
  }
  if (offset > Math.max(1, total))
    throw new RangeErrorForRead(
      "Line outside file. Use a one-based offset within " + total + " lines.",
    );
  let start = 0;
  for (let i = previous?.start ?? 1; i < offset; i++)
    start = text.indexOf("\n", start) + 1;
  let end = start,
    bytes = 0,
    last = offset - 1;
  while (end < text.length && (!explicit || last - offset + 1 < limit)) {
    const newline = text.indexOf("\n", end);
    const next = newline < 0 ? text.length : newline + 1;
    const size =
      next - end > tokens * 3
        ? Infinity
        : Buffer.byteLength(JSON.stringify(text.slice(end, next))) - 2;
    if (bytes + size > tokens * 3) {
      if (end === start)
        throw new RangeErrorForRead(
          "One line exceeds the page budget. Use unit=utf16 with offset=" +
            ((prior?.file?.range[0] ?? 0) + start) +
            " and a smaller character limit.",
        );
      if (explicit)
        throw new RangeErrorForRead(
          "Requested lines exceed the budget. Retry with limit=" +
            (last - offset + 1) +
            ".",
        );
      break;
    }
    bytes += size;
    end = next;
    last++;
  }
  const charStart = (prior?.file?.range[0] ?? 0) + start;
  const result: ToolResult = {
    content: text.slice(start, end),
    metadata: {
      source: path,
      offset,
      totalChars: prior?.metadata.totalChars ?? text.length,
      retrievable: true,
      truncated: last < total,
      lines: {
        start: offset,
        end: last,
        total,
        ...(explicit && { requestedLimit: limit }),
      },
      ...(last < total && { nextOffset: last + 1 }),
    },
  };
  return { result, charStart };
}
