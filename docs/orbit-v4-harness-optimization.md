# Orbit V4 harness engineering report

## Decision and scope

Orbit can control thinking on the selected AI Credits route. Rolling cache writes also work. The first V4 experiment finished all six sections three times with no output cutoff. It also ended investigation prematurely in every trial. **The 27.06 s mean describes an experimental policy with evidence gaps. It is unsuitable as a quality-equivalent speed claim.** I tightened the policy after reviewing those answers. The final policy has deterministic coverage. Its live comparison is pending.

The starting checkout was clean at `406944d177410137a3c776d384fb4801994fd8a1`. The baseline passed 105 Bun tests and 1,252 assertions outside the restricted environment. Six subprocess tests failed inside it. No Turborepo configuration or task changes were needed. The relevant predecessors were adaptive sizing at `2ace574`, sliding history at `0fd13f9` and continuation work at `eb217d0` and `7fecae8`. See the [P0](orbit-v3-p0-implementation.md) and [P1](orbit-v3-p1-implementation.md) design notes.

The December comparison labels its arms previous and current. Both are V3-era implementations. The V2 audit used a different session and workload. Its 614,947 input and 28,916 output tokens across 32 requests cannot stand in for a December V2 trial. No comparable V2 series exists here.

## Execution and decision points

Previously the loop asked for the configured ceiling regardless of the phase, ran tools sequentially, appended results to a fixed prefix, and stopped after one continuation. The Rust bridge discarded stderr and waited for a whole continuation before emitting text. V4 retains the SDK, registry, permission gate, session store and JSONL bridge.

```mermaid
flowchart LR
  A[Submit] --> B[Route and authorize tools]
  B --> C[Load dialogue and refresh index]
  C --> D[Assemble and validate]
  D --> E[Messages]
  E --> F{Stop reason}
  F -->|tool use| G[Ordered batches]
  G --> H[Versioned captures and progress]
  H --> D
  F -->|limit| I[Bounded resume]
  I --> D
  F -->|end| J[Persist visible dialogue]
```

### Reasoning, synthesis and continuation

The former History.record gate required a synthesizing progress update, two repeated read batches or the final iteration. A model could start composing its answer under the investigation policy with all thinking enabled. Agent policy now leaves planning, investigation, evidence interpretation and error diagnosis at the provider default. It disables thinking when composing or resuming on the probed route. Execution itself uses local tools. Output allocation considers task wording, evidence volume, previous output, phase, configured headroom and remaining session allowance. An explicitly concise answer can use 2,048 tokens, a simple task 4,096 and complex work the available ceiling. The existing maximum of 20 sends remains.

```mermaid
flowchart TD
  P[Plan] --> I[Investigate]
  I --> T[Execute and interpret results]
  T -->|failed, stale, pending or blocked| I
  T -->|supported completion| H[Final synthesis without tools]
  T -->|coverage or repetition| S[Provisional synthesis]
  S -->|specific tool request| I
  S -->|answer| E[End]
  H --> E
  T -->|last iteration| H
```

A provisional synthesis leaves tools available. Two returns disable further heuristic transitions. A final iteration still asks for the best supported answer with gaps. Completed progress with evidence can trigger synthesis early. The first experiment used three relevant files and at least three batches as a coverage proxy. That proxy missed unread tests and callers. The revised rule requires additional evidence of progress, a stall or pressure on long tasks. Test comparisons check contiguous line coverage per observed test file and version. The system prompt asks for callers, consumers and full workspace-relative citations. These rules cannot establish completeness autonomously. Undiscovered tests and model-initiated end turns remain possible.

```mermaid
flowchart LR
  A[Output cutoff] --> B[Last valid request]
  B --> C[Append visible tail and formatting state]
  C --> D[Validate and disable tools]
  D --> E[Stream and remove exact echoes]
  E -->|new text and another cutoff within cap| B
  E -->|end with new text| F[Complete]
  E -->|failure, no progress or cap| G[Incomplete]
```

