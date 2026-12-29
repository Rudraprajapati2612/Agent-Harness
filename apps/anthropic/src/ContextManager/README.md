# Running the read-only agent

From `apps/anthropic`, install workspace dependencies and ensure Bun and
ripgrep (`rg`) are on PATH. Run `bun run agent ../.. "Explain the read_file tool"`
to start a paid session through the configured AICredits gateway. Keep credentials
in the environment. The CLI uses Claude Haiku 5.5 with 20 turns and 4,096 output
tokens per request by default. Budgeted runs can use one of those turns to finish a truncated answer.

Each session writes requests, responses, timings, results and final state under
`logs/<session-id>/`. These files can contain source text and model output.
Keep them private even though configured API credentials are redacted.

## Request lifecycle

`runAgent` in `src/agent/agent.ts` owns the model call, stop decisions and tool
execution. Each task has a separate `AgentState` and `SessionMemory`.

1. `ContextManager.initialize({ root, task })` loads the project rules, directory
   listing, tool registry and a read-only repository snapshot.
2. `runAgent` calls `manager.startRun()` before the first `build()` to register
   the task-local recovery tool. Each subsequent build appends one exchange
   to the last sent messages or starts a new checkpoint. Earlier messages,
   cache markers and navigation hints remain unchanged within each history.
3. `manager.recordAssistant(response)` saves every assistant response including
   the final one. It tracks stop reasons, input, output, cache reads and writes.
4. For a tool-use response, pass each call to
   `executeCall(manager.toolContext, call, manager.registry)`. Finish the whole
   batch with `manager.recordToolResults(results)` before the next build.
   Results are ordered by call ID and recorded together in one user message.
   `recordTurn` remains available for callers with a complete exchange.

## Tools and memory

- `list_files` lists a directory. `read_file` supports a zero-based UTF-16
  offset and a page limit of up to 12,000 units. Use `metadata.nextOffset`
  to continue. The old string-returning API still accepts `read_files`.
- `search_files` matches partial paths. `search_content` finds literal text
  and returns line numbers, offsets and excerpts. Search cursors count hits.
  PDF, Word (.doc and .docx), Excel, PowerPoint, OpenDocument, RTF and EPUB
  are indexed by path only. Use `read_file` to extract their text locally
  (64 MiB input limit). Image-only scans may require OCR. Markdown and other
  UTF-8 files are read directly. Use `list_files` for unindexed directories.
  The initialization index excludes ignored, hidden, binary, dependency, log
  and benchmark files. It covers up to 3,000 files, 1 MiB each, 16 MiB total.
  Search filters do not restrict direct reads. Start a fresh task after changes.
- Successful tool observations can be cited by their tool use IDs in
  `update_notes`. `read_notes` returns notes and observations for this session.
  References establish provenance, not the truth of a model's interpretation.
- The standalone CLI opts into web tools with `AGENT_WEB=1`. Orbit enables
  direct public `web_fetch` by default and registers `web_search` when a
  Firecrawl key is configured. Pure external Orbit tasks omit local navigation
  hints, project rules and indexing. See the Orbit README for permissions.

## Budget and caching

In fixed mode (the default), `AGENT_BUDGET` defaults to 32,000 estimated tokens, including 4,096 reserved
for output and 1,024 for safety. The local estimate uses serialized UTF-8 bytes
divided by three. Actual usage comes from the model response.

Set `ORBIT_BUDGET_MODE=adaptive` to use the gateway's confirmed limits
instead of the fixed presets. Set `ORBIT_VERIFIED_ROUTE` to
`https://api.aicredits.in/v1/messages#anthropic/claude-haiku-5.5` and
supply both `ORBIT_VERIFIED_WINDOW` (combined context) and
`ORBIT_VERIFIED_OUTPUT` (maximum generation) as positive integers.
These are operator-supplied limits. Orbit does not query the gateway at startup.
From `apps/anthropic`, run `bun --no-env-file src/orbit/gateway-limits.ts`
to check the configured model's catalog metadata without a generation.
A null output limit means the catalog did not supply it. On 2026-12-29
the catalog reported 1,000,000 context tokens and a one-word Messages
probe accepted `max_tokens=128000`. The probe generated four tokens.
It did not test sustained output, streaming limits or a full context.
The catalog also listed a higher price tier above 100,000 input tokens.
Remove `AGENT_BUDGET` and `ORBIT_OUTPUT_TOKENS` to use the full
confirmed limits, or leave them set as lower caps. The two expansion
flags are ignored in adaptive mode.

The adaptive safety margin defaults to 1/32 of context and can be set
with `ORBIT_SAFETY_MARGIN`. Fitting protects 1/8 of context for output,
up to the output cap. Each request can use additional free space for
generation up to that cap. Orbit rechecks the streaming envelope after
redaction. Saved request usage records the requested `outputLimit` and
actual `output`, phase, stop reason and thinking token count when reported.

