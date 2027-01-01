import type { ToolExecution } from "../tools/core/executor";
import { PageCache, threshold, type ReadRequest } from "./pages";

export type Availability =
  "pending" | "active" | "masked" | "compacted" | "duplicate" | "invalid";
export interface Evidence {
  id: string;
  result: ToolExecution;
  key?: string;
  created: number;
  accessed: number;
  reads: number;
  duplicate: boolean;
  restored: boolean;
  afterPruning: boolean;
  restores: number;
  tokens: number;
  status: Availability;
  observation: string;
  finding?: string;
}

function observation(r: ToolExecution, task: string) {
  if (!r.isError && r.name === "search_content") {
    try {
      return JSON.parse(r.content)
        .slice(0, 2)
        .map(
          (m: { path: string; line: number; excerpt: string }) =>
            m.path + ":" + m.line + " " + m.excerpt.trim(),
        )
        .join(" ")
        .slice(0, 180);
    } catch {
      return "";
    }
  }
  let text = r.content;
  if (r.name === "run_command") {
    try {
      text = JSON.parse(text).output ?? text;
    } catch {}
  }
  const terms = new Set(task.toLowerCase().match(/[a-z_][\w$]{3,}/g));
  const excerpts: { score: number; text: string }[] = [];
  for (const [i, line] of text.split("\n").entries()) {
    const declaration =
      /^\s*(?:export\b|(?:async )?(?:class|function|def|fn|interface)\s)/.test(
        line,
      );
    const failure = /\b(?:fail(?:ed|ure)?|error|exception)\b/i.test(line);
    const matched =
      r.file &&
      line
        .toLowerCase()
        .match(/[a-z_][\w$]{3,}/g)
        ?.some((word) => terms.has(word));
    const score = (matched ? 4 : 0) + (failure ? 2 : 0) + (declaration ? 1 : 0);
    if (score)
      excerpts.push({
        score,
        text: (r.file ? r.file.line + i + ":" : "") + line.trim().slice(0, 90),
      });
  }
  return (
    excerpts
      .sort((a, b) => b.score - a.score)
      .slice(0, 2)
      .map((e) => e.text)
      .join(" ") || text.trim().slice(0, 100)
  );
}

export class EvidenceStore {
  readonly entries = new Map<string, Evidence>();
  private serial = 0;
  private readonly previous = new Map<
    string,
    Pick<Evidence, "reads" | "finding" | "restores"> & { path: string }
  >();
  readonly stats = {
    evidenceCreated: 0,
    retainedBeforePruning: 0,
    evidenceRestored: 0,
    evidenceInvalidated: 0,
    evidenceTokens: 0,
    duplicateReads: 0,
    duplicatePayloadsPrevented: 0,
    filesystemCacheHits: 0,
    repeatedRestores: 0,
    staleCacheInvalidations: 0,
    estimatedDuplicateTokensAvoided: 0,
    overlaps: 0,
    previousFindingsRestored: 0,
  };
  private versions = new Map<string, string>();
  constructor(
    readonly cache?: PageCache,
    readonly budget = threshold("ORBIT_EVIDENCE_TOKENS", 512),
  ) {}
  toJSON() {
    return this.stats;
  }

  // Orbit serializes submissions. Retain bounded provenance for exact
  // revalidated pages, releasing references to the finished task's transcript.
  finishTask() {
    for (const e of this.entries.values()) {
      if (!e.key || !e.result.file || e.status === "invalid") continue;
      this.previous.delete(e.key);
      this.previous.set(e.key, {
        path: e.result.file.path,
        reads: e.reads,
        finding: e.finding,
        restores: e.restores,
      });
      if (this.previous.size > (this.cache?.limit ?? 0))
        this.previous.delete(this.previous.keys().next().value!);
    }
    this.entries.clear();
    this.versions.clear();
    for (const key of Object.keys(this.stats) as (keyof typeof this.stats)[])
      this.stats[key] = 0;
  }

  invalidate(path?: string) {
    if (!path) this.previous.clear();
    else
      for (const [key, item] of this.previous)
        if (item.path === path) this.previous.delete(key);
    this.stats.staleCacheInvalidations += this.cache?.invalidate(path) ?? 0;
    if (path === undefined) this.versions.clear();
    else this.versions.delete(path);
    for (const e of this.entries.values()) {
      if (
        e.status !== "invalid" &&
        e.result.file &&
        (path === undefined || e.result.file.path === path)
      ) {
        e.status = "invalid";
        this.stats.evidenceInvalidated++;
      }
    }
  }

  async read(root: string, input: ReadRequest) {
    if (!this.cache) throw Error("Missing repository");
    const result = await this.cache.read(
      root,
      input,
      (path) => this.invalidate(path),
      this.stats,
    );
    const { path, version } = result.file;
    const previous = this.versions.get(path);
    if (previous && previous !== version) this.invalidate(path);
    this.versions.set(path, version);
    return result;
  }

  invalidFile(result: ToolExecution) {
    const f = result.file;
    return !!(f && this.cache && this.versions.get(f.path) !== f.version);
  }

