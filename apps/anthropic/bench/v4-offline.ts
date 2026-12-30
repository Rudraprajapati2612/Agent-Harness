import { RepositoryIndex } from "../src/retrieval/repository";
import { schedule } from "../src/tools/core/schedule";
import { contextConfig } from "../src/ContextManager/config";
import { numbered } from "../src/tools/filesystem/citations";
import { Estimator } from "../src/ContextManager/estimator";
import { join } from "node:path";
import { $ } from "bun";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
const root = await mkdtemp(join(tmpdir(), "orbit-bench-"));
await $`git -C ../.. archive 0fd13f9 apps/anthropic/src | tar -x -C ${root}`;
const samples: Record<string, number[]> = {};
async function timed(label: string, run: () => Promise<unknown>) {
  const before = performance.now();
  await run();
  (samples[label] ??= []).push(performance.now() - before);
}
const cfg = contextConfig({});
const calls = Array.from({ length: 8 }, (_, i) => ({
  type: "tool_use" as const,
  caller: { type: "direct" as const },
  id: String(i),
  name: "read_file",
  input: {},
}));
for (let i = 0; i < 11; i++) {
  for (const rebuild of [true, false])
    await timed(rebuild ? "rebuild" : "refresh", () =>
      RepositoryIndex.create(root, true, rebuild),
    );
  for (const concurrency of [1, 4]) {
    const start = process.memoryUsage().rss;
    let peak = start;
    await timed("mock-" + concurrency, () =>
      schedule(calls, { ...cfg, concurrency }, async (call) => {
        const content = "x".repeat(12000);
        await Bun.sleep(10);
        peak = Math.max(peak, process.memoryUsage().rss);
        return {
          id: call.id,
          name: call.name,
          isError: false,
          content,
          durationMs: 10,
          metadata: { truncated: false, retrievable: true },
        };
      }),
    );
    (samples["rssDelta-" + concurrency] ??= []).push(peak - start);
  }
}
for (const [label, values] of Object.entries(samples))
  console.log(
    label,
    values.sort((a, b) => a - b)[5],
    "median",
    values.at(-1),
    "max",
  );
const csv = await Bun.file("../../docs/orbit-v4/requests.csv").text();
let original = 0,
  calibrated = 0,
  n = 0;
for (const row of csv.trim().split("\n").slice(1)) {
  const [, , raw, actual] = row.split(",").map(Number);
  original += Math.abs(raw! - actual!) / actual!;
  calibrated += Math.abs(new Estimator().estimate(raw!) - actual!) / actual!;
  n++;
}
console.log("historical MAPE", original / n, calibrated / n);
let bytes = 0,
  numberBytes = 0;
for await (const f of new Bun.Glob("**/*.ts").scan(root)) {
  const content = await Bun.file(join(root, f)).text();
  bytes += Buffer.byteLength(JSON.stringify(content));
  numberBytes += Buffer.byteLength(JSON.stringify(numbered(content, 1)));
}
console.log(
  "numbering raw vs numbered estimated tokens",
  Math.ceil(bytes / 3),
  Math.ceil(numberBytes / 3),
);