The request keeps original requirements and delivered evidence. It adds completed and outstanding progress IDs, recent headings, fence parity, table and list indicators and up to 12,000 trailing characters. It shrinks the tail to fit. It never appends the interrupted assistant block to the outgoing history. Signed earlier exchanges stay intact. Empty or duplicated continuation output and provider failures remain incomplete. No automatic repair of malformed code or tables is claimed. Continuation defaults to one attempt and is configurable up to three. A partial tool call never runs.

### Provider verification and caching

[Probe observations](orbit-v4/provider.jsonl) contain counts and block kinds only. The catalog listed the exact model, Messages and a 1,000,000-token context, with no output maximum. A catalog value does not establish the deployed limit. The historical route accepted 8,192 output and 65,536 configured context. No stress test established the true ceilings. Production keeps conservative 32,000 and 4,096 defaults. Larger settings require matching route attestations.

| Probe | Measured behavior |
|---|---|
| Output limit | Four requested tokens stopped at four. The ordinary small request used 27. |
| Default and adaptive | Both spent 384 of 384 tokens on signed thinking for the complex synthetic question. Adaptive effect remains unverified. |
| Thinking disabled | Same complex question returned text, zero reported thinking and a cutoff at 384. All three experimental synthesis responses reported zero thinking. |
| Explicit 1,024 thinking budget | Accepted at 1,152 output, used 567 thinking and 571 output. It never reached the requested thinking ceiling, so enforcement is unknown. |
| Low and high effort | Both exhausted the complex probe on thinking. A simple high-effort sample used 26 thinking tokens. Samples cannot establish reliable control. |
| Token counting | Matched all six synthetic cache totals, including cache reads and writes. Observed 271–476 ms. Normal SDK paths use it above 80% of the input allowance with a five-second timeout and local fallback. |

```mermaid
flowchart LR
  A[Stable tools and system] --> B[Task]
  B --> C[Prior result boundary]
  C --> D[Latest result boundary]
  D --> E[Observe reads and writes]
  E -->|append| C
  E -->|checkpoint| B
```

History.append had pinned markers only at prefix lengths one and three. The new placement pass edits only cache metadata on copied user blocks. Two rolling slots follow the system and task. Pressure may suppress both optional slots. A [synthetic live sequence](orbit-v4/cache.jsonl) returned reads of 0, 6,760, 9,193, 11,624, 14,055 and 16,486. The last total was 18,919. Ordinary input plus reads plus writes exactly matched the count endpoint. Cache hits use reads divided by that total. Cache minimum length, lookback and expiry are gateway-managed and unverified. No TTL override is sent. Tool schemas, models and thinking-mode changes may invalidate prefixes. All three real synthesis requests lost most prior coverage. Switching thinking coincided with the loss. Its causal effect was not isolated.

### Budgeting, evidence and recovery

```mermaid
flowchart TD
  A[Validate source versions] --> B[Append whole pair]
  B --> C{Room for result cursors}
  C -->|yes| D[Share remaining space]
  C -->|no| E[Checkpoint and prioritize fresh batch]
  E --> F[Replay valid pairs and restore progress]
  D --> G[Measure assembled request]
  F --> G
  G -->|pressure| H[Rank, mask or compact whole exchanges]
  H --> I[Final envelope guard]
  G -->|fits| I
  I -->|fits| J[Send]
  I -->|too large| K[Report context budget failure]
```

The old UTF-8 JSON bytes divided by three missed protocol and tokenization costs. Least squares on the 46 archived request rows gave slope 1.110577 and intercept 727.614. The prior is rounded to 1.111 and 728. The task-local estimator tracks the last 24 bounded residual ratios, uses a regularized upper-middle quantile after three observations and records absolute error p95. Component estimates remain byte proxies. The fixed term includes aggregate overhead, since historical records lack independent schema and framing measurements. In-sample mean absolute percentage error fell from 13.97% to 2.65%. Live early-run error was 4.11%. The estimator is workload-dependent.

The manager measures schemas, system, messages and request options including signed blocks, checkpoints and recovery text. Streaming performs another guard after adapting and redacting the serialized envelope. Requested output is bounded by remaining room after calibrated input and margin. The manager may conservatively hold more than a small request uses. Session caps rely on available provider usage and estimates. A configured cost cap without prices prevents sending. Provider counts above the input allowance fail closed.

