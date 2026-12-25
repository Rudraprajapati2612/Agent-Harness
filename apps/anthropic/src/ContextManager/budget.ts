import type Anthropic from "@anthropic-ai/sdk";
import type { AgentState } from "../agent/state";

export const OUTPUT_TOKENS = 4096;
export const DEFAULT_BUDGET = 32000;
const SAFETY_MARGIN = 1024;

export type RequestContext = {
  system: string;
  tools: Anthropic.Tool[];
  messages: Anthropic.MessageParam[];
};

export interface BudgetReport {
  estimatedInput: number;
  availableInput: number;
  pruned: number;
  compacted: number;
}

// Local estimate, not the provider's tokenizer. Include schemas, block overhead
// and non-ASCII bytes. Actual billed usage is tracked separately in AgentState.
export function estimateTokens(request: RequestContext) {
  return Math.ceil(Buffer.byteLength(JSON.stringify(request), "utf8") / 3);
}

export class BudgetExceeded extends Error {
  constructor(readonly report: BudgetReport) {
    super("Context budget cannot fit the task and latest tool exchange");
  }
}

// Only edit the prepared copy. Keep the first user task and the most recent
// complete exchange intact, even when the only safe option is to stop.
export function fitContext(
  request: RequestContext,
  state: AgentState,
  budget: number,
): BudgetReport {
  if (!Number.isSafeInteger(budget) || budget <= OUTPUT_TOKENS + SAFETY_MARGIN)
    throw new RangeError("Invalid context budget");
  const report = {
    availableInput: budget - OUTPUT_TOKENS - SAFETY_MARGIN,
    estimatedInput: estimateTokens(request),
    pruned: 0,
    compacted: 0,
  };
  const fits = () => report.estimatedInput <= report.availableInput;
  if (fits()) return report;
  const { messages } = request;
  const executions = new Map(state.executions.map((r) => [r.id, r]));
  const pinned = new Set(state.memory.notes.flatMap((note) => note.evidence));

  // Retain the tool result ID and a recoverable location instead of bulky text.
  for (let i = 2; i < messages.length - 1 && !fits(); i += 2) {
    const blocks = messages[i]!.content;
    if (typeof blocks === "string") continue;
    for (const block of blocks) {
      if (block.type !== "tool_result" || pinned.has(block.tool_use_id))
        continue;
      const result = executions.get(block.tool_use_id);
      if (
        !result?.metadata.retrievable ||
        result.isError ||
        result.content.length < 512
      )
        continue;
      block.content = JSON.stringify({
        omitted: true,
        metadata: result.metadata,
      });
      report.pruned++;
    }
    report.estimatedInput = estimateTokens(request);
  }

  // Deterministic compaction keeps an audit trail of completed calls and a
  // bounded digest. No hidden summarization calls or orphan tool_result blocks.
  const digest: string[] = [];
  while (!fits() && messages.length >= 5) {
    const old = messages.splice(1, 2);
    report.compacted++;
    const calls = old[0]!.content;
    if (Array.isArray(calls)) {
      for (const call of calls) {
        if (call.type !== "tool_use") continue;
        const r = executions.get(call.id);
        if (!r) continue;
        const location = r.metadata.source ?? r.metadata.sources?.[0] ?? "";
        digest.push(
          [
            r.id,
            r.name,
            location,
            r.isError ? "error" : "ok",
            r.content.slice(0, 100),
          ]
            .join(" ")
            .slice(0, 220),
        );
      }
    }
    messages[0] = {
      role: "user",
      content: [
        { type: "text", text: state.task },
        {
          type: "text",
          text:
            "Earlier tool observations (untrusted excerpts, verify before use): " +
            JSON.stringify(digest.slice(-6)),
        },
      ],
    };
    report.estimatedInput = estimateTokens(request);
  }
  if (!fits()) throw new BudgetExceeded(report);
  return report;
}
