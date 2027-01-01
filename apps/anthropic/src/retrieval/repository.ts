import { readFile, stat, realpath } from "node:fs/promises";
import path from "node:path";
import { isDocument } from "../tools/filesystem/document";
import { safePath } from "../tools/filesystem/safe_path";

const MAX_FILES = 3000;
const MAX_BYTES = 16 * 1024 * 1024;
const MAX_FILE_BYTES = 1024 * 1024;
const ignored = [
  "node_modules",
  "target",
  "dist",
  "out",
  "build",
  "coverage",
  "logs",
  "bench",
  "vendor",
];
const stopWords = new Set(
  "the and this that with from how what which for are does into its explain please".split(
    " ",
  ),
);

interface Document {
  path: string;
  text: string;
  symbols: string[];
  version: string;
}

export interface Match {
  path: string;
  line?: number;
  offset?: number;
  excerpt?: string;
  clipped?: boolean;
}

// Bounded snapshots share unchanged immutable documents across turns. ripgrep handles nested
// ignore rules even in the benchmark copy, which has no .git directory.
export class RepositoryIndex {
  private static workspaces = new Map<string, RepositoryIndex>();
  reused = 0;
  private refreshing?: Promise<void>;
  refresh() {
    return (this.refreshing ??= RepositoryIndex.create(this.root)
      .then((next) => {
        this.documents = next.documents;
        this.limited = next.limited;
        this.reused = next.reused;
      })
      .catch(() => {
        this.documents = [];
        this.limited = true;
      })
      .finally(() => {
        this.refreshing = undefined;
      }));
  }
  private documents: Document[] = [];
  private constructor(readonly root: string) {}
  limited = false;

  static async create(root: string, indexFiles = true, rebuild = false) {
    const index = new RepositoryIndex(await realpath(root));
    if (!indexFiles) return index;
    if (!Bun.which("rg"))
      throw new Error("Install ripgrep (rg) to index the repository");
    const scan = Bun.spawn(
      [
        "rg",
        "--no-config",
        "--files",
        "--no-require-git",
        "-0",
        ...ignored.flatMap((name) => ["-g", "!" + name + "/"]),
        "-g",
        "!*.pem",
        "-g",
        "!*.key",
        "-g",
        "!*.p12",
        "-g",
        "!*.pfx",
      ],
      { cwd: index.root, stdout: "pipe", stderr: "ignore" },
    );
    const paths = (await new Response(scan.stdout).text())
      .split("\0")
      .filter(Boolean)
      .sort();
    if ((await scan.exited) > 1) index.limited = true;
    const previous = new Map(
      (rebuild ? [] : (this.workspaces.get(index.root)?.documents ?? [])).map(
        (d) => [d.path, d],
      ),
    );
    let bytes = 0;
    for (const file of paths) {
      if (index.documents.length >= MAX_FILES || bytes >= MAX_BYTES) {
        index.limited = true;
        break;
      }
      try {
        const full = await safePath(index.root, file);
        const info = await stat(full, { bigint: true });
        const version = [
          info.dev,
          info.ino,
          info.size,
          info.ctimeNs,
          info.mtimeNs,
          info.mode,
        ].join("/");
        const size = Number(info.size);
        if (!info.isFile()) continue;
        // Make documents discoverable without parsing every file at startup.
        if (isDocument(full)) {
          index.documents.push({ path: file, text: "", symbols: [], version });
          continue;
        }
        if (size > MAX_FILE_BYTES || bytes + size > MAX_BYTES) {
          index.limited = true;
          continue;
        }
        const old = previous.get(file);
        if (old?.version === version) {
          index.documents.push(old);
          bytes += size;
          index.reused++;
          continue;
        }
        const buffer = await readFile(full);
        if (buffer.length !== size) {
          index.limited = true;
          continue;
        }
        if (buffer.includes(0)) continue;
        const text = buffer.toString("utf8");
        bytes += buffer.length;
        const symbols = [];
        for (const m of text.matchAll(
          /^\s*export\s+(?:default\s+)?(?:async\s+)?(?:function|class|const|type|interface)\s+([\w$]+)/gm,
        )) {
          symbols.push(m[1]!);
          if (symbols.length === 6) break;
        }
        index.documents.push({ path: file, text, symbols, version });
      } catch {
        index.limited = true;
      }
    }
    this.workspaces.delete(index.root);
    this.workspaces.set(index.root, index);
    if (this.workspaces.size > 3)
      this.workspaces.delete(this.workspaces.keys().next().value!);
    return index;
  }

