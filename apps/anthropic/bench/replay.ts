// Offline integration check. Replay recorded responses against the new tools.
// This cannot measure new model behavior, accuracy, cost or latency.
import { runAgent } from "../src/agent/agent";
import { join } from "node:path";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";

const baseline = join(import.meta.dir, "logs/20261223-130242-400h9waj");
const root = join(baseline, "context-engineering");
const tasks = await Bun.file(join(import.meta.dir, "tasks.json")).json();
const { runs } = await Bun.file(join(import.meta.dir, "metrics.json")).json();
const out = await mkdtemp(join(tmpdir(), "agent-replay-"));
let turns = 0,
  calls = 0,
  cases = 0;
try {
  for (const { id, task } of tasks) {
    for (let rep = 1; rep <= 3; rep++) {
      const name = id + "-" + rep;
      const reference = runs[name];
      const logs = join(baseline, name, "logs");
      let turn = 0;
      const { state } = await runAgent({
        root,
        task,
        memory: false,
        budget: false,
        logDir: join(out, name),
        send: async (req) => {
          turn++;
          assert.equal(req.model, "anthropic/claude-haiku-5-5");
          assert.equal(req.max_tokens, 4096);
          assert.equal(req.messages.length, 2 * turn - 1);
          const payload = await Bun.file(
            join(logs, "turn-" + turn + "-response.json"),
          ).json();
          return payload.response;
        },
      });
      assert.equal(turn, reference.turns);
      assert.equal(state.executions.length, reference.calls);
      assert.deepEqual(state.filesRead, reference.files);
      assert.equal(state.tokens.totalInput, reference.input_total);
      assert.equal(state.tokens.output, reference.output);
      assert.equal(state.errors.length, reference.errors.length);
      assert.deepEqual(state.stops, reference.stops);
      turns += turn;
      calls += state.executions.length;
      cases++;
    }
  }
  console.log("Offline replay passed", { cases, turns, calls });
} finally {
  await rm(out, { recursive: true, force: true });
}
