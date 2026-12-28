# Running the read-only agent

From `apps/anthropic`, install workspace dependencies and ensure Bun and
ripgrep (`rg`) are on PATH. Run `bun run agent ../.. "Explain the read_file tool"`
to start a paid session through the configured AICredits gateway. Keep credentials
in the environment. The CLI uses Claude Haiku 5.5 with 20 turns and 4,096 output
tokens per request. Incomplete outputs are reported without automatic retries.

Each session writes requests, responses, timings, results and final state under
`logs/<session-id>/`. These files can contain source text and model output.
Keep them private even though configured API credentials are redacted.

## Request lifecycle

`runAgent` in `src/agent/agent.ts` owns the model call, stop decisions and tool
execution. Each task has a separate `AgentState` and `SessionMemory`.

1. `ContextManager.initialize({ root, task })` loads the project rules, directory
   listing, tool registry and a read-only repository snapshot.
2. `manager.build(focus?)` prepares a fresh request using the original task,
   complete previous exchanges, recent sources, notes and ranked file hints.
   Only the prepared copy receives navigation hints or budget edits.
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

`AGENT_BUDGET` defaults to 32,000 estimated tokens, including 4,096 reserved
for output and 1,024 for safety. The local estimate uses serialized UTF-8 bytes
divided by three. Actual usage comes from the model response. Older recoverable
results are pruned first. Under further pressure entire old exchanges become a
bounded digest of call IDs, sources, statuses and excerpts. The task and latest
exchange stay intact. If they cannot fit, the agent stops with `context_budget`.
Raw messages remain available in state.

`AGENT_CACHE=1` adds an ephemeral cache breakpoint before the changing hints.
Verify gateway support and cache usage in session logs. Caching is off by default.

## Verification and comparison

Run `bun run typecheck` and `bun run test` locally. With the original ignored
baseline logs present, `bun bench/replay.ts` exercises recorded tool calls
offline. It cannot evaluate new answers.

`python3 bench/run.py --prepare` verifies the original project and task hashes
and copies the current agent separately. `--run` starts 24 paid trials in a
new directory. Benchmark mode disables web, notes, budget edits and caching.
Run `python3 bench/analyze.py <batch>` to inspect metrics. Use a fresh grades
file for new model responses. Never reuse the original correctness labels.
