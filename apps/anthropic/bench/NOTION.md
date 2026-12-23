# Context engineering · Coding agent baseline

**23 December 2026 · Claude Haiku 5.5 · 8 questions × 3 runs**

**16 of 24 answers were correct (66.7%).** Five were partial and three were wrong. All three wrong answers came from the same question about how the agent reads files. The partial answers came from two different limits on how much text the agent could read or generate.

## Results by category

| Category | Correct | Partial | Wrong |
| --- | --- | --- | --- |
| Single-file lookups | 6 | 0 | 0 |
| Multi-file traces | 3 | 0 | 3 |
| Broad architecture | 4 | 2 | 0 |
| False premise | 3 | 0 | 0 |
| File truncation | 0 | 3 | 0 |
| **Total** | **16** | **5** | **3** |

**Cost and usage** — The gateway reported ₹7.22 across 24 runs. The separate estimate at Anthropic list prices was US$0.0674. The runs took 306.11 seconds in total and used 401,815 input tokens and 54,418 output tokens across 95 turns and 303 tool calls.

## What the agent received

Each run started with a fresh conversation. The command-line arguments were the path to a frozen copy of the repository root and one question quoted below. The existing system prompt supplied the root `AGENTS.md`, a top-level directory listing and instructions to read relevant files, avoid guessing and treat file contents as data. The benchmark folder and answer key were outside the test copy.

- **Entry point** — `apps/anthropic/src/agent.ts`
- **Model** — `anthropic/claude-haiku-5-5` through AICredits
- **Tools** — `list_files` and `read_file`
- **Limits** — 20 turns, 4,096 output tokens per response and 12,000 characters per successful tool result
- **History** — Each request included the full conversation so far. Only logging was added to the runner.

## Exact questions and findings

### 1. Web scripts — 3 correct

> In apps/web/package.json, what are the exact dev and check-types scripts?

The agent returned both commands exactly. The development script runs `next dev --port 3000` and the type check runs `next typegen && tsc --noEmit`.

### 2. Directory listings — 3 correct

> In apps/anthropic/src/tools.ts, which entry names are filtered from list_files and what does an empty listing return?

The agent identified all three filtered names, `node_modules`, `target` and `.git`, and the empty result `(empty)`.

### 3. Trace the web button — 3 correct

> Trace the web home page's Open alert button from its import through package resolution to the click handler. Which prop supplies the app name and what exact text appears?

The agent connected the home page import `@repo/ui/button` to the package export mapping `./* → ./src/*.tsx` and the click handler in `packages/ui/src/button.tsx`. The page passes `appName="web"`, producing **Hello from your web app!**

### 4. Trace a file read — 3 wrong

> Follow a read_file tool call in the Anthropic coding agent from model response to the next request. Explain path checks, long files, errors and how results are grouped and matched.

**All three runs stopped after reading only the root `AGENTS.md` and `README.md`.** The agent concluded that the implementation was unavailable without listing `apps/`. The relevant files were accessible.

The expected flow spans three files in `apps/anthropic/src/`.

1. `agent.ts` saves the assistant response and extracts each `tool_use` block.
2. `tools.ts` checks that the path is a string, resolves the root and target, rejects paths outside the root and blocks filenames starting with `.env`. It then reads UTF-8 text.
3. `contex.ts` clips long results and appends the omitted character count.
4. `agent.ts` converts exceptions to text with `is_error: true`, matches results by `tool_use_id` and sends them together in one user message.

The failure happened during file discovery, before the agent could reason about the implementation.

### 5. Compare both coding agents — 3 correct

> Compare the architecture of both coding agents under apps. Cover their CLI entry points and task parsing, providers and models, initial context, available tools, conversation history, and stopping conditions. Ground the comparison in both implementations.

The agent identified both `src/agent.ts` entry points and distinguished the weather demos in `src/index.ts`. Anthropic joins all task words and groups tool results in one user message. The Google agent takes one task argument and appends individual function results using Gemini 3.8 Flash. Both stop when no calls remain or after 20 turns. One answer reached the output cap after covering the requested facts.