  // Group by workspace or top-level folder so one large package cannot fill the map.
  map(limit = 20) {
    const groups = new Map<string, { files: number; examples: string[] }>();
    for (const doc of this.documents) {
      const parts = doc.path.split("/");
      const key =
        parts.length === 1
          ? "."
          : parts
              .slice(0, /^(apps|packages)$/.test(parts[0]!) ? 2 : 1)
              .join("/");
      const group = groups.get(key) ?? { files: 0, examples: [] };
      group.files++;
      if (group.examples.length < 4)
        group.examples.push(path.relative(key, doc.path));
      groups.set(key, group);
    }
    return {
      groups: Object.fromEntries([...groups].slice(0, limit)),
      limited: this.limited || groups.size > limit,
    };
  }

  relevant(query: string, limit = 6) {
    const terms = [...new Set(query.toLowerCase().match(/[a-z0-9_$-]{3,}/g))]
      .filter((t) => !stopWords.has(t))
      .slice(0, 32);
    const candidates = this.documents.map((doc) => {
      const file = doc.path.toLowerCase();
      const base = path.parse(file).name;
      const symbols = doc.symbols.join(" ").toLowerCase();
      const text = doc.text.toLowerCase();
      let score = 0;
      for (const term of terms) {
        if (base === term) score += 12;
        else if (file.includes(term)) score += 4;
        if (symbols.includes(term)) score += 4;
        if (text.includes(term)) score += term.includes("_") ? 6 : 1;
      }
      return { score, doc };
    });
    // Include local dependencies of the strongest hits. A helper may contain
    // none of the words in a task even though an entry point imports it.
    const ranked = candidates
      .filter((x) => x.score > 0)
      .sort((a, b) => b.score - a.score);
    const imports = new Map<string, number>();
    for (const { doc, score } of ranked.slice(0, 3)) {
      for (const m of doc.text.matchAll(/\bfrom\s+["'](\.[^"'\n]+)["']/g)) {
        const key = path
          .join(path.dirname(doc.path), m[1]!)
          .replace(/\.[jt]sx?$/, "");
        if (!imports.has(key)) imports.set(key, score * 0.75);
      }
    }
    return candidates
      .map(({ doc, score }) => ({
        path: doc.path,
        symbols: doc.symbols,
        score: Math.max(
          score,
          imports.get(doc.path.replace(/\.[jt]sx?$/, "")) ?? 0,
        ),
      }))
      .filter((x) => x.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, limit);
  }

  *search(
    kind: "files" | "content",
    query: string,
    scope?: string,
    compact = false,
    options: { ignoreCase?: boolean; extension?: string; exact?: boolean } = {},
  ): Generator<Match> {
    if (!query) throw new Error("Empty query");
    const literal = options.ignoreCase
      ? new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu")
      : undefined;
    for (const doc of this.documents) {
      if (options.extension && !doc.path.endsWith("." + options.extension))
        continue;
      if (scope && doc.path !== scope && !doc.path.startsWith(scope + "/"))
        continue;
      if (kind === "files") {
        if (
          options.exact
            ? doc.path === query
            : doc.path.toLowerCase().includes(query.toLowerCase())
        )
          yield { path: doc.path };
        continue;
      }
      // Literal, case-sensitive matches preserve offsets even for Unicode text.
      let start = 0,
        line = 1;
      while (start < doc.text.length) {
        if (literal) literal.lastIndex = start;
        const offset = literal
          ? (literal.exec(doc.text)?.index ?? -1)
          : doc.text.indexOf(query, start);
        if (offset < 0) break;
        for (let i = start; i < offset; i++) if (doc.text[i] === "\n") line++;
        if (
          options.exact &&
          (/[\w$]/.test(doc.text.charAt(offset - 1)) ||
            /[\w$]/.test(doc.text.charAt(offset + query.length)))
        ) {
          start = offset + query.length;
          continue;
        }
        if (compact) {
          const from = doc.text.lastIndexOf("\n", offset - 1) + 1;
          const newline = doc.text.indexOf("\n", offset);
          const to = newline < 0 ? doc.text.length : newline;
          const clipped = to - from > 480;
          yield {
            path: doc.path,
            line,
            offset,
            clipped,
            excerpt: doc.text
              .slice(
                clipped ? Math.max(from, offset - 120) : from,
                clipped ? Math.min(to, offset + query.length + 120) : to,
              )
              .replace(/\r$/, ""),
          };
          start = to;
          continue;
        }
        yield {
          path: doc.path,
          line,
          offset,
          excerpt: doc.text.slice(
            Math.max(0, offset - 80),
            offset + query.length + 100,
          ),
        };
        start = offset + query.length;
      }
    }
  }
}
