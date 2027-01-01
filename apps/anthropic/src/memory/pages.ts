import {
  linePage,
  RangeErrorForRead,
  type LineRequest,
} from "../tools/filesystem/lines";
import { access, constants, realpath, stat } from "node:fs/promises";
import { relative, resolve } from "node:path";
import { safePath } from "../tools/filesystem/safe_path";
import { readText } from "../tools/filesystem/document";
import type { ToolResult } from "../tools/core/types";

export function threshold(name: string, fallback: number) {
  const value = Number(process.env[name]);
  return Number.isSafeInteger(value) && value >= 0 ? value : fallback;
}

export interface ReadRequest {
  path: string;
  offset: number;
  limit: number;
  fresh?: boolean;
  lines?: LineRequest;
}
export interface FilePage {
  path: string;
  version: string;
  hash: string;
  requested: [number, number];
  range: [number, number];
  fresh: boolean;
  line: number;
  pageTokens?: number;
}

export function page(
  text: string,
  { path, offset, limit }: ReadRequest,
  start = 0,
  total = text.length,
): ToolResult {
  if (offset > total) throw Error("Offset exceeds file length");
  let end = Math.min(total, offset + limit);
  if (end < total && /[\uD800-\uDBFF]/.test(text.charAt(end - start - 1)))
    end--;
  return {
    content: text.slice(offset - start, end - start),
    metadata: {
      source: path,
      offset,
      totalChars: total,
      retrievable: true,
      truncated: end < total,
      ...(end < total && { nextOffset: end }),
    },
  };
}

function lineAt(text: string, offset: number, line: number) {
  for (let i = 0; i < offset; i++) if (text[i] === "\n") line++;
  return line;
}

async function versionOf(full: string) {
  await access(full, constants.R_OK);
  const s = await stat(full, { bigint: true });
  return [s.dev, s.ino, s.size, s.mtimeNs, s.ctimeNs, s.mode].join("/");
}

type Cached = ToolResult & { file: FilePage };
export class PageCache {
  private pages: Cached[] = [];
  private pending = new Map<string, Promise<void>>();
  private texts = new Map<string, { version: string; text: string }>();
  private generation = 0;
  constructor(
    readonly root: string,
    readonly limit = threshold("ORBIT_CACHE_PAGES", 64),
  ) {}

  async current(file: FilePage) {
    try {
      const full = await safePath(this.root, file.path);
      return (
        relative(this.root, full) === file.path &&
        (await versionOf(full)) === file.version
      );
    } catch {
      return false;
    }
  }

  invalidate(path?: string) {
    this.generation++;
    if (path) this.texts.delete(path);
    else this.texts.clear();
    const old = this.pages.length;
    this.pages = this.pages.filter(
      (p) => path !== undefined && p.file.path !== path,
    );
    return old - this.pages.length;
  }

