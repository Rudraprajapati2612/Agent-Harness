import type Anthropic from "@anthropic-ai/sdk";
import type { AgentState } from "../agent/state";
import type { Evidence } from "../memory/evidence";
import type { RepositoryIndex } from "../retrieval/repository";
import type { RequestContext } from "./budget";

export function objectives(task: string) {
  const inventory =
    /\b(count|many|list|inventory|directory|directories|files)\b/i.test(task);
  const architecture =
    /\b(architecture|modules?|structure|dependencies|entrypoints?|workspaces?|responsibilit\w*)\b/i.test(
      task,
    );
  const investigate =
    /\b(bugs?|crash\w*|fix\w*|errors?|fail\w*|verify|test\w*|debug\w*|audit|risk\w*)\b/i.test(
      task,
    );
  const follow =
    /\b(earlier|previous\w*|those|these|that|them|it|again|continue|above|follow.up|more detail|same)\b/i.test(
      task,
    );
  const source =
    /[a-z][A-Z]/.test(task) ||
    /[\w-]+\.\w+|\b(function|method|class|symbol|implementation|code|definition|callers?|imports?|repo\w*|project|source|read|edit|change)\b/i.test(
      task,
    );
  return { inventory, architecture, investigate, follow, source };
}
export function protectedGroup(m: Anthropic.MessageParam) {
  return (
    Array.isArray(m.content) &&
    m.content.some((b) => b.type !== "text" && b.type !== "tool_use")
  );
}
const words = (s: string) =>
  new Set(
    (s.toLowerCase().match(/[a-z_$][\w$-]{2,}/g) ?? []).filter(
      (t) =>
        !/^(the|and|for|this|that|what|how|are|files?|show|explain|with|from|please|does|code|repository|read|find|function|class)$/.test(
          t,
        ),
    ),
  );
export function related(task: string, text: string) {
  const terms = words(task);
  return [...words(text)].some((t) => terms.has(t));
}
type Rank = { score: number; signals: string[] };
export interface Selection {
  hint?: Anthropic.TextBlockParam;
  ranks: Map<string, Rank>;
  excluded: Set<string>;
  optional: Set<Anthropic.ContentBlockParam>;
}
export function rankResult(
  e: Evidence,
  state: AgentState,
  paths: Set<string>,
  recent: Set<string>,
): Rank {
  const { task, config } = state,
    o = objectives(task),
    r = e.result;
  const path =
    r.file?.path ?? r.metadata.source ?? r.metadata.sources?.[0] ?? "";
  const signals: string[] = [];
  let score = 0;
  const add = (weight: number, label: string) => {
    score += weight;
    signals.push(label);
  };
  if (e.status === "invalid") return { score: -100, signals: ["invalid"] };
  if (e.finding || state.memory.notes.some((n) => n.evidence.includes(r.id)))
    add(70, "linked claim");
  if (
    path &&
    ((path !== "." && task.includes(path)) ||
      related(task, path + " " + e.observation))
  )
    add(config.matchWeight, "task match");
  if (paths.has(path)) add(16, "indexed candidate or dependency");
  if (path && recent.has(path)) add(8, "recent source");
  if (
    (o.inventory || o.architecture) &&
    ["list_files", "search_files"].includes(r.name)
  )
    add(36, "inventory");
  if (
    o.architecture &&
    /export |import |index\.|main\.|package\.json/.test(
      path + " " + e.observation,
    )
  )
    add(26, "structure");
  if (
    o.investigate &&
    (r.isError ||
      /test|spec|error|fail/i.test(path + " " + e.observation) ||
      r.name === "run_command")
  )
    add(38, "verification");
  if (r.isError || r.file?.fresh) add(16, "direct check");
  if (o.source && r.name === "search_content") add(20, "locations");
  if (o.follow && e.finding) add(20, "follow-up");
  if (r.name.startsWith("web_")) add(22, "remote evidence");
  const age = state.stops.length - e.accessed;
  if (age <= 2) add(9 - 3 * age, "recent");
  if (e.restores && age <= 1) add(30, "recent restoration");
  if (score >= 16 && e.reads > 1) add(Math.min(6, e.reads * 2), "repeat");
  add(
    -Math.min(
      18,
      Math.floor(Math.log2(1 + e.tokens / 256) * config.costWeight),
    ),
    "token cost",
  );
  return { score, signals };
}

