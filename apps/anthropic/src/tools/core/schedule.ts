import type Anthropic from "@anthropic-ai/sdk";
import type { ToolExecution } from "./executor";
import type { ContextConfig } from "../../ContextManager/config";

// Web tools may prompt for approval or consume a shared first-URL grant.
// Unknown tools, approvals, memory updates and actions are serial barriers.
const independent = new Set([
  "read_file",
  "list_files",
  "search_files",
  "search_content",
]);
export async function schedule(
  calls: Anthropic.ToolUseBlock[],
  config: ContextConfig,
  execute: (call: Anthropic.ToolUseBlock) => Promise<ToolExecution>,
  signal?: AbortSignal,
) {
  const results: ToolExecution[] = [];
  let i = 0;
  while (i < calls.length) {
    signal?.throwIfAborted();
    const start = i;
    if (!independent.has(calls[i]!.name)) {
      results.push(await execute(calls[i++]!));
      continue;
    }
    while (
      i < calls.length &&
      i - start < config.concurrency &&
      independent.has(calls[i]!.name)
    )
      i++;
    const batch = await Promise.all(
      calls.slice(start, i).map(async (call) => {
        const timer = AbortSignal.timeout(config.toolTimeout);
        const stop = signal ? AbortSignal.any([timer, signal]) : timer;
        // Stop the task on timeout. Never start a mutation while a timed-out
        // filesystem operation could still be running.
        return Promise.race([
          execute(call),
          new Promise<never>((_, reject) =>
            stop.addEventListener("abort", () => reject(stop.reason), {
              once: true,
            }),
          ),
        ]);
      }),
    );
    results.push(...batch);
  }
  signal?.throwIfAborted();
  return results;
}
