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
export function estimateTokens(
  request: RequestContext | Anthropic.MessageCreateParamsStreaming,
) {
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
  measure: (request: RequestContext) => number = estimateTokens,
): BudgetReport {
  if (!Number.isSafeInteger(budget) || budget <= OUTPUT_TOKENS + SAFETY_MARGIN)
    throw new RangeError("Invalid context budget");
  const report = {
    availableInput: budget - OUTPUT_TOKENS - SAFETY_MARGIN,
    estimatedInput: 0,
    pruned: 0,
    compacted: 0,
  };
  const { messages } = request;
  const store = state.evidence;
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
    if (e.key && b.content.startsWith('{"unchanged":')) {
      const { content, metadata } = e.result;
      b.content = JSON.stringify({ content, metadata });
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
  candidates.sort(
    (a, b) =>
      store.rank(entry(a)!, state.task) - store.rank(entry(b)!, state.task),
  );
  for (const b of candidates) {
    if (fits()) break;
    hidden.add(b.tool_use_id);
    b.content = omitted;
    report.pruned++;
  }
  while (!fits() && messages.length >= 5) {
    messages.splice(1, 2);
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
  for (const e of lost.sort(
    (a, b) => store.rank(b, state.task) - store.rank(a, state.task),
  )) {
    if (!store.budget) break;
    if (e.key && seen.has(e.key)) continue;
    const detail = store.reference(e);
    const { id, path, range } = detail;
    const b = e.status === "masked" ? byId.get(e.result.id) : undefined;
    const old = first.content;
    for (const ref of [detail, { id, path, range }]) {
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