  // Serialize lookups through insertion, including concurrent calls in a batch.
  read(
    root: string,
    request: ReadRequest,
    onInvalid: (path?: string) => void,
    stats: { filesystemCacheHits: number; overlaps: number },
  ) {
    const key = request.lines ? resolve(root, request.path) : "legacy";
    const work = (this.pending.get(key) ?? Promise.resolve()).then(async () => {
      const base = await realpath(root);
      if (base !== this.root) throw Error("Repository root mismatch");
      let path = relative(base, resolve(base, request.path));
      try {
        const full = await safePath(base, request.path);
        path = relative(base, full);
        const version = await versionOf(full);
        const { offset, limit, fresh = false } = request;
        if (
          this.pages.some(
            (p) => p.file.path === path && p.file.version !== version,
          )
        )
          onInvalid(path);
        const generation = this.generation;
        const candidates = this.pages.filter(
          (p) => p.file.path === path && p.file.version === version,
        );
        const end = offset + limit;
        const cached = fresh
          ? undefined
          : candidates.find(({ file, metadata }) => {
              const lines = metadata.lines;
              if (request.lines) {
                if (!lines || offset < lines.start) return false;
                if (request.lines.explicit)
                  return lines.end >= Math.min(lines.total, end - 1);
                return (
                  lines.end === lines.total ||
                  (lines.start === offset &&
                    !lines.requestedLimit &&
                    file.pageTokens === request.lines.tokens)
                );
              }
              if (lines) return false;
              const [a, b] = file.range;
              // An identical request can also reuse a page shortened at a surrogate pair.
              return (
                a <= offset &&
                (b >= Math.min(end, metadata.totalChars!) ||
                  (a === offset && file.requested[1] === end))
              );
            });

        const prior = this.texts.get(path);
        const reuse = !fresh && !cached && prior?.version === version;
        const text = cached
          ? cached.content
          : reuse
            ? prior.text
            : await readText(base, full);
        const start = cached?.file.range[0] ?? 0;
        const { result, charStart } = request.lines
          ? linePage(text, request, cached)
          : {
              result: page(text, request, start, cached?.metadata.totalChars),
              charStart: offset,
            };
        if (
          generation !== this.generation ||
          (await safePath(base, request.path)) !== full ||
          (await versionOf(full)) !== version ||
          generation !== this.generation
        )
          throw Error("File changed during read");
        if (
          !cached &&
          request.lines &&
          this.limit &&
          text.length <= 256 * 1024
        ) {
          this.texts.set(path, { version, text });
          if (this.texts.size > Math.min(8, this.limit))
            this.texts.delete(this.texts.keys().next().value!);
        }
        if (cached || reuse) stats.filesystemCacheHits++;
        else if (
          candidates.some(
            (p) =>
              p.metadata.totalChars !== text.length ||
              text.slice(...p.file.range) !== p.content,
          )
        ) {
          // A forced or extending read can expose a collision on coarse clocks.
          onInvalid(path);
        }
        // Detach a short page from a potentially very large decoded string.
        if (!cached && result.content.length < text.length)
          result.content = Buffer.from(result.content, "utf16le").toString(
            "utf16le",
          );
        const actualEnd = charStart + result.content.length;
        if (
          candidates.some(
            ({
              file: {
                range: [a, b],
              },
            }) =>
              a < actualEnd &&
              b > charStart &&
              (a !== charStart || b !== actualEnd),
          )
        )
          stats.overlaps++;
        const file: FilePage = {
          path,
          version,
          fresh,
          requested: [offset, end],
          range: [charStart, actualEnd],
          ...(request.lines && { pageTokens: request.lines.tokens }),
          line: request.lines
            ? offset
            : lineAt(text, offset - start, cached?.file.line ?? 1),
          hash: new Bun.CryptoHasher("sha256")
            .update(result.content)
            .digest("hex"),
        };
        const entry = { ...result, file };
        // Keep only bounded pages. Reuse the same immutable string as the result.
        if (this.limit) {
          this.pages = this.pages.filter(
            (p) =>
              p.file.path !== path ||
              p.file.range[0] !== charStart ||
              p.file.range[1] !== file.range[1],
          );
          this.pages.unshift({
            ...entry,
            metadata: { ...result.metadata },
            file: structuredClone(file),
          });
          this.pages.length = Math.min(this.limit, this.pages.length);
        }
        return entry;
      } catch (error) {
        if (error instanceof RangeErrorForRead) throw error;
        // A denied alias must also retire the prior canonical destination.
        const alias = this.pages.find(
          (p) => p.metadata.source === request.path,
        );
        if (alias && alias.file.path !== path) onInvalid(alias.file.path);
        onInvalid(path);
        throw error;
      }
    });
    const pending = work.then(
      () => {},
      () => {},
    );
    this.pending.set(key, pending);
    void pending.then(() => {
      if (this.pending.get(key) === pending) this.pending.delete(key);
    });
    return work;
  }
}