History formerly stopped at the first invalid pair, applied 22% even to new results and threw on a large post-reset append. Fresh exchanges now have up to 45% of the input allowance at reset, with a separate 22% for older history subject to the watermark. Older invalid pairs are skipped whole. Duplicate pointers are expanded from raw captures before independent replay. The checkpoint includes ranked excerpts, progress, open result cursors and instructions to list captures. The manager calls fitContext on the assembled prefix when it exceeds its allowance or remains under pressure after exhausting reset attempts. Non-idempotent captures use read_tool_output. File continuations use original source offsets. read_evidence validates versions. Invalid files require a new read. A minimum valid exchange can still exceed capacity. The context failure log and preserved partial dialogue are the fallback. No general guarantee against context exhaustion is made.

### Retrieval and scheduling

The old page cache already handled single-page containment. It serialized unrelated reads and reread whole files for extending ranges. It now serializes by path for line reads and retains at most eight decoded small files of at most 256 Ki UTF-16 units each, alongside bounded pages. Overlap suppression compares active line content and version before referencing an earlier call. Fresh requests bypass reuse. Larger files can still require a full decode. Numbering happens in presentation, batch cuts and restored excerpts. Hashes, cursor offsets, writes and raw captures use the original text. Exact citation checks validate a path and range against one captured page. They cannot prove that prose follows from the cited lines.

RepositoryIndex.create previously decoded all indexed text per turn. A three-workspace cache now reuses version-matched documents under the existing 3,000-file, 16 MiB and 1 MiB per-file limits. Refresh still scans ignored paths through ripgrep and checks metadata. Search refreshes and mutation barriers cover external changes, shell actions, renames, deletions and new files. Forced rebuild is available through the third create argument. Literal case folding, exact matching, extension and path filters preserve deterministic sorted results. Arbitrary user regexes remain unsupported.

The agent formerly awaited each call serially. Four local reads, searches or listings can run together by default, up to eight. Promise ordering preserves tool IDs. Unknown tools, approval gates, memory updates and mutations separate groups. Web operations stay serial because they can require authorization and share first-fetch state. Local read timeout stops the task before the next mutation. An OS read already in flight can finish afterward. Approved shell commands have a separate process-group timeout. Batch delivery still enforces aggregate space.

### Terminal and observability

```mermaid
sequenceDiagram
  participant T as Rust terminal
  participant H as Bun harness
  participant P as Provider
  T->>H: submit
  H-->>T: phase and upcoming usage
  H->>P: validated request
  P-->>H: visible delta
  H-->>T: delta on stable message ID
  H-->>T: actual usage and continuation attempt
  T->>H: optional cancel
  H-->>T: done, error or cancelled
```

The status row previously showed the last completed request during new work. It now displays upcoming input and reserved output while waiting. Stats retain previous actual input, cumulative usage and estimated remaining space. Tool rows retain precedence. Continuation elapsed time survives the switch from waiting to generating. The bridge drains stderr in fixed 4 KiB chunks and reports a classified error at disconnect without forwarding arbitrary text. JSONL remains on stdout. Detailed numerical traces go to the session diagnostics directory. Stderr classification can miss a phrase split across chunks. No raw stderr archive is kept. Interactive scroll, keyboard and clipboard logic are unchanged.

## Benchmark and validation

### Design

The [question](orbit-v4/prompt.txt), [46 historical requests](orbit-v4/requests.csv) and [six historical runs](orbit-v4/runs.csv) are copies from the local, Git-ignored December diagnostics. The archived source snapshot digests were d2961894b95599b79e1ac8343391300eb0e0fea1e8bd67341e135bc402085f71 and dbd9f7c99658ddfe9093d34f3635287bb1d97f5c2231896cb03411609a4325b4. The historical current arm was a frozen working tree. Its equivalence to today's starting commit is unverified.

The V4 harness ran Bun 1.4.5 with default sampling, streaming AI Credits Messages, `anthropic/claude-haiku-5.5`, local read-only tools, memory, caching, 65,536 context, 8,192 output and 90% watermark. All 53 target files under apps/anthropic/src from `0fd13f9` were byte-checked against Git before inference. Each trial used fresh agent state. V4 ran sequentially within one process with index reuse, while the historical arms ran concurrently in pairs. V4 first requests already read 3,195 cached tokens. Warmth, gateway load and model variability are uncontrolled. Timing includes agent setup through return, excludes the terminal, and includes standalone summary logging. The benchmark uses a custom streaming transport and local preflight. The production near-limit count call is outside that custom transport.

