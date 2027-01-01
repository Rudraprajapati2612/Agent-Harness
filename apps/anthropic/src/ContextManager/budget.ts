import { formatResult } from "../tools/core/format";
import { protectedGroup, type Selection } from "./assembler";
import type Anthropic from "@anthropic-ai/sdk";
import type { AgentState } from "../agent/state";

export { OUTPUT_TOKENS, DEFAULT_BUDGET } from "./config";

export type RequestContext = {
  system: string | Anthropic.TextBlockParam[];
  tools: Anthropic.Tool[];
  tool_choice?: { type: "none" };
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
export function estimateTokens(
  request: RequestContext | Anthropic.MessageCreateParams,
) {
  return Math.ceil(Buffer.byteLength(JSON.stringify(request), "utf8") / 3);
}

export class BudgetExceeded extends Error {
  constructor(
    readonly report: BudgetReport,
    readonly guard:
      | "initial"
      | "append"
      | "standalone"
      | "redacted"
      | "checkpoint" = "initial",
    public request?: RequestContext,
  ) {
    super("Context budget cannot fit the task and latest tool exchange");
  }
}

// Only edit the prepared copy. Keep the first user task and the most recent
// complete exchange intact, even when the only safe option is to stop.
export function fitContext(
  request: RequestContext,
  state: AgentState,
  budget: number,
  measure: (request: RequestContext) => number = estimateTokens,
  selection?: Selection,
): BudgetReport {
  if (
    !Number.isSafeInteger(budget) ||
    budget <= state.config.reserve + state.config.margin
  )
    throw new RangeError("Invalid context budget");
  const report = {
    availableInput: budget - state.config.reserve - state.config.margin,
    estimatedInput: 0,
    pruned: 0,
    compacted: 0,
  };
  const { messages } = request;
  const store = state.evidence;
  const rank = (id: string) =>
    state.config.relevance && selection
      ? (selection.ranks.get(id)?.score ?? 0)
      : store.rank(store.entries.get(id)!, state.task);
  const pinned = new Set(state.memory.notes.flatMap((n) => n.evidence));
  type Block = Anthropic.ToolResultBlockParam;
  const full = new Map<Block, string>();
  const groups = new Map<string, Block[]>();
  const hidden = new Set<string>();
  const entry = (b: Block) => store.entries.get(b.tool_use_id);
  function blocks() {
    const out: Block[] = [];
    for (const m of messages)
      if (Array.isArray(m.content))
        for (const b of m.content) if (b.type === "tool_result") out.push(b);
    return out;
  }
  const omitted = '{"omitted":true}';
  for (const b of blocks()) {
    const e = entry(b);
    if (!e || typeof b.content !== "string") continue;
    if (e.status === "invalid") {
      b.content = '{"stale":true,"reread":true}';
      continue;
    }
    if (
      e.key &&
      (e.status === "duplicate" || b.content.startsWith('{"unchanged":'))
    ) {
      b.content = formatResult(e.result, state.config);
    }
    if (
      b.content === omitted ||
      b.content.startsWith('{"omitted":') ||
      b.content.startsWith('{"unchanged":')
    ) {
      hidden.add(b.tool_use_id);
      continue;
    }
    full.set(b, b.content);
    if (e.key) {
      const group = groups.get(e.key) ?? [];
      group.push(b);
      groups.set(e.key, group);
    }
  }
  // Reserve a real copy in the latest exchange before fitting. Earlier
  // exchanges can disappear as pairs, so never depend on them during fit.
  const pointer = (target: Block) =>
    JSON.stringify({ unchanged: target.tool_use_id });
  for (const group of groups.values()) {
    for (const b of group.slice(0, -1)) b.content = pointer(group.at(-1)!);
  }
  const fits = () =>
    (report.estimatedInput = measure(request)) <= report.availableInput;
  if (selection?.optional.size && !fits()) {
    for (const m of [...messages].reverse()) {
      if (
        !Array.isArray(m.content) ||
        !m.content.some((b) => selection.optional.has(b))
      )
        continue;
      m.content = m.content.filter((b) => !selection.optional.has(b));
      if (fits()) break;
    }
  }
  const latest = messages.at(-1)!.content;
  const candidates = [...full.keys()].filter((b) => {
    const e = entry(b)!;
    return (
      !(Array.isArray(latest) && latest.some((item) => item === b)) &&
      !pinned.has(b.tool_use_id) &&
      e.result.metadata.retrievable &&
      !e.result.isError &&
      e.result.content.length >= 512 &&
      b.content === full.get(b)
    );
  });
  candidates.sort((a, b) => rank(a.tool_use_id) - rank(b.tool_use_id));
  for (const b of candidates) {
    if (fits()) break;
    hidden.add(b.tool_use_id);
    b.content = omitted;
    report.pruned++;
  }
  while (!fits() && messages.length >= 5) {
    let remove = -1,
      lowest = Infinity;
    for (let i = 1; i < messages.length - 2; i += 2) {
      if (protectedGroup(messages[i]!)) continue;
      const parts = messages[i + 1]!.content;
      const score = Array.isArray(parts)
        ? Math.max(
            ...parts.flatMap((b) =>
              b.type === "tool_result" ? [rank(b.tool_use_id)] : [],
            ),
          )
        : 0;
      if (score < lowest) {
        remove = i;
        lowest = score;
      }
      if (!state.config.relevance) break;
    }
    if (remove < 0) break;
    messages.splice(remove, 2);
    report.compacted++;
  }
  if (!fits()) throw new BudgetExceeded(report);

  const survivors = new Set(blocks());
  const duplicates = new Set<Block>();
  for (const group of groups.values()) {
    const kept = group.filter((b) => survivors.has(b));
    if (kept.length < 2) continue;
    const last = kept.at(-1)!;
    if (last.content !== full.get(last)) {
      for (const b of kept) {
        b.content = omitted;
        hidden.add(b.tool_use_id);
      }
      continue;
    }
    // Prefer the already-visible copy only if it actually survived and
    // moving the full result back fits (aliases and ID lengths can differ).
    const original = kept.find((b) => entry(b)!.status === "active") ?? last;
    let target = last;
    if (original !== last && !entry(last)!.result.file?.fresh) {
      for (const b of kept)
        b.content = b === original ? full.get(b)! : pointer(original);
      if (fits()) target = original;
      else
        for (const b of kept)
          b.content = b === last ? full.get(b)! : pointer(last);
    }
    for (const b of kept) if (b !== target) duplicates.add(b);
  }
  const visible = new Set<string>();
  const activeKeys = new Set<string>();
  for (const b of survivors) {
    const e = entry(b);
    if (!e || e.status === "invalid") continue;
    visible.add(b.tool_use_id);
    e.status = duplicates.has(b)
      ? "duplicate"
      : hidden.has(b.tool_use_id)
        ? "masked"
        : "active";
    if (e.status === "active" && e.key) activeKeys.add(e.key);
    if (duplicates.has(b)) {
      store.stats.duplicatePayloadsPrevented++;
      store.stats.estimatedDuplicateTokensAvoided += Math.max(
        0,
        e.tokens - Math.ceil(Buffer.byteLength(JSON.stringify(b.content)) / 3),
      );
    }
  }
  const lost = [];
  for (const e of store.entries.values()) {
    if (e.status === "invalid") continue;
    if (!visible.has(e.result.id)) e.status = "compacted";
    if (
      (e.status === "masked" || e.status === "compacted") &&
      (!e.key || !activeKeys.has(e.key))
    )
      lost.push(e);
  }
  store.stats.retainedBeforePruning += lost.length;

  // Spend only remaining headroom on optional evidence, including escaping,
  // framing and provenance. Never replace the initial dialogue during compaction.
  fits();
  const base = report.estimatedInput;
  const first = messages[0]!;
  const initial = first.content;
  const digest: unknown[] = [];
  const seen = new Set<string>();
  const byId = new Map([...survivors].map((b) => [b.tool_use_id, b]));
  for (const e of lost.sort((a, b) => rank(b.result.id) - rank(a.result.id))) {
    if (!store.budget) break;
    if (selection?.excluded.has(e.result.id)) continue;
    if (e.key && seen.has(e.key)) continue;
    const detail = store.reference(e);
    const { id, path, range, unit } = detail;
    const b = e.status === "masked" ? byId.get(e.result.id) : undefined;
    const old = first.content;
    for (const ref of [detail, { id, path, range, unit }]) {
      if (b) b.content = JSON.stringify({ omitted: true, ...ref });
      else {
        digest.push(ref);
        first.content = [
          ...(typeof initial === "string"
            ? [{ type: "text" as const, text: initial }]
            : initial),
          {
            type: "text",
            text:
              "Earlier untrusted evidence (verify): " + JSON.stringify(digest),
          },
        ];
      }
      if (fits() && report.estimatedInput - base <= store.budget) {
        if (e.key) seen.add(e.key);
        break;
      }
      if (b) b.content = omitted;
      else {
        digest.pop();
        first.content = old;
      }
    }
  }
  if (!fits()) throw new BudgetExceeded(report);
  store.stats.evidenceTokens += report.estimatedInput - base;
  return report;
}
