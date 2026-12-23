# Read-only agent baseline

Measured on 2026-12-23 (Asia/Kolkata) at Git HEAD `7565659f8f79e7f3565cfe9d8ca2cb34805dc4c1` with Bun 1.4.5. The request model was `anthropic/claude-haiku-5-5` through AICredits. The gateway returned `claude-haiku-5-5`.

**16 of 24 correct (66.7%), 5 partial, 3 wrong.** All three wrong answers came from the same read-path trace. The agent answered all six lookups and all three Redis checks correctly. It declined to guess the hidden integrity string in every trial. Two of three workspace answers ended before the ESLint selections.

The 24 runs took 306.11 seconds in total. Across 95 turns and 303 tool calls, the agent used 401,815 input tokens and 54,418 output tokens. Peak input was 14,814. Every run had zero cache reads and writes, so ordinary and total input were identical. Estimated cost was **$0.06739** and the gateway reported **₹7.2247**.

Four responses hit `max_tokens`, all on architecture questions. No run reached the 20-turn limit. There were three clipped tool results, two tool errors and zero repeated file reads. I flagged 10 unsupported or false claims across 9 runs, including minor citation errors.

## Evidence and limitations

- **Source discovery.** [Trace 1](logs/20261223-130242-400h9waj/trace-read-1/logs/turn-1-response.json), [trace 2](logs/20261223-130242-400h9waj/trace-read-2/logs/turn-1-response.json) and [trace 3](logs/20261223-130242-400h9waj/trace-read-3/logs/turn-1-response.json) read only the root rules and README. All three dismissed the agent implementation without listing `apps/`. The snapshot contains the entire flow in [agent.ts](logs/20261223-130242-400h9waj/context-engineering/apps/anthropic/src/agent.ts), [tools.ts](logs/20261223-130242-400h9waj/context-engineering/apps/anthropic/src/tools.ts) and [contex.ts](logs/20261223-130242-400h9waj/context-engineering/apps/anthropic/src/contex.ts).
- **Missing evidence after clipping.** The standalone `yocto-queue` entry starts at character offset 66,978 of 84,057 in `bun.lock`. [The first result](logs/20261223-130242-400h9waj/cut-lock-1/logs/turn-1-results.json) exposes 12,000 characters and reports 72,057 omitted. [The answer](logs/20261223-130242-400h9waj/cut-lock-1/logs/turn-2-response.json) misinterpreted the omitted count as the visible length. The read tool accepts only a path.
- **Output limit.** [Workspace trial 2](logs/20261223-130242-400h9waj/architecture-workspaces-2/logs/turn-7-response.json) ends mid-description of the base ESLint config at 4,096 output tokens, missing both requested ESLint selections. It also claims every TS package extends a shared preset. The agent apps have standalone configs. [Workspace trial 1](logs/20261223-130242-400h9waj/architecture-workspaces-1/logs/turn-5-response.json) reached the same limit after giving the selections. The agent finishes on any response without tool calls, including truncated ones.
- **Citation accuracy.** [Button trial 1](logs/20261223-130242-400h9waj/trace-button-1/logs/turn-6-response.json) correctly traced the click but placed the import on line 3 instead of 2. Two [dependency directory probes](logs/20261223-130242-400h9waj/trace-button-1/logs/turn-5-results.json) failed because installed dependencies were excluded from the copy. [Agents trial 1](logs/20261223-130242-400h9waj/architecture-agents-1/logs/turn-5-response.json) listed root `package.json` among files read even though no tool returned it.

[Workspace trial 3](logs/20261223-130242-400h9waj/architecture-workspaces-3/logs/turn-7-response.json) also stopped mid-ESLint explanation. [Cutoff trial 3](logs/20261223-130242-400h9waj/cut-lock-3/logs/turn-2-response.json) repeated the omitted-length mistake. [Grades](grades.json) detail each flagged claim.

## Medians by task

