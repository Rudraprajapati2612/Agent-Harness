import { GATEWAY, MODEL } from "./config";
import { rates, cost } from "../agent/policy";
import type { AgentState, ResponseRecord } from "../agent/state";
import { protectedGroup, type Selection } from "./assembler";
import type { BudgetReport, RequestContext } from "./budget";
import { standardResult } from "../tools/core/format";

const tokens = (v: unknown) =>
  v === undefined ? 0 : Math.ceil(Buffer.byteLength(JSON.stringify(v)) / 3);
type ContextType =
  | "system"
  | "tools"
  | "task"
  | "dialogue"
  | "assistant"
  | "result"
  | "hints"
  | "checkpoint"
  | "digest"
  | "envelope";
interface Item {
  id: string;
  type: ContextType;
  estimatedTokens: number;
  selectedTokens: number;
  score: number;
  mandatory: boolean;
  reason: string;
  compressed: boolean;
  replayed: boolean;
  tool?: {
    operation: string;
    failed: boolean;
    raw: number;
    filtered: number;
    removed: number;
    requested?: number[];
    returned?: number[];
    unit?: string;
    duplicate: boolean;
    restored: boolean;
    repeatedPage: boolean;
    rereadAfterPruning: boolean;
  };
}
export interface Trace {
  providerCount?: number;
  resetCount?: number;
  compacted?: number;
  pruned?: number;
  reuse?: AgentState["evidence"]["stats"];
  raw?: number;
  calibration?: ReturnType<import("./estimator").Estimator["snapshot"]>;
  config?: AgentState["config"];
  model: string;
  provider: string;
  session: string;
  stage?: string;
  reason?: string;
  policy?: string;
  continuations?: number;
  assemblyMs?: number;
  providerMs?: number;
  toolMs?: number;
  taskMs?: number;
  ttftMs?: number;
  error?: string;
  uncached?: number;
  hitRatio?: number;
  estimatedUSD?: number;
  cacheReadUSD?: number;
  cacheWriteUSD?: number;
  savingsUSD?: number;
  breakpoints?: string[];
  cacheEvent?: string;
  phase: AgentState["phase"];
  outputLimit?: number;
  thinkingTokens?: number;
  visibleChars?: number;
  toolCalls?: number;
  requestId: string;
  providerRequestId?: string;
  iteration: number;
  userTurn: number;
  window: number;
  available: number;
  candidate: number;
  mandatory: number;
  optional: number;
  selected: number;
  excluded: number;
  utilization: number;
  components: Item[];
  recovery?: AgentState["lastReset"];
  actualInput?: number;
  cacheRead?: number;
  cacheWrite?: number;
  actualOutput?: number;
  estimationError?: number;
  stop?: string | null;
  termination?: string;
}

