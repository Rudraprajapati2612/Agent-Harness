# Orbit

**A terminal coding agent and a harness built from scratch to study how agents work across long, tool-heavy tasks.**

Orbit explores repositories, traces code across files and can propose changes for approval. A Rust terminal client drives a TypeScript runtime that decides what evidence to send to the model, how much room to leave for an answer, which tools can run together and how to recover when a request runs out of space.

The engineering question behind Orbit is simple. **Can an agent retain enough evidence to finish a task without paying to send every observation on every step?** Orbit records request-level usage and tool activity so you can investigate that question alongside answer quality.

[Get started](#getting-started) · [Architecture](#system-architecture) · [Context engineering](#context-engineering) · [Evaluation](#performance-and-evaluation) · [Engineering docs](#engineering-documentation)

## Why Orbit?

A file read can be cheap locally and expensive over a whole conversation. If the model sees the same file on ten successive requests, the input accumulates even when the file never changes. Cached tokens still occupy context space. Removing the file too early can force another read or leave a claim without supporting evidence.

Orbit separates the records of what happened from the messages sent next. It keeps versioned observations, pages large results, reuses stable prompt prefixes and rebuilds shorter histories under pressure. It also treats a full input window and a truncated answer as separate problems. The first calls for selecting evidence. The second may need another generation with the tools disabled.

These decisions have measurable trade-offs. In one [paired experiment](#output-recovery), more answers finished, but each attempt took longer and cost more.

## Getting started

Use a Unix-like environment with current stable Rust and Cargo (edition 2024), Bun 1.4.5, Node.js 24 or later as declared by the workspace, Git and ripgrep (`rg`). Start at the repository root.

```sh
bun install
bun run orbit:demo
```

The demo uses local fixtures and needs no credentials. Exit with Ctrl+D. To build the release client and check its connection to the Bun harness offline, run

```sh
bun run orbit:build
AGENT_WEB=0 ./apps/orbit-tui/target/release/orbit doctor
```

### Connect a model

The interactive client uses Anthropic Messages through **AI Credits** at `https://api.aicredits.in`. The [configured model](apps/anthropic/src/ContextManager/config.ts) is `anthropic/claude-haiku-5.5`. Login accepts an AI Credits key through a hidden prompt. An exported `AICREDITS_API_KEY` takes precedence over the saved key.

```sh
./apps/orbit-tui/target/release/orbit auth login
./apps/orbit-tui/target/release/orbit auth status
bun run orbit
```

Login stores the key in plaintext in `$XDG_CONFIG_HOME/orbit/.env` (default `~/.config/orbit/.env`). Use `auth logout` to remove the saved key. The debug client can also read the harness's development environment file. Status checks configuration only. With web enabled, `doctor` also probes GitHub's rate limit.

**Live prompts can incur charges and send project data to the provider**, including repository instructions, file excerpts and previous dialogue. Read mode limits local actions. It still allows model requests and can use public web tools.

### Use Orbit from another checkout

On Unix, link the release executable into a directory on your path. Keep this checkout and its installed Bun dependencies available. The executable resolves the harness relative to its real location and uses the launch directory as the workspace.

```sh
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/apps/orbit-tui/target/release/orbit" "$HOME/.local/bin/orbit"
export PATH="$HOME/.local/bin:$PATH"
orbit --version
```

Run `orbit` in the project you want to inspect. For a copied executable, set `ORBIT_HARNESS` to the absolute path of the trusted `apps/anthropic/src/orbit.ts` entry point.

### Try a task

- “Map this repository's entry points and explain which workspaces depend on each other.”
- “Trace authentication from the HTTP handler to the database. Cite the files and line ranges you verified.”
- “Find likely allocations and buffer copies in the request parser. Separate measured costs from hypotheses.”
- “Trace how Orbit handles a batch of tool results that exceeds the remaining context budget.”

For a single read-only task without the TUI, export `AICREDITS_API_KEY` and run the following from the repository root. This is a **paid** path. The standalone runner writes session diagnostics under `apps/anthropic/logs/` and enables web tools only with `AGENT_WEB=1`.

```sh
(cd apps/anthropic && bun run agent ../.. "Explain how read_file handles long lines")
```

## Tools and permissions

| Capability | Behavior in the terminal client |
|---|---|
| Explore | `list_files`, `search_files` and `search_content` inspect the workspace. Content search covers indexed text. |
| Read | `read_file` returns numbered lines by default, supports UTF-16 offsets for long lines and extracts text from documents including PDF and DOCX. |
| Remember | Local tasks can read and update notes, record progress and recover evidence or pending results by ID. |
| Fetch | `web_fetch` reads public URLs and GitHub resources. `GITHUB_TOKEN` is optional. `AGENT_WEB=0` disables both web tools. |
| Search the web | `web_search` requires `FIRECRAWL_API_KEY`. External-only prompts use a web-focused tool set. Web requests during local work require approval. |
| Write | Agent mode adds `write_file` for approved UTF-8 file creation or replacement in existing workspace directories. It rechecks the original snapshot after approval. |
| Run commands | Agent mode adds `run_command`. A direct input such as `!pwd` goes through approval without calling the model. |

Start in Agent mode with `ORBIT_TOOLS=1 bun run orbit`. Shift+Tab then switches between Agent and Read. Review operations before allowing them once or for the session. You can deny a request or ask for an explanation.

**Shell commands run through `/bin/sh -c` with your account's privileges.** They can reach the network and files outside the workspace. Approval provides no OS isolation. Session grants can authorize a repeated command even if a script it invokes has changed. Cancellation cannot roll back a completed write.

## Terminal interface

The Rust client streams response text, groups tool events, renders Markdown and tables, and provides a viewer for supported diagrams with source fallback. Its multiline editor supports paste, scrolling and file mentions. A mention inserts a path. The agent still needs to read the file.

| Control | Action |
|---|---|
| Enter / Tab / Esc | Submit a normal draft, expand activity or cancel an active request from the main view |
| `/stats` or `/trace` | Inspect context growth, request and tool activity, cache usage, timing and cost when rates are configured |
| `/memory` / `/resume` | Inspect notes or reopen a saved workspace session |
| `/diff` | Review the latest approved write per file in this process. Shell changes are outside this view. |
| `/clear` / `/help` | Clear the visible conversation or show shortcuts |

See the [captured terminal buffers](apps/orbit-tui/SNAPSHOTS.md) for conversation, diagram, analytics and trace views. These are deterministic Ratatui test captures. Explore them interactively with the release binary.

```sh
./apps/orbit-tui/target/release/orbit --demo --scenario analytics
```

## System architecture

```mermaid
flowchart TD
    UI["Rust terminal client"] <-->|JSON Lines| Bridge["Bun adapter · orbit.ts"]
    Bridge <--> Store["Workspace session store"]
    Bridge --> Loop["runAgent · AgentState"]
    Loop <--> Context["ContextManager · History"]
    Context <--> Evidence["Repository index, pages and evidence"]
    Loop -->|Prepared request| Send["Streaming adapter · orbit.ts"]
    Send <-->|Messages API| Model["AI Credits"]
    Send -->|Response and usage| Loop
    Loop --> Scheduler["Scheduler and tool executor"]
    Scheduler --> Registry["Task tool registry"]
    Registry --> Reads["Workspace reads, notes and recovery"]
    Registry --> Actions["Web and optional actions"]
    Actions -->|When approval is required| Bridge
    Context --> Trace["Request diagnostics"]
    Trace --> Store
```

- **Client and adapter** exchange versioned events over standard input and output. The adapter owns routing, credentials, permission decisions, streaming and persistence.
- **Agent loop** tracks model stops, raw exchanges, tool results and usage. Its policy chooses investigation, synthesis or continuation.
- **Context manager** builds the provider-facing transcript. The repository index suggests navigation targets. The evidence store tracks sources, versions and recoverable observations.
- **Tool executor** resolves registered tools, validates inputs and returns results linked to call IDs. The adapter emits progress and handles approval prompts.
- **Session store** saves visible dialogue, notes, usage and separate diagnostics. Request traces expose estimates, selection decisions and recovery events.

### Agent execution lifecycle

```mermaid
sequenceDiagram
    participant T as Terminal
    participant B as Bun adapter
    participant A as Agent loop
    participant C as Context manager
    participant P as AI Credits
    participant X as Tool executor
    T->>B: Submit task
    B->>C: Initialize tools, state and local context
    B->>A: Start run
    loop Up to 20 model sends
        A->>C: Prepare request and allocate output
        C-->>A: Fitted messages or budget stop
        A->>B: Send if within limits
        B->>P: Check count when needed, then stream Messages
        P-->>B: Content blocks, usage and stop reason
        B-->>T: Text deltas and metrics
        B-->>A: Completed response
        alt Valid tool calls allowed
            A->>X: Schedule calls and request approvals as needed
            X-->>A: Results in call order
            A->>C: Record evidence and prepare next batch
        else Output cutoff with allowance left
            A->>C: Prepare a tool-free continuation
        else Final answer or terminal stop
            A-->>B: Return output and reason
        end
    end
    B-->>T: Update session and report outcome
```

For local work, initialization reads workspace rules, refreshes repository hints and restores selected dialogue. Only one submission runs at a time. Independent reads and searches run in groups of up to four by default. Web requests, actions and memory updates run serially. A failed tool can return an error for the next model step. Invalid or reused call IDs stop execution before dispatch.

The configured route uses provider-default thinking during investigation and requests disabled thinking for synthesis and continuation. The loop can request synthesis when progress, source coverage or repeated reads suggest the investigation should end. Provisional synthesis can return to tools if evidence is missing. Final synthesis disables tools. Cancellation, API errors, timeouts, exhausted budgets and the turn limit can all end a task early. The SDK has automatic retries disabled.

## Context engineering

### Budget the complete request

The [configuration](apps/anthropic/src/ContextManager/config.ts) defaults to a fixed **32,000-token window**. Schemas, system instructions, dialogue, tool exchanges, signed blocks and recovery text all consume input space.

```text
input allowance = window − output reserve − safety margin
                = 32,000 − 4,096 − 1,024 = 26,880
soft watermark  = floor(0.90 × 26,880) = 24,192
output ceiling  = min(configured maximum, reserve + max(0, allowance − estimated input))
```

Fixed mode reserves the entire output maximum. Adaptive mode defaults the margin to `ceil(window / 32)` and reserves the smaller of the output maximum and `ceil(window / 8)`. It can spend unused input space on generation. The policy targets 2,048 tokens for explicitly short replies and 4,096 for simple work, adjusts for prior output and can use the ceiling for complex work, synthesis or continuation. Session limits can reduce these allocations.

Adaptive mode (`ORBIT_BUDGET_MODE=adaptive`) requires `ORBIT_VERIFIED_WINDOW`, `ORBIT_VERIFIED_OUTPUT` and an exact `ORBIT_VERIFIED_ROUTE` matching the configured gateway followed by `/v1/messages#` and the model ID. These are operator-confirmed limits. Orbit does not discover them automatically. A provider catalog entry alone cannot establish the deployed ceiling.

### Estimate locally, check near the limit

Orbit starts with `ceil(UTF-8 bytes of serialized JSON / 3)`. Its calibrated estimate is `ceil(728 + factor × raw)`, initially using **1.111**. After three observations, the estimator blends that prior with the 65th-percentile position of up to 24 recent ratios, clamped to 0.85–1.6. This adapts to the task's mix of source, prose and protocol overhead.

At **80% of the input allowance** or higher, the SDK path attempts a provider token count with a five-second timeout. If counting fails, Orbit falls back to local estimates. An over-limit count blocks generation. The streaming adapter also checks the adapted, redacted request and refuses changes that would alter a signed assistant exchange.

### Select and recover evidence

1. **Start with hints.** The index suggests files and dependencies. Reads establish evidence. Ranking favors linked findings (+70), task matches (+40 by default), source locations, recent observations and relevant verification failures. Large payloads incur a logarithmic penalty capped at 18 points.
2. **Preserve the sent prefix.** Normal iterations append a complete assistant/tool-result pair. Versioned page reuse avoids redundant filesystem work. Duplicate pointers and overlapping line ranges can reduce repeated payloads. Changed sources require fresh reads.
3. **Share space across a batch.** Large results receive bounded excerpts and continuation offsets. `read_pending_work` lists outstanding work, `read_evidence` checks stored sources, and `read_tool_output` pages captured results without repeating an action. Command previews prioritize errors and suppress repetitive progress.
4. **Checkpoint under pressure.** If minimum result representations cannot fit below the watermark, or the repeated-read counter reaches two, the manager can rebuild history. It carries forward the task, progress, ranked excerpts and open cursors. The fresh exchange gets up to 45% of input space and older valid pairs a separate allowance of up to 22%, subject to remaining room. The default limit is three resets per task.
5. **Fit or stop.** An oversized prefix, or continued watermark pressure after the reset limit, invokes the final fitting pass. It drops optional context first, then masks low-ranked, recoverable results of at least 512 characters. Masking skips the latest batch, errors and note-linked results. Compaction can drop whole older pairs, preserving the first task, latest pair and groups with opaque assistant blocks. Remaining space can hold short evidence references. If the minimum request still cannot fit, Orbit reports `context_budget`.

A checkpoint is assembled from recorded data without another summarization call. Masking hides an observation in the outgoing copy. Compaction removes a whole exchange from that copy. Neither operation establishes that the model retained every fact.

### Recover a truncated answer

On `max_tokens`, the loop can reuse the last valid request with tools disabled, progress IDs, formatting state and up to 12,000 trailing characters of visible text. It shrinks that tail to fit and trims exact overlap when joining the reply. Partial tool calls never run. The default is one continuation within the 20-send limit. Empty progress, another cutoff at the cap or a failed resume can leave an incomplete answer.

### Memory, caching and accounting

- **Within a task**, raw exchanges, progress, captures and the fitted history have separate lifetimes. A local session can reuse validated pages across submissions.
- **Across submissions**, Orbit selects related dialogue, prioritizes the latest exchange and explicit constraints, and restores up to five recent notes. Visible partial answers from output or context limits can carry an incomplete marker and source references for rechecking.
- **On disk**, the TUI stores sessions under `~/.local/state/orbit/<workspace-hash>/`, with request traces in a diagnostics subdirectory. Resume rebuilds evidence state. Raw tool captures, approvals and diff snapshots are unavailable after resume.
- **At the provider**, ephemeral cache markers cover the stable system and task blocks plus up to two recent result boundaries. Under pressure, Orbit can drop the two rolling markers. Changes to schemas, thinking mode or history can reduce reuse.
- **In analytics**, total input equals ordinary input plus cache reads and cache creation. Cache read share equals reads divided by total input. Peak context uses a single request's input plus output. Session totals accumulate across requests. Reported thinking is already part of output.

### Runtime controls

| Environment variable | Effect |
|---|---|
| `AGENT_BUDGET`, `ORBIT_OUTPUT_TOKENS`, `ORBIT_SAFETY_MARGIN` | Override window, output ceiling and margin within configured limits |
| `ORBIT_CONTEXT_WATERMARK_PERCENT`, `ORBIT_MAX_CONTEXT_RESETS` | Default to 90 and 3 |
| `AGENT_CACHE=0` | Disable explicit prompt caching |
| `ORBIT_OUTPUT_CONTINUATION=0`, `ORBIT_CONTINUATIONS` | Disable automatic continuation or set its count, capped at 3 |
| `ORBIT_CONCURRENCY` | Independent local calls per batch, default 4 and maximum 8 |
| `ORBIT_HISTORY=0`, `ORBIT_CONTEXT_DIAGNOSTICS=0` | Disable TUI persistence or turn off detailed context diagnostics |
| `ORBIT_USD_PER_MTOK` | Four comma-separated USD prices per million tokens in ordinary input, output, cache read, cache creation order |
| `ORBIT_SESSION_TOKENS`, `ORBIT_SESSION_CENTS` | Limit estimated session usage. A monetary cap without configured rates blocks sending. |

## Engineering evolution

The versions below describe engineering milestones. V3 spans several changes, including the later sliding window and output continuation. The current column includes the revised V4 policy, which postdates the early V4 live trials.

| Dimension | V1 · `7565659` | V2 · through `68c6092` | V3 · P0, P1 and later work | Current Orbit |
|---|---|---|---|---|
| Context | Append messages | Rebuild from raw transcript | Rank evidence and append to a stable prefix | Fit the actual outgoing prefix, including checkpoints |
| Budget | 4,096 output cap | Byte estimate, input allowance and margin | Fixed or adaptive reserves | Calibrated estimate, provider count and phase-aware output |
| Memory | In-run messages | Notes and visible session history | Versioned evidence and incomplete answers | Progress, open cursors and selective dialogue replay |
| Masking and compaction | No fitting pass | Mask results and drop old pairs | Evidence references and sliding checkpoints | Prioritize fresh batches and skip stale pairs |
| Prompt caching | No explicit markers | Optional single boundary | Stable prefix markers | Rolling result boundaries |
| Recovery | Stop at limit | Local budget stop | Bounded resets and one continuation | Configurable continuation, session caps and final request checks |
| Tools | Sequential reads | Indexed retrieval, web and gated TUI actions | Targeted line reads and result paging | Concurrent independent reads, ordered results and serial actions |
| Interface | Console | Rust TUI and JSONL bridge | Context statistics and streaming recovery | Multiline editor, diagrams and request analytics |
| Evaluation | Graded read-only tasks | Controlled retrieval comparison and session audit | Offline replay and paired cutoff trials | Policy tests, calibration and early live probes |

A V2 audit found **77 duplicate reads** of unchanged ranges. In 71 cases the preceding copy had been masked. The same session lost its first answer after an output cutoff, leaving the follow-up without its reference. Those failures motivated separate evidence storage and incomplete-dialogue recovery. Later experiments exposed a different risk. Moving to synthesis too early can make a run look efficient while leaving callers and tests unread.

## Performance and evaluation

**There is no graded live result for the revised V4 policy.** The following measurements describe specific snapshots. Correctness, section completion and a normal provider stop are separate outcomes.

### Repository questions

Eight questions ran three times each against the frozen V1 project. The two V2 configurations ran in randomized order with fresh processes, no web or editing tools and explicit caching off. V1 is an archived reference. Only the 48 V2 attempts were contemporaneous.

| Metric across 24 attempts | V1 archive | V2 retrieval | V2 full |
|---|---:|---:|---:|
| Correct / partial / wrong | 16 / 5 / 3 | 21 / 3 / 0 | 22 / 2 / 0 |
| Strict accuracy | 66.67% | 87.50% | 91.67% |
| Requests / tool calls | 95 / 303 | 88 / 268 | 95 / 255 |
| Input tokens | 401,815 | 550,729 | 677,285 |
| Output tokens | 54,418 | 62,476 | 65,011 |
| Total tokens | 456,233 | 613,205 | 742,296 |
| Peak request input | 14,814 | 22,986 | 26,342 |
| Gateway charges | ₹7.2247 | ₹9.2662 | ₹10.7610 |
| Elapsed seconds | 306.11 | 321.82 | 337.93 |

V2 full scored **25 percentage points above the archive**, using 62.7% more tokens and 48.9% more money. Both V2 configurations recovered the read-path and lockfile evidence missed in V1. All five V2 partial answers hit the output limit. Neither notes nor compaction were exercised, so the one-answer difference between the V2 configurations cannot establish a memory benefit.

See the [baseline](apps/anthropic/bench/BASELINE.md), [grading and methods](apps/anthropic/bench/results/v2-20261227-144039-i1mzu6tg/METHODS.md) and [trial data](apps/anthropic/bench/results/v2-20261227-144039-i1mzu6tg/DATA.md).

### Output recovery

Three paired live trials compared two **V3-era** backends on the same six-section analysis of Orbit's web research code. Both used a frozen source snapshot at `0fd13f9`, local tools, caching, a 65,536-token window and an 8,192-token output ceiling. Times cover backend setup through the last model response. Values are means per attempt unless indicated.

| Metric | Before continuation | Recovery candidate | Change |
|---|---:|---:|---:|
| All sections delivered | 0/3 | 2/3 | +2 attempts |
| Strict citation success | 0/3 | 0/3 | Unchanged |
| Requests | 7.67 | 7.67 | Unchanged |
| Tool calls | 42.00 | 31.67 | −24.6% |
| Input tokens | 222,146 | 216,708 | −2.4% |
| Output tokens | 13,744 | 19,951 | +45.2% |
| Total tokens | 235,891 | 236,658 | +0.3% |
| Cache reads / writes | 128,606 / 23,671 | 105,581 / 18,784 | −17.9% / −20.6% |
| Pooled cache read share | 57.89% | 48.72% | −9.17 points |
| Elapsed seconds | 63.24 | 89.17 | +41.0% |
| Estimated charge | ₹1.778 | ₹2.221 | +24.9% |

Every run hit an output cutoff. One candidate run also recovered through a context reset. No run failed from context overflow. The candidate used fewer tools but spent more time generating answers. Changes use unrounded [run totals](docs/orbit-v4/runs.csv) and [request records](docs/orbit-v4/requests.csv). Costs use historical gateway rates.

**Early V4 experiment.** Three subsequent attempts delivered all sections without a cutoff, averaging 27.06 seconds and 54,526 input tokens. All three ended investigation prematurely and missed strict citation requirements. The revised policy checks for gaps in observed test files and requires stronger evidence before synthesis on long tasks. The early timing cannot establish a quality-equivalent speedup. See the [V4 report](docs/orbit-v4-harness-optimization.md).

### Diagnostics and offline replay

- **Calibration.** On the same 46 archived requests used to fit the estimator, mean absolute percentage error fell from 13.97% to 2.65%. This measures in-sample input estimation accuracy. It says nothing about billed token savings.
- **Budget stress.** In [nine historical replays](apps/anthropic/bench/V2-RESULTS.md) at 16,000 tokens, eight triggered pruning and five compaction, with zero budget stops. At 12,000 tokens, three stopped. Recorded responses cannot adapt to missing evidence.
- **Long-session audit.** A separate live V2 session consumed 614,947 input and 28,916 output tokens over 32 requests and 133 tool calls. Across both questions, 21 request builds masked results and nine compacted 28 pairs. The first question began masking at request 9 and reached compaction at request 13. The [V3 implementation notes](docs/orbit-v3-p0-implementation.md) describe how the audit informed the recovery design.

### Real-world repository sessions

These observations come from local session records. They have no independent correctness grades or pinned harness revisions. The figures are session totals. Raw conversations remain private.

| Investigation | Requests / tools | Input / output | Peak context | Elapsed |
|---|---:|---:|---:|---:|
| Ferrum HTTP pipeline and potential bottlenecks | 5 / 14 | 58,746 / 7,913 | 26,163 of 65,536 | 38.05 s |
| HydraMarket authentication, deposits, matching and settlement across six prompts | 32 / 88 | 686,605 / 31,360 | 42,965 of 65,536 | 151.19 s |

The Ferrum review produced hypotheses without profiling the service. The HydraMarket conversation exercised follow-up context and source rechecks, recording 456,132 cache-read tokens and 217,192 cache-write tokens with zero resets. Its cumulative input was more than ten times the configured window, while its busiest request used about 65.6% of that window.

Other sessions covered architecture diagrams, public GitHub retrieval and document extraction. Some Orbit self-reviews saved incomplete answers. In read-only Ferrum sessions, proposed PATCH routing changes and parser tests could not be applied or run. Those sessions count as investigation, with implementation and verification still outstanding.

## Development and testing

The root uses Bun workspaces and Turborepo. The Rust client has dedicated Cargo scripts. The TypeScript harness runs directly under Bun.

```sh
# From the repository root, with dependencies installed
bun run orbit:test
(cd apps/anthropic && bun run typecheck)
(cd apps/anthropic && bun run test)
(cd apps/anthropic && bun run bench/v4-offline.ts)
```

Use a clean shell without budget overrides for default-configuration tests. The Bun suite includes mock streaming, subprocess, permission, document and context replay tests. Some tests write session logs. The offline benchmark needs Git history containing `0fd13f9` and `tar`. It checks indexing, simulated scheduling, estimator error and line-number overhead. It makes no model calls.

The [controlled evaluation guide](apps/anthropic/bench/controlled/README.md) describes the historical fixture, grading workflow and paid execution steps. Live benchmarks require credentials, archived inputs and a spending budget. Keep new runs separate from published records.

### Technology stack

| Area | Implementation |
|---|---|
| Harness | TypeScript, Bun, Anthropic SDK, Zod, dotenv |
| Retrieval | ripgrep, local repository index, Kreuzberg document extraction |
| Public web | Firecrawl search, HTTP and GitHub clients, ipaddr.js |
| Terminal | Rust, Ratatui, Crossterm, Tokio, Serde, pulldown-cmark and Unicode layout libraries |
| Evaluation and storage | Bun tests, Cargo tests, Python analysis, JSON sessions, JSON Lines events and CSV measurements |

### Repository structure

```text
apps/
  anthropic/
    src/
      orbit.ts          Interactive JSONL adapter
      orbit/            Sessions, credentials, web routing and approvals
      agent/            Execution loop, state and inference policy
      ContextManager/   Assembly, budgets, history, recovery and traces
      memory/           Evidence, page cache, notes and progress
      retrieval/        Workspace indexing and navigation
      tools/            Registry, scheduling, filesystem and web tools
    bench/              Task sets, replay drivers and graded results
  orbit-tui/            Rust client, demo fixtures and terminal tests
packages/
  eslint-config/        Shared lint configuration
  typescript-config/    Shared TypeScript presets
  ui/                   React components, separate from the terminal client
docs/                   Design reports and V4 measurement records
diagnostics/            Local audits and reproductions, ignored by Git
logs/                   Recorded session diagnostics
AGENTS.md               Repository agent instructions
CONTEXT_REPORT.md       Historical context review
package.json            Workspaces and Orbit scripts
bun.lock                JavaScript dependency lockfile
turbo.json              Workspace task configuration
```

## Current limitations

- The interactive provider route and model are fixed in source. Cache behavior, thinking controls and token counting depend on that route. Larger configured windows require separate verification.
- Retrieval and synthesis use heuristics. Undiscovered tests, overlooked callers and inaccurate line references remain possible. A completed response can still be wrong.
- A large task, signed history or minimum tool exchange can exhaust the window. Bounded continuation can still stop mid-answer or break formatting.
- Session history supports follow-ups, with no persistent cross-project knowledge index. Redaction is best effort. Treat transcripts and detailed CLI logs as sensitive.
- The write tool has path, file type and size restrictions. It has no dedicated rename or delete operation. Shell access requires trust in the command and the workspace.

## Roadmap

These proposed experiments follow from the recorded failures.

- Rerun the revised synthesis policy on frozen tasks and grade source coverage alongside completion, time and cost.
- Add regression cases for stale evidence, overlapping reads and repeated recovery across submissions.
- Measure estimator error on held-out repositories and isolate how thinking-mode changes affect prompt reuse.

## Engineering documentation

| Reference | What to look for |
|---|---|
| [Context review](CONTEXT_REPORT.md) · [Evolution walkthrough](docs/orbit-context-evolution.html) | V2 request growth, replay and the transition to V3 |
| [V3 phase 1](docs/orbit-v3-p0-implementation.md) · [V3 phase 2](docs/orbit-v3-p1-implementation.md) | Evidence lifetime, incomplete dialogue, selection and targeted reads |
| [V2 evaluation report](apps/anthropic/bench/results/v2-20261227-144039-i1mzu6tg/REPORT.md) · [Trajectories](apps/anthropic/bench/results/v2-20261227-144039-i1mzu6tg/trajectories/) | Grading, costs and request sequences |
| [V4 harness report](docs/orbit-v4-harness-optimization.md) · [Cache probe](docs/orbit-v4/cache.jsonl) | Policy changes, provider observations and experimental results |
| [Terminal guide](apps/orbit-tui/README.md) · [Interface changes](apps/orbit-tui/UPGRADE.md) | Installation, controls, rendering and terminal tests |

Historical reports preserve the settings of their experiments. For current defaults, see the [runtime configuration](apps/anthropic/src/ContextManager/config.ts) and [interactive entry point](apps/anthropic/src/orbit.ts).

**Author** · Rudra Prajapati
