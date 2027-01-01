import { numbered } from "../tools/filesystem/citations";
import type Anthropic from "@anthropic-ai/sdk";
import { z } from "zod";
import type { ToolExecution } from "../tools/core/executor";
import { defineTool } from "../tools/core/define-tool";
import { formatResult } from "../tools/core/format";
import type { ContextConfig } from "./config";

const bytes = (s: string) => Buffer.byteLength(JSON.stringify(s)) - 2;
function boundary(text: string, end: number) {
  return end && /[\uD800-\uDBFF]/.test(text[end - 1]!) ? end - 1 : end;
}

// A task-scoped cursor is also safe for non-idempotent commands. Never rerun
// an action just to recover the rest of its already captured output.
export function outputTool(outputs: Map<string, string>) {
  return defineTool({
    name: "read_tool_output",
    description:
      "Continue a cut tool result using its supplied id and UTF-16 offset. Returns captured text without rerunning the tool.",
    schema: z.object({
      id: z.string(),
      offset: z.number().int().nonnegative(),
    }),
    async execute({ id, offset }) {
      const text = outputs.get(id);
      if (
        text === undefined ||
        offset > text.length ||
        boundary(text, offset) !== offset
      )
        throw Error("Unknown result cursor");
      return text.slice(offset);
    },
  });
}

export type Cursor = { name: string; input: Record<string, unknown> };
type Slice = { body: string; next?: Cursor };

export function fileCursor(
  r: ToolExecution,
  config: ContextConfig,
  offset: number,
): Cursor {
  const file = r.file!;
  return {
    name: "read_file",
    input: {
      path: file.path,
      offset,
      ...(config.lines && !r.metadata.lines ? { unit: "utf16" } : {}),
      ...(file.fresh ? { fresh: true } : {}),
    },
  };
}

function delivery(
  r: ToolExecution,
  call: Anthropic.ToolUseBlockParam,
  config: ContextConfig,
  outputs: Map<string, string>,
) {
  const recovery =
    r.name === "read_tool_output" && !r.isError
      ? (call.input as { id: string; offset: number })
      : undefined;
  let full = recovery ? r.content : formatResult(r, config);
  // Native pagination is independent of additional cuts made for this batch.
  if (!r.isError && r.metadata.nextOffset !== undefined) {
    const offset = r.metadata.nextOffset;
    const next = r.file
      ? fileCursor(r, config, offset)
      : { name: call.name, input: { ...(call.input as object), offset } };
    const continuation = { status: "Partial page. Continue with next.", next };
    if ((config.filter && !r.name.startsWith("web_")) || r.metadata.lines)
      full += "\n" + JSON.stringify(continuation);
    else full = JSON.stringify({ ...JSON.parse(full), continuation });
  }
  const file = r.file,
    lines = r.metadata.lines;
  const text = file ? r.content : full;
  function partial(n: number) {
    let end = boundary(text, n);
    if (lines && end > 0 && end < text.length)
      end = text.lastIndexOf("\n", end - 1) + 1;
    const content = text.slice(0, end);
    const offset = lines
      ? lines.start + (content.match(/\n/g)?.length ?? 0)
      : (file?.range[0] ?? 0) + end;
    const next: Cursor = file
      ? fileCursor(r, config, offset)
      : {
          name: "read_tool_output",
          input: {
            id: recovery?.id ?? r.id,
            offset: (recovery?.offset ?? 0) + offset,
          },
        };
    if (file) {
      const requested = (call.input as { limit?: number }).limit;
      const remaining =
        requested === undefined
          ? 0
          : requested - (offset - (lines?.start ?? file.range[0]));
      if (remaining >= (lines ? 1 : 2)) next.input.limit = remaining;
    }
    const body = JSON.stringify({
      status: end
        ? "Partial result. Continue with next."
        : "Result deferred. Continue with next.",
      next,
      ...(file
        ? {
            path: file.path,
            line: file.line,
            start: lines?.start ?? file.range[0],
          }
        : {}),
      content: file && config.lines ? numbered(content, file.line) : content,
    });
    return { body, next };
  }
  const cost = bytes(full);
  const minimum = Math.min(cost, bytes(partial(0).body));
  return {
    cost,
    minimum,
    fit(limit: number, defer: boolean): Slice {
      if (cost <= limit && !defer) return { body: full };
      let lo = 0,
        hi = defer ? -1 : Math.min(text.length - 1, limit),
        best = partial(0);
      while (lo <= hi) {
        const mid = (lo + hi) >>> 1,
          p = partial(mid);
        if (bytes(p.body) <= limit) {
          best = p;
          lo = mid + 1;
        } else hi = mid - 1;
      }
      if (!file && !recovery) outputs.set(r.id, full);
      return best;
    },
  };
}

// Measure empty wrappers in the actual model envelope first. Allocate only
// escaped string bytes here. Reserve every recovery cursor before sharing spare
// space, satisfying small results first regardless of original call order.
export function shareBatch(
  results: ToolExecution[],
  calls: Anthropic.ToolUseBlockParam[],
  {
    config,
    outputs,
    room,
    canReset,
    loop,
    duplicates,
    intervals,
    recoveryRoom,
  }: {
    config: ContextConfig;
    outputs: Map<string, string>;
    room: number;
    canReset: boolean;
    loop: boolean;
    intervals?: (string | undefined)[];
    duplicates: (string | undefined)[];
    recoveryRoom: () => number;
  },
) {
  const originals = results.map((r, i) =>
    delivery(r, calls[i]!, config, outputs),
  );
  let plans = originals.map((plan, i) => {
    const unchanged = duplicates[i];
    if (!unchanged && !intervals?.[i]) return plan;
    const body = intervals?.[i] ?? JSON.stringify({ unchanged });
    return {
      cost: bytes(body),
      minimum: bytes(body),
      fit: (limit: number, defer: boolean): Slice =>
        defer ? plan.fit(limit, true) : { body },
    };
  });
  let minimum = plans.reduce((n, p) => n + p.minimum, 0);
  // Duplicate pointers may lose their targets on reset. Fit original
  // results again against the new history budget, including continuations.
  const reset = canReset && (minimum > room || loop);
  if (reset) {
    plans = originals;
    minimum = plans.reduce((sum, plan) => sum + plan.minimum, 0);
    room = recoveryRoom();
  }
  // Never advance past bytes the model won't see on a checkpoint-only reset.
  const defer = reset && room < minimum;
  let free = Math.max(0, room - minimum);
  const order = plans
    .map((p, i) => ({ ...p, i }))
    .sort((a, b) => a.cost - a.minimum - (b.cost - b.minimum));
  const bodies: string[] = [];
  const continuations = new Map<string, Cursor>();
  for (const [j, p] of order.entries()) {
    const slice = p.fit(
      p.minimum + Math.floor(free / (order.length - j)),
      defer,
    );
    bodies[p.i] = slice.body;
    free -= bytes(slice.body) - p.minimum;
    if (slice.next) continuations.set(results[p.i]!.id, slice.next);
  }
  return { bodies, reset, continuations };
}