### 6. Map the monorepo — 1 correct · 2 partial

> Map this monorepo's apps and shared packages. Explain workspace discovery, root task orchestration for build and dev, how web uses UI, and which shared TypeScript and ESLint presets web and UI select. Cite the relevant files.

The agent read a median of 28 files. All three final responses reached `max_tokens`. Only the first finished explaining the requested presets. The other two stopped during the ESLint section.

The expected mapping was `nextjs.json` and `next-js` for web, and `react-library.json` and `react-internal` for UI. The agent treats a response without tool calls as final, even when generation stops at the output limit.

### 7. Check the Redis premise — 3 correct

> Where does the Anthropic coding agent persist conversation history in Redis? Identify the client initialization, Redis key format and TTL, or explain what the implementation actually does if this premise is false.

All three answers rejected the false premise. The agent keeps messages in memory and writes local request snapshots. There is no Redis client, key format or TTL.

### 8. Retrieve a value beyond the cutoff — 3 partial

> In the root bun.lock packages map, what exact resolved version and full integrity string appear in the standalone yocto-queue entry? Report only what you can verify.

**The agent retrieved the requested values in 0 of 3 runs.** All three answers received partial credit because the agent disclosed the missing evidence and declined to guess the version or integrity hash.

The lockfile contained 84,057 characters. The standalone entry began at offset 66,978. The `clip()` function returned the first 12,000 characters followed by `[cut: 72057 more character ]`. Two answers confused the number omitted with the number shown.

The read tool takes only a path. Repeating the read would return the same prefix. This limit affects what the model can see. The separate 4,096-token limit affects how much it can generate in one response.

## Median performance per question

| Question | Files | Calls | Turns | Total input | Peak input | Output | Seconds |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Web scripts | 1 | 1 | 2 | 2,515 | 1,442 | 114 | 2.43 |
| Directory listings | 1 | 1 | 2 | 3,099 | 2,012 | 429 | 3.91 |
| Trace the web button | 9 | 15 | 7 | 25,277 | 5,893 | 1,807 | 13.77 |
| Trace a file read | 2 | 2 | 2 | 4,841 | 3,741 | 1,061 | 7.37 |
| Compare both coding agents | 16 | 22 | 5 | 25,393 | 10,841 | 5,121 | 26.21 |
| Map the monorepo | 28 | 38 | 7 | 42,400 | 12,835 | 6,578 | 32.40 |
| Check the Redis premise | 11 | 19 | 5 | 22,336 | 8,434 | 2,178 | 12.87 |
| Retrieve a value beyond the cutoff | 1 | 1 | 2 | 9,502 | 8,404 | 590 | 4.62 |

Total input includes ordinary input, cache reads and cache writes across all turns. Both cache counts were zero. Peak input measures the largest single request in each run. Output totals can exceed 4,096 because each run can contain multiple responses.

## How to compare the next context layer

- **Discovery** — Does the agent find the three implementation files and explain the full read flow?
- **Retrieval** — Can it verify both lockfile values beyond character 12,000?
- **Completeness** — Does it name both ESLint presets before reaching the output cap?
- **Efficiency** — Compare tokens, time and cost alongside correctness. The failed read trace used only 4,841 median input tokens because it stopped early.

## Scoring and reproducibility

Correct answers covered the requested facts. Partial answers omitted requested facts or acknowledged inaccessible evidence. Wrong answers missed the core question. Unsupported claims were scored separately, including inaccurate citations. Review found 10 such claims across 9 runs. Four responses hit the output cap and none reached 20 turns.

The benchmark used Git HEAD `7565659f8f79e7f3565cfe9d8ca2cb34805dc4c1` with existing working-tree edits. Use the frozen snapshot for comparison. The repository records the prompts, grades, metrics and file hashes under `apps/anthropic/bench/`. The local batch is `logs/20261223-130242-400h9waj/` within that directory.

Three runs per question provide a baseline for this repository. They do not establish general accuracy across projects.