## Synthesis and continuation

A completed progress plan in the synthesizing phase, two consecutive
repeated page batches or the last turn switch the next request to an
answer-only stage. A pending, blocked or stale item prevents the progress
trigger. Orbit requests no tools and rejects any attempted action in this
stage. The answer should cover deliverables and disclose remaining gaps.

If a budgeted request stops at `max_tokens`, Orbit can spend one additional
request within the 20-turn limit. It reuses the last valid request, adds
a bounded tail of visible text and asks for the missing answer without
tools. No truncated tool arguments or thinking blocks are replayed. When
no text was produced, Orbit asks for a concise answer from existing evidence.
Continuation output is buffered to remove exact overlap and joins the same
visible answer. A second cutoff, empty response, missing input room or
failed continuation leaves the partial answer incomplete. Set
`ORBIT_OUTPUT_CONTINUATION=0` to disable this extra generation.
Retrieval-only benchmarks keep the original single-attempt behavior.

Progress updates are atomic. Use the original source tool call IDs from
previous completed batches. Errors identify the rejected item and evidence
index or schema field, and suggest how to retry. Enable
`ORBIT_CONTEXT_DIAGNOSTICS=1` for tool success flags, known operation names,
phase, output limit, visible character counts and reported thinking tokens.


Before recording a batch, Orbit measures the sent prefix, assistant response,
empty result wrappers and any final-answer instruction. Each call gets a
result or a continuation. Small results return unused space to the batch.
Partial file reads give the next `read_file` arguments in the active units.
Other cuts use `read_tool_output` with a task-local ID and UTF-16 offset
into captured output. This never repeats the original action.

`ORBIT_CONTEXT_WATERMARK_PERCENT` defaults to 90 percent of available input
(24,192 tokens). When even the minimum batch would cross that target, the
next request starts with one user message containing the task, requirements,
unverified findings, ranges, open items and bounded excerpts. It then replays
a contiguous suffix of complete exchanges within 22% of available input.
This allows about 12,165 tokens for a 55,296-token input budget. The manager
reserves 10% of input for checkpoint details, capped at 4,000 tokens, before
admitting exchanges. It fits the newest results to the remaining space
without splitting signed assistant blocks. If even the minimum exchange
cannot fit, the checkpoint stands alone and cursors start at the first
undelivered unit. Replay stops at invalid evidence or duplicate pointers.

During a budgeted task, `read_pending_work` lists outstanding continuations
and can page through the source catalog with `section="evidence"`. The
checkpoint always names the registry, even when individual rows overflow.
Use `read_evidence` with an original tool call ID to restore a capture.
File versions are checked against filesystem metadata. Other results are
historical snapshots. Offsets within a capture count UTF-16 units.

With memory enabled, `update_progress` records the task phase, next action
and items keyed by stable IDs. Reuse an ID to resolve or revise an item.
The initial request retains the objective. `read_notes` includes progress
and marks invalidated references stale. Progress is model-reported and
source links do not prove a conclusion. Near the watermark, on repeated
reads or when progress indicates readiness, Orbit asks the model to check
coverage and synthesize if supported. Two consecutive
batches of previously read pages prompt an answer and can also cause a reset.
`ORBIT_MAX_CONTEXT_RESETS` defaults to 3 per task. After the cap, the hard
input guard still applies. The twentieth request asks for a final answer.

On `context_budget`, Orbit saves the task and visible partial answer under the
same history settings as `max_tokens`. The TUI shows rejected input versus
allowance. Even with optional tracing off, content-free rejection details go
to `~/.local/state/orbit/<workspace hash>/diagnostics/` or the standalone
session's `context-failure.json`. Standalone raw debug logs remain separate.

Orbit and budgeted agent runs enable ephemeral prompt caching by default.
Set `AGENT_CACHE=0` to disable it. The benchmark CLI leaves caching off.
Breakpoints cover the system prompt (including preceding tool definitions),
the original task, and the first two appended result batches before navigation
hints. A reset preserves the system and task breakpoints. Cache reads still
count against the input window. Inspect `cacheRead` and `cacheWrite` in
diagnostic traces or the session token totals to measure actual reuse.

Run `bun bench/cache-probe.ts` for two paid gateway requests with synthetic
data and a changed suffix. It exits unsuccessfully if the second request
reports no cache read. This checks reuse, not the gateway billing rate.

## Verification and comparison

Run `bun run typecheck` and `bun run test` locally. With the original ignored
baseline logs present, `bun bench/replay.ts` exercises recorded tool calls
offline. It cannot evaluate new answers.

`python3 bench/run.py --prepare` verifies the original project and task hashes
and copies the current agent separately. `--run` starts 24 paid trials in a
new directory. Benchmark mode disables web, notes, budget edits and caching.
Run `python3 bench/analyze.py <batch>` to inspect metrics. Use a fresh grades
file for new model responses. Never reuse the original correctness labels.