The first archive attempt ran from the app directory and produced an empty target. Three invalid runs used 98,153 input and 9,204 output tokens and approximately ₹0.71 combined. They are excluded below. The source trials used a 340,000 estimated token ceiling per trial after correcting the archive. Their combined input and output was 182,195 tokens. The current runner defaults to a tighter 260,000 cap for prospective trials. No change to the question or grading criteria was made.

### Per attempt

Costs use the historical INR rates per million tokens of 9.82016 ordinary input, 0.98202 cache read, 12.27520 write and 49.10081 output. These are comparative estimates. No account statement was inspected. A structurally complete answer has all six requested sections. Strict citation success requires exact paths and lines for every technical claim. Correctness uses source spot checks. End turn alone earns no quality credit.

| Arm | Six sections | Seconds | Requests / tools | Input | Ordinary | Write | Read | Output | Thinking | Cutoffs | INR |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Previous 1 | No |59.790|8 / 33|208847|69024|22119|117704|12744|7410|1|1.691|
| Previous 2 | No |64.128|7 / 44|220891|55135|27930|137826|13840|9291|1|1.699|
| Previous 3 | No |65.805|8 / 49|236701|85449|20963|130289|14649|7975|1|1.944|
| Current 1 | No |84.963|7 / 22|195090|67484|21813|105793|19520|14986|2|1.993|
| Current 2 | Yes |89.313|8 / 37|252418|115037|16750|120631|19724|11110|1|2.422|
| Current 3 | Yes |93.248|8 / 36|202615|94509|17788|90318|20608|12040|1|2.247|
| [Early V4 1](orbit-v4/early1.json) | Yes |26.556|4 / 15|51497|1392|38790|11315|6089|297|0|0.800|
| [Early V4 2](orbit-v4/early2.json) | Yes |27.013|4 / 17|52391|1431|36922|14038|6203|328|0|0.786|
| [Early V4 3](orbit-v4/early3.json) | Yes |27.608|4 / 20|59691|1420|44229|14042|6324|280|0|0.881|

### Means and pooled ratios

| Metric | Previous | Current | Early V4 | Early V4 change from current |
|---|---:|---:|---:|---:|
| Six sections |0/3|2/3|3/3|+1 attempt|
| Strict citation success |0/3|0/3|0/3|0|
| Mean seconds |63.24|89.17|27.06|−62.12 (−69.7%)|
| Median seconds |64.13|89.31|27.01|−62.30 (−69.8%)|
| Total input |222146|216708|54526|−162181 (−74.8%)|
| Ordinary input |69869|92343|1414|−90929 (−98.5%)|
| Cache creation |23671|18784|39980|+21197 (+112.9%)|
| Cache read |128606|105581|13132|−92449 (−87.6%)|
| Cache hit ratio |57.89%|48.72%|24.08%|−24.64 points|
| Output |13744|19951|6205|−13745 (−68.9%)|
| Thinking |8225|12712|302|−12410 (−97.6%)|
| Thinking / output |59.85%|63.72%|4.86%|−58.86 points|
| Estimated INR |1.778|2.221|0.822|−1.398 (−63.0%)|
| Requests |7.67|7.67|4|−3.67 (−47.8%)|
| Tools |42|31.67|17.33|−14.33 (−45.3%)|
| Duplicate reads |0|0|0|0|
| Resets |0|0.33|0|−0.33|
| Continuations |0|1|0|−1|
| Output cutoffs |1|1.33|0|−1.33|
| Mean absolute input error |13.75%|14.19%|4.11%|−10.08 points|
| Context overflow failures |0|0|0|0|

V4 time to first visible text was 864, 829 and 778 ms, including preliminary text. Historical values are unavailable. There is no reliable visible-token count because output also contains tool structures. Visible character counts are in the V4 traces. Three samples cannot support useful tail-latency or significance claims.

### Answer quality

