// Copied alongside the frozen runner source in the batch, outside the target.
import { runAgent } from "./src/agent/agent";
const [mode, root, task] = process.argv.slice(2);
if (!root || !task || !["B", "C", "D"].includes(mode!)) throw Error("Invalid trial");
await runAgent({
  root, task, web: false, cache: false, logDir: "logs",
  ...(mode === "B" ? { memory: false, budget: false as const } :
      mode === "D" ? { budget: 16000 } : {}),
});