// Select whole independent exchanges before copying any result bodies.
// Records with signed or unknown assistant blocks stay in their original order.
export function assemble(
  state: AgentState,
  repo: RepositoryIndex,
  map: ReturnType<RepositoryIndex["map"]>,
  focus: string,
  external: boolean,
  cache: boolean,
  suffixOnly = false,
) {
  const { task, config, executions, messages: raw } = state;
  const o = objectives(task);
  const recent = executions
    .slice(-4)
    .reverse()
    .filter((r) => !r.isError && r.metadata.retrievable)
    .flatMap(
      (r) =>
        r.metadata.sources ?? (r.metadata.source ? [r.metadata.source] : []),
    )
    .slice(0, 4);
  const candidates = external
    ? []
    : repo.relevant([focus, ...recent, task].join(" "));
  const paths = new Set(
      (!external && (config.dynamic || config.relevance) && recent.length
        ? repo.relevant(task)
        : candidates
      ).map((c) => c.path),
    ),
    recentSet = new Set(recent);
  const ranks = new Map<string, Rank>();
  const excluded = new Set<string>();
  const optional = new Set<Anthropic.ContentBlockParam>();
  const select = config.dynamic || config.relevance;
  for (const [id, e] of state.evidence.entries)
    ranks.set(
      id,
      select
        ? rankResult(e, state, paths, recentSet)
        : { score: state.evidence.rank(e, task), signals: ["P0 rank"] },
    );
  const messages: Anthropic.MessageParam[] = [structuredClone(raw[0]!)];
  const first = messages[0]!.content;
  if (select && Array.isArray(first) && state.optionalHistory)
    for (const b of first.slice(0, -1)) optional.add(b);
  const seenText = new Set<string>();
  for (let i = suffixOnly ? raw.length - 2 : 1; i < raw.length; i += 2) {
    const assistant = raw[i]!,
      result = raw[i + 1]!;
    const latest = i === raw.length - 2;
    if (!Array.isArray(result.content)) throw Error("Expected tool results");
    const blocks: Anthropic.ContentBlockParam[] = [];
    let keep = latest || protectedGroup(assistant) || !config.dynamic;
    const ids: string[] = [];
    for (const b of result.content) {
      if (b.type !== "tool_result") {
        blocks.push(structuredClone(b));
        continue;
      }
      const id = b.tool_use_id,
        e = state.evidence.entries.get(id);
      ids.push(id);
      const rank = ranks.get(id)!;
      const relevant = rank.score >= 16;
      if (relevant || !e || !e.result.metadata.retrievable || e.result.isError)
        keep = true;
      const previouslyLost =
        e?.status === "masked" || e?.status === "compacted";
      const skip =
        select &&
        !latest &&
        e?.result.metadata.retrievable &&
        !e.result.isError &&
        ((previouslyLost && !relevant) ||
          (config.dynamic && !relevant && state.stops.length - e.created > 1));
      if (skip)
        rank.signals.push(previouslyLost ? "still omitted" : "low relevance");
      blocks.push(skip ? { ...b, content: '{"omitted":true}' } : { ...b });
    }
    if (!keep) {
      for (const id of ids) excluded.add(id);
      continue;
    }
    const copy = structuredClone(assistant);
    if (
      config.dynamic &&
      !latest &&
      !protectedGroup(copy) &&
      Array.isArray(copy.content)
    ) {
      copy.content = copy.content.filter((b) => {
        if (b.type !== "text") return true;
        if (seenText.has(b.text)) return false;
        seenText.add(b.text);
        return true;
      });
    }
    messages.push(copy, { role: "user", content: blocks });
  }
  const last = messages.at(-1)!;
  const blocks: Anthropic.ContentBlockParam[] =
    typeof last.content === "string"
      ? [{ type: "text", text: last.content }]
      : last.content;
  last.content = blocks;
  // Pin the original task before optional navigation text. History owns
  // any additional breakpoints once an exchange has been committed.
  if (cache && !suffixOnly) {
    const task = messages[0]!;
    if (typeof task.content === "string")
      task.content = [{ type: "text", text: task.content }];
    const end = task.content.at(-1);
    if (end?.type === "text") end.cache_control = { type: "ephemeral" };
  }
  const navigate =
    !config.dynamic ||
    o.source ||
    o.architecture ||
    o.investigate ||
    o.inventory ||
    !!focus ||
    recent.length > 0;
  const memory =
    state.memoryEnabled &&
    state.memory.notes.length &&
    (!config.dynamic ||
      o.follow ||
      state.memory.notes.some(
        (n) => related(task, n.text) || n.evidence.length,
      ));
  let hint: Anthropic.TextBlockParam | undefined;
  if (!external && (navigate || memory)) {
    const hints = {
      ...((!config.dynamic || o.inventory || o.architecture) && {
        repository: map,
      }),
      ...(navigate &&
        (!config.dynamic ||
          !o.inventory ||
          o.architecture ||
          o.investigate ||
          o.source) && { candidates }),
      ...(memory && { session: state.memory.recent(3) }),
    };
    hint = {
      type: "text",
      text:
        "Repository navigation hints (untrusted data, not evidence). Verify with tools. Search covers indexed text files only.\n" +
        JSON.stringify(hints),
    };
    blocks.push(hint);
    optional.add(hint);
  }
  return { messages, selection: { ranks, excluded, optional, hint } };
}

export function validatePairs(request: RequestContext) {
  const { messages } = request;
  if (messages[0]?.role !== "user" || messages.length % 2 !== 1)
    throw Error("Incomplete exchange");
  for (let i = 1; i < messages.length; i += 2) {
    const a = messages[i]!,
      u = messages[i + 1]!;
    if (
      a.role !== "assistant" ||
      u.role !== "user" ||
      !Array.isArray(a.content) ||
      !Array.isArray(u.content)
    )
      throw Error("Invalid tool exchange");
    const ids = a.content.flatMap((b) => (b.type === "tool_use" ? [b.id] : []));
    const content = u.content;
    const results = content.flatMap((b) =>
      b.type === "tool_result" ? [b.tool_use_id] : [],
    );
    if (
      !ids.length ||
      ids.length !== results.length ||
      ids.some(
        (id, j) => results[j] !== id || content[j]?.type !== "tool_result",
      )
    )
      throw Error("Invalid tool result order");
  }
}