// Only numeric counts, local ordinal IDs and fixed labels cross into logs.
export function traceRequest(
  state: AgentState,
  request: RequestContext,
  selection: Selection,
  report: BudgetReport,
) {
  if (!state.config.diagnostics) return;
  const iteration = state.stops.length + 1;
  const prior = state.traces[iteration - 2];
  const fingerprints = new Map<string, bigint>();
  function replay(item: Item, text: string) {
    const key = Bun.hash.xxHash64(text);
    item.replayed = state.previousPayload.get(item.id) === key;
    fingerprints.set(item.id, key);
  }
  const items: Item[] = [];
  function add(
    type: ContextType,
    id: string,
    cost: number,
    selected: number,
    mandatory: boolean,
    reason: string,
    score = 0,
    compressed = false,
  ): Item {
    const item = {
      id,
      type,
      estimatedTokens: cost,
      selectedTokens: selected,
      mandatory,
      reason,
      score,
      compressed,
      replayed:
        !!selected &&
        !!prior?.components.some(
          (c) =>
            c.id === id &&
            c.selectedTokens === selected &&
            c.compressed === compressed,
        ),
    };
    items.push(item);
    return item;
  }
  for (const type of ["system", "tools"] as const) {
    const cost = tokens(request[type]);
    add(type, type, cost, cost, true, "required");
  }
  const user = tokens(state.task);
  add("task", "task", user, user, true, "current request");
  const first = request.messages[0]!.content;
  const original = state.messages[0]!.content;
  if (Array.isArray(original) && original.length > 1) {
    const cost = tokens(original[0]);
    const kept =
      Array.isArray(first) &&
      first.some(
        (b) => b.type === "text" && b.text.startsWith("Prior visible dialogue"),
      );
    add(
      "dialogue",
      "history",
      cost,
      kept ? cost : 0,
      !state.optionalHistory,
      kept ? "prior context" : "pressure",
    );
  }
  if (state.resets && Array.isArray(first)) {
    const checkpoint = first.find(
      (b) => b.type === "text" && b.text.startsWith("Checkpoint."),
    );
    if (checkpoint)
      add(
        "checkpoint",
        "reset" + state.resets,
        tokens(checkpoint),
        tokens(checkpoint),
        true,
        "current checkpoint",
      );
  }
  const results = new Map<string, string>();
  const exchanges = new Map<string, number>();
  let hints = 0;
  for (const m of request.messages)
    if (Array.isArray(m.content))
      for (const b of m.content) {
        if (b.type === "tool_use") exchanges.set(b.id, tokens(m));
        if (b.type === "tool_result" && typeof b.content === "string")
          results.set(b.tool_use_id, b.content);
        if (
          m.role === "user" &&
          b.type === "text" &&
          b.text.startsWith("Repository navigation hints")
        )
          hints += tokens(b);
        if (
          m === request.messages[0] &&
          b.type === "text" &&
          b.text.startsWith("Earlier untrusted evidence")
        )
          replay(
            add(
              "digest",
              "digest",
              0,
              tokens(b),
              false,
              "compacted evidence",
              0,
              true,
            ),
            b.text,
          );
      }
  const navigation = add(
    "hints",
    "navigation",
    hints || (selection.hint ? tokens(selection.hint) : 0),
    hints,
    false,
    hints ? "navigation" : selection.hint ? "pressure" : "no navigation needed",
  );
  if (hints && selection.hint) replay(navigation, selection.hint.text);
  for (let i = state.historyStart ?? 1; i + 1 < state.messages.length; i += 2) {
    const a = state.messages[i]!,
      u = state.messages[i + 1]!,
      latest = i === state.messages.length - 2;
    if (!Array.isArray(u.content)) continue;
    const kept = u.content.some(
      (b) => b.type === "tool_result" && results.has(b.tool_use_id),
    );
    const size = tokens(a),
      required =
        state.historyStart !== undefined || protectedGroup(a) || latest;
    const call = u.content.find((b) => b.type === "tool_result");
    const finalSize =
      call?.type === "tool_result" ? (exchanges.get(call.tool_use_id) ?? 0) : 0;
    add(
      "assistant",
      "exchange" + i,
      size,
      finalSize,
      required,
      required
        ? "protocol"
        : kept
          ? size === finalSize
            ? "paired calls"
            : "duplicate commentary removed"
          : "excluded pair",
      0,
      kept && size !== finalSize,
    );
    for (const b of u.content) {
      if (b.type !== "tool_result") continue;
      const e = state.evidence.entries.get(b.tool_use_id)!;
      const r = e.result,
        rank = selection.ranks.get(r.id)!;
      const out = results.get(r.id);
      const filtered = tokens(b.content),
        raw = tokens(standardResult(r));
      const item = add(
        "result",
        e.id,
        filtered,
        tokens(out),
        state.historyStart !== undefined || latest,
        [
          selection.excluded.has(r.id) ? "low relevance" : e.status,
          ...rank.signals,
        ].join(", "),
        rank.score,
        !!out && (out !== b.content || filtered < raw),
      );
      if (out !== undefined) replay(item, out);
      const l = r.metadata.lines;
      item.tool = {
        operation: [
          "read_file",
          "search_files",
          "list_files",
          "search_content",
          "read_notes",
          "update_notes",
          "read_pending_work",
          "read_evidence",
          "read_tool_output",
          "update_progress",
          "web_fetch",
          "web_search",
          "write_file",
          "run_command",
        ].includes(r.name)
          ? r.name
          : "other",
        failed: r.isError,
        raw,
        filtered,
        removed: Math.max(0, raw - filtered),
        unit: l ? "lines" : r.file ? "utf16" : undefined,
        requested: l
          ? [
              l.start,
              ...(l.requestedLimit ? [l.start + l.requestedLimit - 1] : []),
            ]
          : r.file?.requested,
        returned: l ? [l.start, l.end] : r.file?.range,
        duplicate: e.duplicate,
        restored: e.restored,
        repeatedPage: e.duplicate && !!r.file?.range[0],
        rereadAfterPruning: e.afterPruning,
      };
    }
  }
  const envelope = Math.max(
    0,
    report.estimatedInput - items.reduce((sum, i) => sum + i.selectedTokens, 0),
  );
  add(
    "envelope",
    "framing",
    envelope,
    envelope,
    true,
    "wire and message overhead",
  );
  const candidate = items.reduce((sum, i) => sum + i.estimatedTokens, 0);
  const mandatory = items.reduce(
    (sum, i) => sum + (i.mandatory ? i.estimatedTokens : 0),
    0,
  );
  state.previousPayload = fingerprints;
  state.traces[iteration - 1] = {
    resetCount: state.resets,
    compacted: report.compacted,
    pruned: report.pruned,
    reuse: { ...state.evidence.stats },
    config: iteration === 1 ? state.config : undefined,
    session: state.sessionId,
    provider: GATEWAY,
    model: MODEL,
    requestId: crypto.randomUUID(),
    breakpoints: request.messages
      .flatMap((m, i) =>
        Array.isArray(m.content)
          ? m.content.flatMap((b, j) =>
              "cache_control" in b && b.cache_control ? [i + "." + j] : [],
            )
          : [],
      )
      .concat(Array.isArray(request.system) ? ["system"] : []),
    cacheEvent: !Array.isArray(request.system)
      ? "off"
      : state.lastReset?.request === iteration
        ? "checkpoint"
        : iteration === 1
          ? "new prefix"
          : state.phase === "continuation"
            ? "resume"
            : "rolling",
    phase: state.phase,
    iteration,
    recovery:
      state.lastReset?.request === iteration ? state.lastReset : undefined,
    userTurn: state.userTurn,
    window: report.availableInput + state.config.reserve + state.config.margin,
    available: report.availableInput,
    candidate,
    mandatory,
    optional: candidate - mandatory,
    selected: report.estimatedInput,
    excluded: Math.max(0, candidate - report.estimatedInput),
    utilization: report.estimatedInput / report.availableInput,
    components: items,
  };
}
export function completeTrace(state: AgentState, response: ResponseRecord) {
  const trace = state.traces.at(-1);
  if (!trace) return;
  trace.stop = response.stop_reason;
  const u = response.usage;
  trace.selected = state.budgets.at(-1)?.estimatedInput ?? trace.selected;
  trace.utilization = trace.selected / trace.available;
  if (u?.input_tokens !== undefined) {
    trace.cacheRead = u.cache_read_input_tokens ?? undefined;
    trace.cacheWrite = u.cache_creation_input_tokens ?? undefined;
    trace.actualInput =
      u.input_tokens + (trace.cacheWrite ?? 0) + (trace.cacheRead ?? 0);
    if (trace.cacheEvent === "rolling" && trace.cacheRead === 0)
      trace.cacheEvent = "rolling miss (cause unknown)";
    trace.uncached = u.input_tokens;
    trace.hitRatio = trace.actualInput
      ? (trace.cacheRead ?? 0) / trace.actualInput
      : undefined;
    const p = rates();
    if (p && u.output_tokens !== undefined) {
      trace.estimatedUSD = cost(
        u.input_tokens,
        u.output_tokens,
        trace.cacheRead ?? 0,
        trace.cacheWrite ?? 0,
      );
      trace.cacheReadUSD = ((trace.cacheRead ?? 0) * p[2]!) / 1e6;
      trace.cacheWriteUSD = ((trace.cacheWrite ?? 0) * p[3]!) / 1e6;
      trace.savingsUSD =
        (((trace.cacheRead ?? 0) + (trace.cacheWrite ?? 0)) * p[0]!) / 1e6 -
        trace.cacheReadUSD -
        trace.cacheWriteUSD;
    }
    trace.estimationError = trace.selected - trace.actualInput;
  }
  trace.actualOutput = u?.output_tokens;
  trace.thinkingTokens = u?.output_tokens_details?.thinking_tokens ?? undefined;
  trace.visibleChars = response.content.reduce(
    (total, b) => total + (b.type === "text" ? b.text.length : 0),
    0,
  );
  trace.toolCalls = response.content.filter(
    (b) => b.type === "tool_use",
  ).length;
}

