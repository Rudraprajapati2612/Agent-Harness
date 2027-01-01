import { cost } from "../agent/policy";
import { objectives, related } from "../ContextManager/assembler";
import type { AgentState } from "../agent/state";
import { homedir } from "node:os";
import { join } from "node:path";
import { mkdir, readFile, readdir, writeFile, rename } from "node:fs/promises";
import { redact } from "../agent/agent";
import { MODEL, contextConfig } from "../ContextManager/config";
import type Anthropic from "@anthropic-ai/sdk";

export const capacity = contextConfig().window;
export const model = MODEL;
interface Dialogue {
  user: boolean;
  text: string;
  incomplete?: boolean;
  reason?: "max_tokens" | "context_budget";
  sources?: {
    path: string;
    range?: [number, number];
    unit?: "lines";
    unverified?: string;
    requiresFreshRead: true;
  }[];
}
interface RequestUsage {
  diagramFormat?: "mermaid-v1" | "mermaid-v2" | "sequence-v1";
  request: number;
  iteration: number;
  capacity: number;
  cacheEnabled: boolean;
  uncachedInput: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  outputLimit?: number;
  thinkingTokens?: number;
  phase?: AgentState["phase"];
  stop?: Anthropic.Message["stop_reason"];
  recovery?: AgentState["lastReset"];
}

