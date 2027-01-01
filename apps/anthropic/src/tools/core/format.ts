import { numbered } from "../filesystem/citations";
import type { ToolExecution } from "./executor";
import type { ContextConfig } from "../../ContextManager/config";
import type { Match } from "../../retrieval/repository";

export function standardResult(r: ToolExecution) {
  const { content, metadata, name, isError } = r;
  return !isError && ["web_fetch", "web_search", "web_scrape"].includes(name)
    ? content
    : JSON.stringify({ content, metadata });
}

function command(r: ToolExecution) {
  const { status, output, truncated, recovered } = JSON.parse(r.content);
  if (typeof output !== "string" || typeof status !== "number")
    return r.content;
  const lines = output.split("\n") as string[];
  const keep = new Set<number>();
  let used = 0;
  const add = (i: number) => {
    if (i < 0 || i >= lines.length || keep.has(i)) return;
    const size = lines[i]!.length + 1;
    if (used + size <= 3600) {
      keep.add(i);
      used += size;
    }
  };
  if (!recovered) {
    lines.forEach((l, i) => {
      if (/fail|error|exception|panic|assert|expected|received/i.test(l)) {
        add(i);
        add(i + 1);
      }
    });
    for (let i = 0; i < lines.length; i++) {
      if (
        i &&
        lines[i] === lines[i - 1] &&
        /progress|building|download|compiling|\d+%/i.test(lines[i]!)
      )
        continue;
      add(i);
    }
  }
  const partial = !recovered && keep.size < lines.length;
  const selected = lines.filter((_, i) => keep.has(i)).join("\n");
  const longError = lines.find(
    (l) => l.length >= 3600 && /fail|error|exception|panic|assert/i.test(l),
  );
  return (
    "[exit " +
    status +
    (truncated ? "; capture truncated" : "") +
    (partial
      ? "; filtered, recover via run_command command=:orbit-output " +
        r.id +
        " for captured output"
      : "") +
    "]\n" +
    (partial
      ? (longError ? longError.slice(0, 600) + "…\n" : "") +
        (selected || output.slice(0, 1200))
      : output)
  );
}

export function formatResult(r: ToolExecution, c: ContextConfig) {
  const m = r.metadata;
  if (c.filter && r.name === "run_command" && r.content.startsWith("{")) {
    try {
      return command(r);
    } catch {
      return standardResult(r);
    }
  }
  if (r.isError) return c.filter ? "[error] " + r.content : standardResult(r);
  if (r.file && (c.filter || m.lines)) {
    const f = r.file;
    const range = m.lines
      ? m.lines.total === 0
        ? "empty, 0 lines"
        : "lines " + m.lines.start + "-" + m.lines.end + " of " + m.lines.total
      : "line " +
        f.line +
        ", UTF16 [" +
        f.range.join(",") +
        ") of " +
        m.totalChars;
    return (
      "[" +
      JSON.stringify(f.path) +
      " " +
      range +
      (m.nextOffset !== undefined
        ? "; partial, nextOffset=" + m.nextOffset
        : f.range[0]
          ? "; partial, EOF"
          : "; complete") +
      "]\n" +
      (c.lines || m.lines ? numbered(r.content, f.line) : r.content)
    );
  }
  if (!c.filter) return standardResult(r);
  if (r.name === "list_files" && m.listing) {
    const { files, dirs, ignored, shown } = m.listing;
    return (
      "[" +
      JSON.stringify(m.source) +
      " files=" +
      files +
      " dirs=" +
      dirs +
      " ignored=" +
      ignored +
      " shown=" +
      shown +
      (m.truncated
        ? " partial, nextOffset=" + m.nextOffset
        : m.offset
          ? " final page"
          : " complete within policy") +
      "]\n" +
      r.content
    );
  }
  if (r.name === "search_files" || r.name === "search_content") {
    const hits: Match[] = JSON.parse(r.content);
    const groups = new Map<string, Set<string>>();
    for (const hit of hits) {
      const lines = groups.get(hit.path) ?? new Set<string>();
      if (hit.line !== undefined)
        lines.add(
          hit.line +
            (c.lines ? "" : " @" + hit.offset) +
            (hit.clipped ? " [excerpt]" : "") +
            " " +
            hit.excerpt,
        );
      groups.set(hit.path, lines);
    }
    return (
      "[" +
      (hits.length ? "matches=" + hits.length : "no matches on page") +
      (m.truncated
        ? "; partial, nextOffset=" + m.nextOffset
        : "; end of matches") +
      (m.indexLimited ? "; limited index" : "; indexed files only") +
      "]\n" +
      [...groups]
        .map(([path, lines]) => [JSON.stringify(path), ...lines].join("\n"))
        .join("\n")
    );
  }
  return standardResult(r);
}