The saved Markdown answers are untrusted model outputs. [Run 1](orbit-v4/early1.md) correctly located the web tool factory at web.ts line 93 and timeout helper at http.ts line 164. It did not trace the final dispatch at orbit.ts line 263 or the test starting at web.test.ts line 166. [Run 2](orbit-v4/early2.md) identified the redirect loop at http.ts lines 154–162 but missed the latter test pages and executor. [Run 3](orbit-v4/early3.md) correctly located classification in orbit/web.ts and explicitly missed the session wiring. The earlier current arm had a wrong approximate turn location and incomplete credentials work but identified several specific coverage gaps. The new answers improved structure and some references while regressing on investigation depth. No overall correctness gain has been established.

The conservative path and single-page range checker matched 1/79, 1/75 and 7/97 parsed references respectively. Most used abbreviated paths. A failed match alone does not imply that the referenced code is wrong. All three fail the strict rubric. Deterministic checks accepted both valid ranges and rejected the out-of-range and stale locations. The revised instructions require workspace-relative paths. Further live grading of that change is pending.

### Controlled local checks

Eleven repetitions on the frozen source yielded median index rebuild 15.83 ms and refresh 11.06 ms, a reduction of 4.77 ms or 30.1%. Eight independent 10 ms mock reads took 81.26 ms serially and 20.37 ms with four workers, a reduction of 60.89 ms or 74.9%. Median sampled process RSS deltas were 0 and 131,072 bytes, with maxima 393,216 and 573,440. These measurements include runtime noise. They do not isolate allocation or predict a real filesystem speedup. Numbering the entire TypeScript snapshot increased the raw JSON byte proxy from 108,182 to 122,444 tokens, +14,262 or 13.2%. This is an overhead estimate. It is unrelated to exact billed token counts.

Stage checks covered the 65 agent and context tests after the initial policy, 12 cache replay tests, 52 context tests after recovery, 28 P1 tests after numbering and 72 context and evidence tests after indexing. The final full suite passed 121 Bun tests with 1,397 assertions. Rust passed 35 tests with the existing manual performance test ignored. TypeScript, the separate benchmark type check, Rust formatting and Clippy passed. The app has no dedicated lint script.

## File map

All TypeScript paths below are relative to apps/anthropic/src unless otherwise indicated.

| Files | Responsibility and reason |
|---|---|
| agent/agent.ts, agent/state.ts | Send guards, timeout, bounded resumes, accounting, malformed call rejection, transitions and usage state |
| agent/policy.ts | Route capabilities, output and spend allocation, evidence decisions and Markdown resume state |
| ContextManager/config.ts, ContextManager/diagnostics.ts | Canonical defaults and override sources, numerical request, timing, cache, cost and recovery diagnostics |
| ContextManager/cache.ts, ContextManager/estimator.ts | Rolling markers and task-local calibrated input prediction |
| ContextManager/manager.ts, ContextManager/history.ts | Final request validation, source checks, append, checkpoint replay and transitions |
| ContextManager/budget.ts, ContextManager/batch.ts, ContextManager/recovery.ts | Rehydrate references before fitting, share result capacity and number partial or restored excerpts |
| memory/evidence.ts, memory/pages.ts | Line interval reuse and bounded decoded text reuse with version checks |
| retrieval/repository.ts, tools/filesystem/search.ts | Reuse documents and refresh scoped search with exact and case options |
| tools/core/executor.ts, tools/core/schedule.ts | Mutation invalidation and bounded ordered read batches |
| tools/core/format.ts, tools/filesystem/citations.ts | Separate numbered presentation from raw captures and validate source ranges |
| orbit.ts, orbit/actions.ts | Adapted streaming preflight, lifecycle events, echo suppression and post-approval shell timeout |
| orbit/session.ts, orbit/web.ts | Usage snapshots, latest dialogue, failure file naming and consistent tool configuration |
| agent/v4.test.ts, agent/agent.test.ts | New reliability, provider, citation, index and scheduling regressions plus explicit legacy logging fixtures |
| ContextManager/manager.test.ts, ContextManager/p1.test.ts, memory/evidence.test.ts | Preserve UTF-16 compatibility, legacy ablations and raw evidence fixtures |
| ContextManager/recovery.test.ts, ContextManager/replay.test.ts | Fresh batch allowance, rolling cache metadata, signed pair retention and larger cursor fixtures |
| orbit/session.test.ts | Upcoming usage, continuation state and separate failure and trace persistence |
| apps/orbit-tui/src/agent.rs, protocol.rs | Drain and classify stderr and carry phase and usage fields |
| apps/orbit-tui/src/app.rs, ui.rs, tests.rs | Elapsed phase state, context display and cancellation rendering regression |
| apps/anthropic/bench/v4-probe.ts, v4-cache.ts | Synthetic capability and prefix growth probes |
| apps/anthropic/bench/v4-live.ts, v4-offline.ts | Snapshot verification, control and candidate runner, local ablations |
| docs/orbit-v4/ | Archived prompt and CSVs, synthetic JSONL measurements, experimental answers, metrics and analyze.py for recomputing deltas |