// Always available on rejection, even if tracing was off. No paths, IDs,
// block content, model text, environment strings or tool arguments are logged.
export function budgetFailure(
  state: AgentState,
  error: import("./budget").BudgetExceeded,
) {
  const req = error.request;
  const components = {
    system: tokens(req?.system),
    tools: tokens(req?.tools),
    task: 0,
    assistant: 0,
    opaque: 0,
    results: 0,
    hints: 0,
    checkpoint: 0,
    envelope: 0,
  };
  const resultSizes: number[] = [];
  let protectedPairs = 0;
  for (const m of req?.messages ?? []) {
    if (m.role === "assistant" && protectedGroup(m)) protectedPairs++;
    if (typeof m.content === "string") {
      components.task += tokens(m.content);
      continue;
    }
    for (const b of m.content) {
      if (b.type === "tool_result") {
        const size = tokens(b);
        components.results += size;
        resultSizes.push(size);
      } else if (m.role === "assistant") {
        if (b.type === "text" || b.type === "tool_use")
          components.assistant += tokens(b);
        else components.opaque += tokens(b);
      } else if (
        b.type === "text" &&
        b.text.startsWith("Repository navigation")
      )
        components.hints += tokens(b);
      else if (b.type === "text" && b.text.startsWith("Checkpoint."))
        components.checkpoint += tokens(b);
      else components.task += tokens(b);
    }
  }
  components.envelope = Math.max(
    0,
    error.report.estimatedInput -
      Object.values(components).reduce((a, b) => a + b, 0),
  );
  return {
    reason: "context_budget",
    guard: error.guard,
    ...error.report,
    components,
    resultSizes,
    protectedPairs,
    iteration: state.stops.length + 1,
    config: {
      ...state.config,
      window:
        error.report.availableInput +
        state.config.reserve +
        state.config.margin,
      input: error.report.availableInput,
    },
    resets: state.resets,
    rereadLoops: state.rereadLoops,
    retention:
      error.guard === "checkpoint"
        ? "required task, dialogue, schemas and minimum checkpoint"
        : error.guard === "redacted"
          ? "final redacted envelope exceeded allowance"
          : error.guard === "initial"
            ? "mandatory system, schemas, task and required dialogue"
            : state.resets >= state.config.maxResets
              ? "reset cap reached, immutable prefix and required result cursors"
              : "mandatory content or final serialized envelope",
  };
}
export type BudgetFailure = ReturnType<typeof budgetFailure>;