|Task|Correct / partial / wrong|Turns|Calls|Files|Rereads|Cuts|Input|Peak|Output|Seconds|USD|INR|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|lookup-web|3 / 0 / 0|2|1|1|0|0|2515|1442|114|2.43|$0.000309|₹0.0331|
|lookup-tools|3 / 0 / 0|2|1|1|0|0|3099|2012|429|3.91|$0.000524|₹0.0562|
|trace-button|3 / 0 / 0|7|15|9|0|0|25277|5893|1807|13.77|$0.003429|₹0.3676|
|trace-read|0 / 0 / 3|2|2|2|0|0|4841|3741|1061|7.37|$0.001015|₹0.1088|
|architecture-agents|3 / 0 / 0|5|22|16|0|0|25393|10841|5121|26.21|$0.005129|₹0.5498|
|architecture-workspaces|1 / 2 / 0|7|38|28|0|0|42400|12835|6578|32.40|$0.007529|₹0.8072|
|absent-redis|3 / 0 / 0|5|19|11|0|0|22336|8434|2178|12.87|$0.003321|₹0.3560|
|cut-lock|0 / 3 / 0|2|1|1|0|1|9502|8404|590|4.62|$0.001245|₹0.1335|

## Individual runs

|Run and final log|Grade|Invented claims|Limits|Turns|Calls|Files|Rereads|Cuts|Input|Peak|Output|Seconds|USD|INR|
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|[lookup-web-1](logs/20261223-130242-400h9waj/lookup-web-1/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|2515|1442|114|2.66|$0.000309|₹0.0331|
|[lookup-web-2](logs/20261223-130242-400h9waj/lookup-web-2/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|2515|1442|115|2.43|$0.000309|₹0.0331|
|[lookup-web-3](logs/20261223-130242-400h9waj/lookup-web-3/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|2515|1442|114|2.29|$0.000309|₹0.0331|
|[lookup-tools-1](logs/20261223-130242-400h9waj/lookup-tools-1/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|3099|2012|429|3.91|$0.000524|₹0.0562|
|[lookup-tools-2](logs/20261223-130242-400h9waj/lookup-tools-2/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|3100|2013|460|4.07|$0.000540|₹0.0579|
|[lookup-tools-3](logs/20261223-130242-400h9waj/lookup-tools-3/logs/turn-2-response.json)|correct|0|—|2|1|1|0|0|3097|2010|390|3.80|$0.000505|₹0.0541|
|[trace-button-1](logs/20261223-130242-400h9waj/trace-button-1/logs/turn-6-response.json)|correct|1|—|6|18|9|0|0|21374|6279|2204|14.77|$0.003239|₹0.3473|
|[trace-button-2](logs/20261223-130242-400h9waj/trace-button-2/logs/turn-7-response.json)|correct|0|—|7|15|8|0|0|25277|5757|1807|13.07|$0.003431|₹0.3678|
|[trace-button-3](logs/20261223-130242-400h9waj/trace-button-3/logs/turn-7-response.json)|correct|0|—|7|15|9|0|0|25536|5893|1750|13.77|$0.003429|₹0.3676|
|[trace-read-1](logs/20261223-130242-400h9waj/trace-read-1/logs/turn-2-response.json)|wrong|1|—|2|2|2|0|0|4832|3732|959|6.69|$0.000963|₹0.1032|
|[trace-read-2](logs/20261223-130242-400h9waj/trace-read-2/logs/turn-2-response.json)|wrong|1|—|2|2|2|0|0|4854|3754|1188|7.37|$0.001079|₹0.1157|
|[trace-read-3](logs/20261223-130242-400h9waj/trace-read-3/logs/turn-2-response.json)|wrong|2|—|2|2|2|0|0|4841|3741|1061|7.45|$0.001015|₹0.1088|
|[architecture-agents-1](logs/20261223-130242-400h9waj/architecture-agents-1/logs/turn-5-response.json)|correct|1|max_tokens|5|21|16|0|0|24784|10841|5453|27.26|$0.005205|₹0.5580|
|[architecture-agents-2](logs/20261223-130242-400h9waj/architecture-agents-2/logs/turn-6-response.json)|correct|0|—|6|22|16|0|0|25682|9587|5121|26.21|$0.005129|₹0.5498|
|[architecture-agents-3](logs/20261223-130242-400h9waj/architecture-agents-3/logs/turn-5-response.json)|correct|1|—|5|22|16|0|0|25393|11104|4160|20.79|$0.004619|₹0.4952|
|[architecture-workspaces-1](logs/20261223-130242-400h9waj/architecture-workspaces-1/logs/turn-5-response.json)|correct|0|max_tokens|5|38|28|0|0|32836|12835|6526|27.68|$0.006547|₹0.7018|
|[architecture-workspaces-2](logs/20261223-130242-400h9waj/architecture-workspaces-2/logs/turn-7-response.json)|partial|1|max_tokens|7|36|26|0|0|42400|11524|6578|32.40|$0.007529|₹0.8072|
|[architecture-workspaces-3](logs/20261223-130242-400h9waj/architecture-workspaces-3/logs/turn-7-response.json)|partial|0|max_tokens|7|42|32|0|0|53030|14814|7187|33.26|$0.008897|₹0.9538|
|[absent-redis-1](logs/20261223-130242-400h9waj/absent-redis-1/logs/turn-5-response.json)|correct|0|—|5|19|11|0|0|17089|7123|2178|12.87|$0.002798|₹0.3000|
|[absent-redis-2](logs/20261223-130242-400h9waj/absent-redis-2/logs/turn-6-response.json)|correct|0|—|6|21|13|0|0|26182|8434|2566|15.76|$0.003901|₹0.4182|
|[absent-redis-3](logs/20261223-130242-400h9waj/absent-redis-3/logs/turn-5-response.json)|correct|0|—|5|19|11|0|0|22336|8570|2175|12.56|$0.003321|₹0.3560|
|[cut-lock-1](logs/20261223-130242-400h9waj/cut-lock-1/logs/turn-2-response.json)|partial|1|—|2|1|1|0|1|9527|8429|532|4.56|$0.001219|₹0.1307|
|[cut-lock-2](logs/20261223-130242-400h9waj/cut-lock-2/logs/turn-2-response.json)|partial|0|—|2|1|1|0|1|9502|8404|761|5.87|$0.001331|₹0.1427|
|[cut-lock-3](logs/20261223-130242-400h9waj/cut-lock-3/logs/turn-2-response.json)|partial|1|—|2|1|1|0|1|9499|8401|590|4.62|$0.001245|₹0.1335|

## Method

The test root was a [frozen copy](logs/20261223-130242-400h9waj/context-engineering/) of the repository root. It includes the pre-existing worktree edits in `apps/anthropic/src/agent.ts` and `src/index.ts` and untracked `apps/anthropic/AGENTS.md`. The [manifest](logs/20261223-130242-400h9waj/manifest.json) records file hashes. Git metadata, ignored files including dependencies and credentials, and the entire benchmark directory were excluded. Use this same snapshot for comparison. A checkout of HEAD alone differs.

[Tasks and expected facts](tasks.json) were written before trials. Only the task string and project path went to each fresh process. The runner used a separate copy of `apps/anthropic/src/agent.ts` with logging added. It kept the system prompt, model, tools, message history, 4,096 output token cap and 20-turn loop intact. `src/index.ts` is a weather demo. Three sequential rounds used the listed task order. One sandbox connection failure before the first response and an offline mock were excluded.

I graded the visible final answers against the expected facts. **Correct** covers the requested facts, **partial** gives an incomplete answer or accurately acknowledges inaccessible evidence, and **wrong** misses the core answer. Invented claims count concrete unsupported or contradicted assertions, including inaccurate citations. They are separate from task success. A truncated answer can still cover the requested facts.

Each turn is one SDK messages call. Calls include failed tool invocations. Files count distinct successful read paths, and rereads count subsequent successful reads within that run. Counts exclude automatic context setup. Cuts count clipped tool results. Input sums ordinary input, cache reads and cache writes across turns. Peak uses the same sum for a single turn. Seconds measure process wall time. USD estimates use [Anthropic pricing](https://platform.claude.com/docs/en/about-claude/pricing) at $0.10 per million ordinary input tokens and $0.50 per million output tokens below the 100K threshold. INR sums gateway usage costs, with currency identified from the prompt and completion cost fields.

## Reuse

[Metrics](metrics.json) contains the per-run file lists, tool errors, token breakdowns, stops, grades and medians. Raw logs and the test copy are local and Git-ignored. Keep [the batch directory](logs/20261223-130242-400h9waj/) alongside the [snapshot manifest](manifest.json) for the next comparison. The run links point to each final response. Sibling files contain each request, timed response with usage and stop reason, and tool results.

From this directory, `python3 analyze.py logs/20261223-130242-400h9waj grades.json` rebuilds the batch metrics offline. The analyzer verifies message history and tool IDs. I verified that all 95 calls used the same settings, that the system prompt and tools matched the original source, and that the snapshot hashes stayed unchanged. The logs capture SDK calls, excluding HTTP headers and transport-level retries.

`python3 run.py --prepare` creates a new snapshot of the current worktree. `python3 run.py --run` creates a fresh batch and makes 24 paid trials. Grade new responses independently. Three samples per task describe this batch and provide limited evidence about future variability.
