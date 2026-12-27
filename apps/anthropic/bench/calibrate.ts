// No provider calls. Reuse recorded V1 tool choices to probe V2 budgets.
import { runAgent } from "../src/agent/agent";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
const base = join(import.meta.dir, "logs/20261223-130242-400h9waj");
const root = join(base, "context-engineering");
const tasks = await Bun.file(join(import.meta.dir, "tasks.json")).json();
const out = await mkdtemp(join(tmpdir(), "orbit-budget-"));
try {
  for (const budget of [32000, 18000, 16000, 14000, 12000, 10000]) {
    let pruned = 0, compacted = 0, stopped = 0, both = 0;
    for (const {id, task} of tasks.filter((t: {kind:string}) => ["broad","absent"].includes(t.kind))) {
      for (const trial of [1,2,3]) {
        const name = id + "-" + trial;
        let turn = 0;
        const {state, reason} = await runAgent({
          root, task, budget, web: false, cache: false,
          logDir: join(out, String(budget), name),
          send: async () => (await Bun.file(join(base, name, "logs", "turn-" + (++turn) + "-response.json")).json()).response,
        });
        const sent = state.budgets.slice(0, turn);
        const p = sent.some(b => b.pruned > 0), c = sent.some(b => b.compacted > 0);
        pruned += +p;
        compacted += +c;
        both += +(p && c);
        stopped += +(reason === "context_budget");
      }
    }
    console.log({budget, pruned, compacted, both, stopped});
  }
} finally {
  await rm(out, { recursive: true, force: true });
}