## Reproduction

Run from the repository root with Bun, ripgrep, the installed workspace dependencies and Rust available.

```sh
git status --short
git rev-parse HEAD
python3 docs/orbit-v4/analyze.py
cd apps/anthropic
bun run typecheck
../../node_modules/.bin/tsc --ignoreConfig --noEmit --module preserve --moduleResolution bundler --target esnext --types bun --skipLibCheck --strict bench/v4-*.ts
bun test ./src
bun test ./src/agent/v4.test.ts ./src/ContextManager/recovery.test.ts ./src/ContextManager/replay.test.ts
bun test ./src/orbit/session.test.ts ./src/orbit/actions.test.ts ./src/orbit/web.test.ts
bun bench/v4-offline.ts
bun --no-env-file bench/v4-live.ts --previous
bun --no-env-file bench/v4-live.ts --baseline
bun --no-env-file bench/v4-live.ts
cd ../orbit-tui
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --demo
cargo run --
```

The three dry runs verified the snapshot and completed a mock send for each backend. For real service calls use the existing Orbit credential configuration. The following commands incur usage. Each live comparison invocation sends the historical source to the gateway for three trials and prints temporary result directories. The early measurements are preserved in the archive. Running the working tree exercises the revised policy. Model output and cache warmth will vary.

```sh
cd apps/anthropic
bun --no-env-file src/orbit/gateway-limits.ts
bun --no-env-file bench/v4-probe.ts
bun --no-env-file bench/v4-cache.ts
bun --no-env-file bench/v4-live.ts --previous --live
bun --no-env-file bench/v4-live.ts --baseline --live
bun --no-env-file bench/v4-live.ts --live
```

For an additional comparison copy the three candidate metrics.json files into docs/orbit-v4 as strict1.json through strict3.json and rerun analyze.py. Review the answers against the six sections and exact lines in the verified target. Keep source coverage and factual accuracy separate from completion.

### Operational settings and limitations

Production enables dynamic context, relevance ranking, filtering, lines and diagnostics. ORBIT_PROFILE=legacy restores the old opt-in defaults for those switches. Individual ORBIT_DYNAMIC_CONTEXT, ORBIT_RELEVANCE, ORBIT_FILTER_TOOLS, ORBIT_LINE_READS and ORBIT_CONTEXT_DIAGNOSTICS overrides take 0 or 1. AGENT_CACHE=0 disables markers. ORBIT_CONCURRENCY defaults to 4. ORBIT_PROVIDER_TIMEOUT_MS, ORBIT_TOOL_TIMEOUT_MS and ORBIT_SHELL_TIMEOUT_MS default to 180000, 30000 and 600000. ORBIT_CONTINUATIONS sets the cap and ORBIT_OUTPUT_CONTINUATION=0 disables continuation. Use ORBIT_SESSION_TOKENS or ORBIT_SESSION_CENTS for ceilings and ORBIT_USD_PER_MTOK for comma-separated input, output, read and write rates. No dollar price is inferred from INR rates. Context caps and adaptive sizing retain the route verification rules in the P1 report.

The exact model ceiling, cache expiry, regex search, fully asynchronous cancellation of native file reads, exhaustive source coverage, semantic citation entailment and quality-equivalent live performance of the revised policy remain open. Session estimates are not billing guarantees. A real interactive terminal soak test and a live provider overflow test were not performed.