  register(
    result: ToolExecution,
    turn: number,
    serialized: string,
    task: string,
  ) {
    const f = result.file;
    const key = f && JSON.stringify([f.path, f.version, f.range, f.hash]);
    const prior = key
      ? [...this.entries.values()].filter(
          (e) => e.key === key && e.status !== "invalid",
        )
      : [];
    const last = prior.at(-1) ?? (key ? this.previous.get(key) : undefined);
    let restores = last?.restores ?? 0;
    const afterPruning =
      prior.some((e) => e.status === "masked" || e.status === "compacted") &&
      !prior.some((e) => e.status === "active" || e.status === "pending");
    if (last) {
      this.stats.duplicateReads++;
      for (const e of prior) {
        e.accessed = turn;
        e.reads++;
      }
      if (
        !f?.fresh &&
        !prior.some((e) => e.status === "active" || e.status === "pending")
      ) {
        this.stats.evidenceRestored++;
        if (restores > 0) this.stats.repeatedRestores++;
        restores++;
      }
    }
    const invalid = this.invalidFile(result);
    if (invalid) this.stats.evidenceInvalidated++;
    this.stats.evidenceCreated++;
    this.entries.set(result.id, {
      id: "ev_" + ++this.serial,
      result,
      key,
      created: turn,
      duplicate: !!last,
      afterPruning,
      restored: restores > (last?.restores ?? 0),
      accessed: turn,
      reads: prior[0]?.reads ?? (last?.reads ?? 0) + 1,
      finding: last?.finding,
      restores,
      status: invalid ? "invalid" : "pending",
      tokens: Math.ceil(Buffer.byteLength(JSON.stringify(serialized)) / 3),
      observation: observation(result, task),
    });
  }

  // Only literal citations in visible text or validated note IDs establish a link.
  link(text: string, ids?: string[]) {
    const lines = text.split("\n");
    for (const e of this.entries.values()) {
      const path =
        e.result.file?.path ??
        e.result.metadata.source ??
        (e.result.metadata.sources?.length === 1
          ? e.result.metadata.sources[0]
          : undefined);
      if (!path || e.status === "invalid" || e.result.isError) continue;
      const line = ids
        ? ids.includes(e.result.id)
          ? text
          : undefined
        : lines.find((l) => {
            const index = l.indexOf(path + ":");
            return (
              l.includes("`" + path + "`") ||
              (index >= 0 &&
                (!index || !/[\w./-]/.test(l[index - 1]!)) &&
                /^\d/.test(l.slice(index + path.length + 1)))
            );
          });
      if (line) e.finding = line.trim().slice(0, 240);
    }
  }

  rank(e: Evidence, task: string) {
    const path = e.result.file?.path ?? e.result.metadata.source;
    return (
      (e.finding ? 100 : 0) +
      (path && task.includes(path.split("/").at(-1)!) ? 50 : 0) +
      (e.result.isError ||
      e.result.file?.fresh ||
      e.result.name === "run_command"
        ? 20
        : 0) +
      Math.min(e.reads - 1, 5) * 10 +
      e.accessed
    );
  }

  reference(e: Evidence) {
    const r = e.result;
    return {
      id: e.id,
      tool: r.file ? undefined : r.name,
      error: r.isError || undefined,
      path: r.file?.path ?? r.metadata.source ?? r.metadata.sources?.[0],
      range: r.metadata.lines
        ? ([r.metadata.lines.start, r.metadata.lines.end] as [number, number])
        : r.file?.range,
      unit: r.metadata.lines ? ("lines" as const) : undefined,
      observation: e.observation,
      unverified: e.finding,
    };
  }
}

// Reference only complete, visible source lines. Compare the actual text too
// so a stale version stamp cannot make two different excerpts equivalent.
export function reuseLines(r: ToolExecution, store: EvidenceStore) {
  const lines = r.metadata.lines,
    f = r.file;
  if (!lines || !f || f.fresh || !r.content) return;
  const raw = r.content.split("\n");
  const covered = new Map<number, string>();
  for (const e of store.entries.values()) {
    const p = e.result.file,
      l = e.result.metadata.lines;
    if (
      e.status !== "active" ||
      !p ||
      !l ||
      p.path !== f.path ||
      p.version !== f.version ||
      l.end < lines.start ||
      l.start > lines.end
    )
      continue;
    const prior = e.result.content.split("\n");
    for (
      let i = Math.max(lines.start, l.start);
      i <= Math.min(lines.end, l.end);
      i++
    ) {
      if (raw[i - lines.start] === prior[i - l.start])
        covered.set(i, e.result.id);
    }
  }
  if (!covered.size) return;
  const output = [
    JSON.stringify({
      source: f.path,
      lines: [lines.start, lines.end],
      nextOffset: r.metadata.nextOffset,
    }),
  ];
  for (let i = lines.start; i <= lines.end; i++) {
    const id = covered.get(i);
    if (!id) {
      output.push(i + ": " + raw[i - lines.start]);
      continue;
    }
    const first = i;
    while (covered.get(i + 1) === id) i++;
    output.push(
      first + "-" + i + " unchanged; read_evidence id=" + JSON.stringify(id),
    );
  }
  const body = output.join("\n");
  if (body.length < r.content.length) return body;
}
