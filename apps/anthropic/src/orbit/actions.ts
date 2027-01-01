import { spawn } from "node:child_process";
import {
  mkdtemp,
  rm,
  readFile,
  writeFile,
  lstat,
  rename,
  realpath,
  unlink,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, dirname, resolve, relative, isAbsolute } from "node:path";
import { z } from "zod";
import { defineTool } from "../tools/core/define-tool";
import { safePath } from "../tools/filesystem/safe_path";
import { redact } from "../agent/agent";

type Emit = (event: Record<string, unknown>) => void;
export class Gate {
  private grants = new Set<string>();
  private pending?: {
    id: number;
    permission: string;
    finish: (ok: boolean, remember: boolean) => void;
  };
  reset() {
    this.pending?.finish(false, false);
    this.grants.clear();
  }
  decide(id: number, permission: string, decision: string) {
    const p = this.pending;
    if (
      !p ||
      p.id !== id ||
      p.permission !== permission ||
      decision === "explain"
    )
      return;
    p.finish(
      decision === "once" || decision === "session",
      decision === "session",
    );
  }
  async ask(
    id: number,
    signal: AbortSignal,
    emit: Emit,
    key: string,
    command: string,
    purpose: string,
    explanation: string,
  ) {
    signal.throwIfAborted();
    if (
      this.pending ||
      redact(command) !== command ||
      /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u.test(command)
    )
      throw Error("Unsafe preview");
    if (this.grants.has(key)) return;
    const permission = crypto.randomUUID();
    const ok = await new Promise<boolean>((resolve) => {
      const abort = () => finish(false, false);
      const finish = (ok: boolean, remember: boolean) => {
        signal.removeEventListener("abort", abort);
        this.pending = undefined;
        if (remember) this.grants.add(key);
        emit({ type: "resolved", permission });
        resolve(ok);
      };
      this.pending = { id, permission, finish };
      signal.addEventListener("abort", abort, { once: true });
      emit({ type: "permission", permission, command, purpose, explanation });
    });
    signal.throwIfAborted();
    if (!ok) throw Error("Permission denied");
  }
}

