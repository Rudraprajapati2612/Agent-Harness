import { GATEWAY, MODEL, requestOutput } from "../ContextManager/config";
import type { AgentState } from "./state";

export function capabilities(provider: string, model: string) {
  const verified = provider === GATEWAY && model === MODEL;
  return {
    disableThinking: verified,
    cacheSlots: verified ? 4 : 0,
    countTokens: verified,
  };
}

export function rates() {
  const values = process.env.ORBIT_USD_PER_MTOK?.split(",").map(Number);
  return values?.length === 4 &&
    values.every((x) => Number.isFinite(x) && x >= 0)
    ? values
    : undefined;
}
export function cost(
  input: number,
  output: number,
  read: number,
  write: number,
) {
  const prices = rates();
  if (prices)
    return (
      [input, output, read, write].reduce((n, t, i) => n + t * prices[i]!, 0) /
      1e6
    );
}
export function allocation(s: AgentState, input: number, limit: number) {
  const c = s.config;
  const cap = requestOutput(c, input, limit);
  const complex =
    s.task.length > 300 ||
    /\b(inspect|debug|audit|implement|investigate|compare|explain|review|write|detailed)\b/i.test(
      s.task,
    );
  const finishing = s.phase === "continuation" || s.phase === "synthesis";
  const concise =
    /\b(one (?:word|line|sentence)|briefly|short answer|yes or no)\b/i.test(
      s.task,
    );
  const desired =
    finishing || s.previousOutput >= cap * 0.9
      ? cap
      : concise
        ? Math.max(2048, s.previousOutput * 2)
        : complex || s.executions.length >= 4
          ? cap
          : Math.max(4096, s.previousOutput * 2);
  let remaining =
    c.sessionTokens -
    s.priorTokens -
    s.tokens.totalInput -
    s.tokens.output -
    input;
  const p = rates();
  if (c.sessionUSD !== undefined) {
    if (!p) return 0;
    const funds =
      (c.sessionUSD - s.spent) * 1e6 - input * Math.max(p[0]!, p[2]!, p[3]!);
    if (funds < 0) return 0;
    if (p[1]) remaining = Math.min(remaining, Math.floor(funds / p[1]));
  }
  return Math.min(cap, desired, remaining);
}

export function decide(signals: {
  final: boolean;
  missing: boolean;
  complete: boolean;
  repeated: number;
  stalled: number;
  covered: boolean;
  pressure: boolean;
  gaps: number;
  failed: boolean;
}) {
  const x = signals;
  if (x.final) return "turn limit";
  if (x.failed || x.missing) return;
  if (x.complete) return "objectives satisfied";
  if (x.gaps >= 2) return;
  if (x.repeated >= 2) return "repeated reads";
  if (x.covered && (x.pressure || x.stalled >= 2 || !x.gaps))
    return x.pressure
      ? "budget pressure"
      : x.stalled >= 2
        ? "stalled investigation"
        : "source coverage";
}

export function resumeState(s: AgentState, visible: string) {
  const progress = s.memory.progress.snapshot(s.evidence);
  const last = visible.split("\n").at(-1) ?? "";
  return JSON.stringify({
    completed: progress.items
      .filter((i) => !i.stale && i.status === "completed")
      .map((i) => i.id),
    outstanding: progress.items
      .filter((i) => i.stale || ["pending", "blocker"].includes(i.status))
      .map((i) => i.id),
    headings: visible.match(/^#{1,6} .{1,100}/gm)?.slice(-12),
    openFence: (visible.match(/^\s*(?:```|~~~)/gm)?.length ?? 0) % 2 === 1,
    table: last.includes("|"),
    list: /^\s*(?:[-*]|\d+\.) /.test(last),
  });
}

// For test comparisons a truncated first page is not a test inventory.
// Track contiguous ranges per version, never combine different files.
export function testCoverage(task: string, results: AgentState["executions"]) {
  if (
    !/\btests?\b/i.test(task) ||
    !/\b(compare|coverage|tested|existing|audit)\b/i.test(task)
  )
    return true;
  const pages = new Map<
    string,
    Array<{ start: number; end: number; total: number }>
  >();
  for (const r of results) {
    const f = r.file,
      l = r.metadata.lines;
    if (
      !f ||
      !l ||
      r.isError ||
      !/(?:^|[./_-])(?:tests?|specs?|__tests__)(?:[./_-]|$)/i.test(f.path)
    )
      continue;
    const key = JSON.stringify([f.path, f.version]);
    const group = pages.get(key) ?? [];
    group.push(l);
    pages.set(key, group);
  }
  return (
    pages.size > 0 &&
    [...pages.values()].every((group) => {
      let end = 0;
      for (const l of group.sort((a, b) => a.start - b.start)) {
        if (l.start > end + 1) return false;
        end = Math.max(end, l.end);
      }
      return end > 0 && end === group[0]!.total;
    })
  );
}
