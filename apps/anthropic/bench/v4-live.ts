import Anthropic from "@anthropic-ai/sdk";
import { runAgent as current, redact } from "../src/agent/agent";
import {
  contextConfig as production,
  MODEL,
  GATEWAY,
} from "../src/ContextManager/config";
import { credentials } from "../src/orbit/credentials";
import { citations } from "../src/tools/filesystem/citations";
import { mkdtemp, writeFile, symlink, realpath } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { $ } from "bun";

const dir = await mkdtemp(join(tmpdir(), "orbit-compare-"));
const root = join(dir, "target");
await $`mkdir ${root}`;
await $`git -C ../.. archive 0fd13f9 apps/anthropic/src | tar -x -C ${root}`;
const files = (
  await $`git -C ../.. ls-tree -r --name-only 0fd13f9 apps/anthropic/src`.text()
)
  .trim()
  .split("\n");
if (files.length !== 53) throw Error("Unexpected target manifest");
for (const path of files) {
  const expected = await $`git -C ../.. show 0fd13f9:${path}`.quiet();
  if (
    !expected.stdout.equals(
      Buffer.from(await Bun.file(join(root, path)).arrayBuffer()),
    )
  )
    throw Error("Snapshot mismatch");
}
console.log("Verified", files.length, dir);
const revision = process.argv.includes("--previous")
  ? "0fd13f9"
  : process.argv.includes("--baseline")
    ? "406944d"
    : undefined;
let runAgent = current,
  contextConfig = production;
if (revision) {
  await $`git -C ../.. archive ${revision} apps/anthropic/src | tar -x -C ${dir}`;
  const backend = join(dir, "apps/anthropic");
  await symlink(await realpath("node_modules"), join(backend, "node_modules"));
  runAgent = (await import(join(backend, "src/agent/agent.ts"))).runAgent;
  contextConfig = (await import(join(backend, "src/ContextManager/config.ts")))
    .contextConfig;
}
const task = await Bun.file("../../docs/orbit-v4/prompt.txt").text();
const config = contextConfig({
  ORBIT_VERIFIED_ROUTE: GATEWAY + "/v1/messages#" + MODEL,
  ORBIT_VERIFIED_WINDOW: "65536",
  ORBIT_VERIFIED_OUTPUT: "8192",
  ORBIT_EXPANDED_CONTEXT: "1",
  ORBIT_EXPANDED_OUTPUT: "1",
  ORBIT_SESSION_TOKENS: "260000",
  ORBIT_CONTEXT_DIAGNOSTICS: "1",
});
if (!process.argv.includes("--live")) {
  const r = await runAgent({
    root,
    task,
    config,
    cache: true,
    logDir: join(dir, "dry"),
    send: async () => ({
      stop_reason: "end_turn",
      content: [{ type: "text", text: "offline fixture", citations: null }],
    }),
  });
  console.log(revision ?? "current", r.reason, r.state.traces.length);
  process.exit(0);
}
await credentials();
if (!process.env.AICREDITS_API_KEY) throw Error("Missing gateway credentials");
const client = new Anthropic({
  apiKey: null,
  authToken: process.env.AICREDITS_API_KEY,
  baseURL: GATEWAY,
  maxRetries: 0,
});
for (let i = 1; i <= 3; i++) {
  const logDir = join(dir, "run" + i);
  const start = performance.now();
  let ttft: number | undefined;
  const rows: object[] = [];
  let spent = 0;
  const result = await runAgent({
    root,
    task,
    config,
    logDir,
    cache: true,
    send: async (req, signal) => {
      if (spent + 65536 > 260000 && revision)
        throw Error("Control budget exhausted");
      const t = performance.now();
      const stream = client.messages.stream(req, { signal });
      let first: number | undefined;
      stream.on("text", () => {
        first ??= performance.now() - t;
        ttft ??= performance.now() - start;
      });
      const response = await stream.finalMessage();
      const u = response.usage;
      spent +=
        u.input_tokens +
        u.output_tokens +
        (u.cache_read_input_tokens ?? 0) +
        (u.cache_creation_input_tokens ?? 0);
      rows.push({
        ttft: first,
        ms: performance.now() - t,
        thinkingTokens: u.output_tokens_details?.thinking_tokens,
      });
      return response;
    },
  });
  const ms = performance.now() - start;
  const { state: s } = result;
  const checks = citations(result.output, s.evidence);
  const data = {
    run: i,
    ms,
    ttft,
    reason: result.reason,
    tools: s.executions.length,
    errors: s.errors.length,
    resets: s.resets,
    stats: s.evidence.stats,
    totals: s.tokens,
    locations: checks.length,
    supported: checks.filter((c) => c.verified).length,
    requests: s.traces.map(({ components, config, ...r }, i) => ({
      ...r,
      ...rows[i],
    })),
  };
  await writeFile(join(logDir, "metrics.json"), JSON.stringify(data, null, 2), {
    mode: 0o600,
  });
  await writeFile(join(logDir, "answer.md"), redact(result.output), {
    mode: 0o600,
  });
  console.log(logDir, ms, result.reason, s.tokens.totalInput, s.tokens.output);
}