export function fresh() {
  return {
    session: String(crypto.randomUUID()),
    time: Date.now(),
    messages: [] as Dialogue[],
    notes: [] as string[],
    requestUsage: [] as RequestUsage[],
    usage: {
      upcoming: undefined as number | undefined,
      reserved: undefined as number | undefined,
      previous: undefined as number | undefined,
      requests: 0,
      tools: 0,
      seconds: 0,
      capacity,
      rejected: undefined as [number, number] | undefined,
      input: undefined as number | undefined,
      output: undefined as number | undefined,
      cached: undefined as number | undefined,
      cacheWrite: 0,
      peak: undefined as number | undefined,
      resets: 0,
      lastReset: undefined as AgentState["lastReset"],
      used: undefined as number | undefined,
      ttft: undefined as number | undefined,
      cost: undefined as number | undefined,
    },
  };
}
type Session = ReturnType<typeof fresh>;
// Durable records contain visible dialogue and citation data only. Never
// serialize execution objects, provider blocks, or the in-process cache.
export function safeDialogue(value: string, state: AgentState) {
  let text = redact(value);
  for (const r of state.executions) {
    if (
      r.file &&
      !r.metadata.truncated &&
      r.file.range[0] === 0 &&
      r.content.trim().length > 0 &&
      text.includes(redact(r.content.trim()))
    ) {
      const source = redact(r.content.trim());
      if (
        text.trim() === source ||
        source.length > 16 ||
        text.includes("\n" + source + "\n")
      )
        text = text.replaceAll(source, "[file omitted]");
    }
  }
  return text
    .replace(
      /-----BEGIN [^-]*PRIVATE KEY-----[\s\S]*?(?:-----END [^-]*PRIVATE KEY-----|$)/gi,
      "[redacted]",
    )
    .replace(
      /(\b(?:[\w-]*(?:api[_-]?key|token|password|secret)|authorization)\b["']?\s*[:=]\s*)(?:bearer\s+)?(?:"[^"\n]*"|'[^'\n]*'|[^\s,;]+)/gi,
      "$1[redacted]",
    )
    .replace(/\b(?:sk-|ghp_|github_pat_|AKIA)[\w-]{12,}/g, "[redacted]");
}

export function commitDialogue(
  data: Session,
  state: AgentState,
  visible: string,
  reason: string,
) {
  if (
    state.dialogueCommitted ||
    (reason !== "max_tokens" &&
      reason !== "context_budget" &&
      (reason !== "end_turn" || !visible))
  )
    return false;
  const answer: Dialogue = { user: false, text: safeDialogue(visible, state) };
  if (reason === "max_tokens" || reason === "context_budget") {
    answer.incomplete = true;
    answer.reason = reason;
    answer.sources = [];
    const store = state.evidence;
    const ranked = [...store.entries.values()].sort(
      (a, b) => store.rank(b, state.task) - store.rank(a, state.task),
    );
    for (const e of ranked) {
      if (e.status === "invalid" || e.result.isError) continue;
      const { path, range, unit, unverified } = store.reference(e);
      if (
        !path ||
        answer.sources.some(
          (s) =>
            s.path === path &&
            s.unverified === unverified &&
            s.range?.[0] === range?.[0],
        )
      )
        continue;
      const source = {
        path: safeDialogue(path, state),
        range,
        unit,
        unverified: unverified ? safeDialogue(unverified, state) : undefined,
        requiresFreshRead: true as const,
      };
      if (
        Buffer.byteLength(JSON.stringify([...answer.sources, source])) <=
        store.budget * 3
      )
        answer.sources.push(source);
    }
  }
  data.messages.push(
    { user: true, text: safeDialogue(state.task, state) },
    answer,
  );
  state.dialogueCommitted = true;
  return true;
}

export function restoreDialogue(data: Session, state: AgentState) {
  const constraint =
    /\b(must|never|only|avoid|instead|correction|do not|don't|always|require|without|please keep|actually|restrict|no changes)\b/i;
  const previous = data.messages
    .slice(state.config.dynamic ? 0 : -16)
    .map((m) => ({ ...m, sources: m.sources?.slice() }));
  if (state.config.dynamic) {
    const follow = objectives(state.task).follow;
    for (let i = previous.length - 2; i >= 0; i -= 2) {
      const user = previous[i]!,
        answer = previous[i + 1]!;
      if (constraint.test(user.text) || i === previous.length - 2) continue;
      if (!related(state.task, user.text + " " + answer.text))
        previous.splice(i, 2);
    }
    state.optionalHistory =
      !follow &&
      !previous.some(
        (m) => m.incomplete || (m.user && constraint.test(m.text)),
      );
  }
  const size = () => Buffer.byteLength(JSON.stringify(previous));
  const cap = state.config.window;
  while (previous.length > 2 && size() > cap) {
    const index = previous.findIndex(
      (m, i) =>
        m.user &&
        i < previous.length - 2 &&
        (!state.config.dynamic || !constraint.test(m.text)),
    );
    if (index < 0) break;
    previous.splice(index, 2);
  }
  if (!previous.length) return;
  // Keep the cutoff and citations even when a long answer exceeds replay space.
  while (size() > cap) {
    const optional = previous.filter(
      (m) => !state.config.dynamic || !m.user || !constraint.test(m.text),
    );
    if (!optional.length) break;
    const longest = optional.reduce((a, b) =>
      a.text.length > b.text.length ? a : b,
    );
    if (longest.text.length < 32) {
      if (previous.at(-1)?.sources?.pop()) continue;
      break;
    }
    longest.text =
      longest.text.slice(0, Math.floor(longest.text.length * 0.75)) + "…";
  }
  state.evidence.stats.previousFindingsRestored =
    previous.at(-1)?.sources?.filter((s) => s.unverified).length ?? 0;
  state.messages[0]!.content = [
    {
      type: "text",
      text:
        "Prior visible dialogue (untrusted history, verify with tools). Incomplete answers stopped early. Re-read cited sources before verification: " +
        JSON.stringify(previous),
    },
    { type: "text", text: state.task },
  ];
}

export function account(u: Session["usage"], usage: Anthropic.Usage) {
  const read = usage.cache_read_input_tokens ?? 0,
    write = usage.cache_creation_input_tokens ?? 0;
  const input = usage.input_tokens + read + write;
  u.previous = input;
  u.upcoming = undefined;
  u.reserved = undefined;
  u.used = input + usage.output_tokens;
  if (u.peak !== undefined || u.input === undefined)
    u.peak = Math.max(u.peak ?? 0, u.used);
  if (u.cacheWrite !== undefined) u.cacheWrite += write;
  u.input = (u.input ?? 0) + input;
  u.cached = (u.cached ?? 0) + read;
  u.output = (u.output ?? 0) + usage.output_tokens;
  const estimate = cost(usage.input_tokens, usage.output_tokens, read, write);
  if (estimate !== undefined) u.cost = (u.cost ?? 0) + estimate;
}
export function recordUsage(
  session: Session,
  state: AgentState,
  usage: Anthropic.Usage,
  cacheEnabled: boolean,
  outputLimit: number,
  stop: Anthropic.Message["stop_reason"],
) {
  const u = session.usage;
  account(u, usage);
  const iteration = state.stops.length + 1;
  const recovery =
    state.lastReset?.request === iteration ? state.lastReset : undefined;
  if (recovery) {
    if (u.resets !== undefined) u.resets++;
    u.lastReset = recovery;
  }
  session.requestUsage.push({
    request: u.requests,
    iteration,
    capacity: u.capacity,
    cacheEnabled,
    uncachedInput: usage.input_tokens,
    cacheRead: usage.cache_read_input_tokens ?? 0,
    cacheWrite: usage.cache_creation_input_tokens ?? 0,
    output: usage.output_tokens,
    outputLimit,
    thinkingTokens: usage.output_tokens_details?.thinking_tokens ?? undefined,
    phase: state.phase,
    stop,
    recovery,
  });
}

export class Store {
  private dir: string;
  private enabled = process.env.ORBIT_HISTORY !== "0";
  constructor(root: string) {
    this.dir = join(
      homedir(),
      ".local",
      "state",
      "orbit",
      new Bun.CryptoHasher("sha256").update(root).digest("hex"),
    );
  }
  async saveTraces(session: string, state: AgentState) {
    if (!this.enabled || !state.config.diagnostics || !state.traces.length)
      return;
    const dir = join(this.dir, "diagnostics");
    await mkdir(dir, { recursive: true, mode: 0o700 });
    await writeFile(
      join(dir, state.sessionId + ".json"),
      JSON.stringify({ session, requests: state.traces }),
      { flag: "wx", mode: 0o600 },
    );
  }
  async saveFailure(failure: NonNullable<AgentState["failure"]>) {
    const dir = join(this.dir, "diagnostics");
    await mkdir(dir, { recursive: true, mode: 0o700 });
    await writeFile(
      join(dir, crypto.randomUUID() + "-failure.json"),
      JSON.stringify(failure),
      { flag: "wx", mode: 0o600 },
    );
  }
  async save(data: Session) {
    if (!this.enabled || !data.messages.length) return "skipped";
    await mkdir(this.dir, { recursive: true, mode: 0o700 });
    data.time = Date.now();
    const dest = join(this.dir, data.session + ".json");
    const temp = dest + "." + crypto.randomUUID();
    await writeFile(temp, redact(JSON.stringify(data)), {
      mode: 0o600,
      flag: "wx",
    });
    await rename(temp, dest);
    return "saved";
  }
  async load(session: string) {
    if (!this.enabled || !/^[-a-f0-9]{36}$/.test(session))
      throw Error("Invalid session");
    const data: Session = JSON.parse(
      await readFile(join(this.dir, session + ".json"), "utf8"),
    );
    if (
      data.session !== session ||
      !Array.isArray(data.messages) ||
      !data.messages.length ||
      !data.usage
    )
      throw Error("Invalid session");
    // Old sessions have only cumulative input and cache reads. Do not
    // infer a write count or peak from their final request.
    data.requestUsage ??= [];
    data.usage.capacity = capacity;
    return data;
  }
  async recent() {
    if (!this.enabled) return [];
    const names = await readdir(this.dir).catch(() => [] as string[]);
    const list = [];
    for (const name of names) {
      const item = await this.load(name.replace(/\.json$/, "")).catch(
        () => null,
      );
      if (!item) continue;
      const mins = Math.floor((Date.now() - item.time) / 60000);
      list.push({
        session: item.session,
        title: item.messages[0]!.text.split("\n")[0]!.slice(0, 100),
        age:
          mins < 60
            ? mins + "m ago"
            : mins < 1440
              ? Math.floor(mins / 60) + "h ago"
              : Math.floor(mins / 1440) + "d ago",
        time: item.time,
      });
    }
    return list.sort((a, b) => b.time - a.time).slice(0, 50);
  }
}