// Limit retained output independently of the amount drained from both pipes.
export async function shell(
  root: string,
  command: string,
  signal: AbortSignal,
  filter = false,
) {
  signal.throwIfAborted();
  if (process.platform === "win32") throw Error("POSIX shell required");
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      ([k]) => !/KEY|TOKEN|SECRET|PASSWORD|CREDENTIAL|ORBIT_/i.test(k),
    ),
  );
  const proc = spawn("/bin/sh", ["-c", command], {
    cwd: root,
    detached: true,
    stdio: ["ignore", "pipe", "pipe"],
    env,
  });
  let output = "",
    tail = "",
    truncated = false;
  for (const stream of [proc.stdout, proc.stderr])
    stream.on("data", (buf) => {
      const chunk = buf.toString();
      if (output.length + chunk.length > 8192) truncated = true;
      tail = (tail + chunk).slice(-4096);
      if (output.length < 8192) output += chunk.slice(0, 8192 - output.length);
    });
  const stop = () => {
    if (proc.pid)
      try {
        process.kill(-proc.pid, "SIGKILL");
      } catch {}
  };
  signal.addEventListener("abort", stop, { once: true });
  try {
    const status = await new Promise<number>((resolve, reject) => {
      proc.once("error", reject);
      proc.once("close", (code) => resolve(code ?? -1));
    });
    signal.throwIfAborted();
    return {
      status,
      output: redact(
        truncated && filter
          ? output.slice(0, 4096) + "\n[capture gap]\n" + tail
          : output,
      ),
      truncated,
    };
  } finally {
    signal.removeEventListener("abort", stop);
  }
}
export type Patch = {
  path: string;
  patch: string;
  added: number;
  removed: number;
};
export async function diff(
  path: string,
  before: string,
  after: string,
): Promise<Patch> {
  const dir = await mkdtemp(join(tmpdir(), "orbit-"));
  try {
    await Promise.all([
      writeFile(join(dir, "before"), before),
      writeFile(join(dir, "after"), after),
    ]);
    const proc = Bun.spawn(
      [
        "git",
        "diff",
        "--no-index",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--",
        "before",
        "after",
      ],
      { cwd: dir, stdout: "pipe", stderr: "ignore" },
    );
    const text = await new Response(proc.stdout).text();
    if ((await proc.exited) > 1) throw Error("Diff failed");
    const patch = text.includes("@@")
      ? text.slice(text.indexOf("@@"))
      : text.includes("Binary files")
        ? "Binary file changed"
        : "";
    return {
      path,
      patch,
      added: patch.match(/^\+/gm)?.length ?? 0,
      removed: patch.match(/^-/gm)?.length ?? 0,
    };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

async function snapshot(root: string, path: string) {
  const full = resolve(root, path);
  if (
    isAbsolute(path) ||
    relative(root, full) !== path ||
    path.split(/[\\/]/).some((p) => p.startsWith(".")) ||
    /\.(pem|key|pfx|p12)$/i.test(path)
  )
    throw Error("Invalid file");
  if ((await safePath(root, dirname(path))) !== dirname(full))
    throw Error("Invalid directory");
  const info = await lstat(full).catch((e) => {
    if (e.code !== "ENOENT") throw e;
  });
  if (!info) return { full, text: "", mode: undefined };
  if (!info.isFile() || info.size > 256000 || (await realpath(full)) !== full)
    throw Error("Invalid file");
  const text = new TextDecoder("utf-8", { fatal: true }).decode(
    await readFile(full),
  );
  if (text.includes("\0")) throw Error("Binary file");
  return { full, text, mode: info.mode };
}
export function actions(
  root: string,
  id: number,
  signal: AbortSignal,
  gate: Gate,
  emit: Emit,
  patches: Map<string, Patch>,
) {
  const run = defineTool({
    name: "run_command",
    description:
      "Run a single POSIX shell command after explicit user approval. Never include credentials.",
    schema: z.object({ command: z.string().min(1).max(500) }),
    async execute({ command }, context) {
      if (context.config?.filter && command.startsWith(":orbit-output ")) {
        const entry = context.evidence?.entries.get(command.slice(14));
        if (entry?.result.name !== "run_command")
          throw Error("Unknown command");
        return JSON.stringify({
          ...JSON.parse(entry.result.content),
          recovered: true,
        });
      }
      await gate.ask(
        id,
        signal,
        emit,
        JSON.stringify(["shell", root, command]),
        command,
        "Run a shell command in the current workspace.",
        "Runs /bin/sh -c with your user privileges. Commands may modify files or access the network.",
      );
      const { status, output, truncated } = await shell(
        root,
        command,
        context.config
          ? AbortSignal.any([
              signal,
              AbortSignal.timeout(context.config.shellTimeout),
            ])
          : signal,
        context.config?.filter,
      );
      return JSON.stringify({
        status,
        output,
        ...(context.config?.filter && { truncated }),
      });
    },
  });
  const write = defineTool({
    name: "write_file",
    description:
      "Create or replace a UTF-8 project file in an existing directory after approval. Read existing contents first.",
    schema: z.object({
      path: z.string().min(1).max(300),
      content: z.string().max(128000),
    }),
    async execute({ path, content }) {
      const before = await snapshot(root, path);
      const op = before.mode === undefined ? "Create" : "Replace";
      const hash = new Bun.CryptoHasher("sha256").update(content).digest("hex");
      const patch = await diff(path, before.text, content);
      const preview =
        op +
        " " +
        JSON.stringify(path) +
        " +" +
        patch.added +
        " -" +
        patch.removed;
      await gate.ask(
        id,
        signal,
        emit,
        JSON.stringify([op, root, path, before.text, content]),
        preview,
        "Write " + Buffer.byteLength(content) + " bytes to the project file.",
        "Writes the entire file. SHA-256 of proposed content: " + hash,
      );
      const now = await snapshot(root, path);
      if (now.text !== before.text || now.mode !== before.mode)
        throw Error("File changed during review");
      signal.throwIfAborted();
      if (now.mode === undefined)
        await writeFile(now.full, content, { flag: "wx", mode: 0o600 });
      else {
        const tmp = join(dirname(now.full), ".orbit-" + crypto.randomUUID());
        try {
          await writeFile(tmp, content, { flag: "wx", mode: now.mode & 0o777 });
          signal.throwIfAborted();
          await rename(tmp, now.full);
        } finally {
          await unlink(tmp).catch(() => {});
        }
      }
      patches.set(path, patch);
      emit({ type: "diff", files: [...patches.values()] });
      return preview;
    },
  });
  return { run, write };
}
