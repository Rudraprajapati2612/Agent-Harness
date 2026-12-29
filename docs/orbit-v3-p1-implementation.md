# Orbit V3 Phase 2 — context selection

## Starting point

The [P0 implementation](orbit-v3-p0-implementation.md) at `8fb40cd` separated stored observations from the fitted transcript. It added cache validation, evidence references, final-copy deduplication and incomplete dialogue checkpoints. The agent still copied every previous exchange into a candidate request, usually included a directory listing plus navigation hints, and sent UTF-16 pages of up to 12,000 characters. A batch of large reads could consume the next request's entire allowance.

The [V2 audit](../diagnostics/orbit-v2-context-audit/13-chatgpt-analysis.md) measured 614,947 input tokens and 28,916 output tokens over 32 provider requests. Of 77 duplicate file reads, 71 followed masking. The estimated 60.51% replay and 175,229 serialized opaque-block tokens are local estimates. A later manual P0 run reportedly used about 264,400 input and 17,500 output tokens and remained incomplete. Those runs do not establish a controlled improvement. [CONTEXT_REPORT.md](../CONTEXT_REPORT.md) describes earlier request construction, estimate drift, protected batches and the stale index risk.

P1 adds six opt-in controls. It keeps the same model, provider, tool permissions, iteration ceiling, P0 session lifetime and explicit prompt cache configuration. There is no classifier request, summary request, new persistent memory or automatic continuation.

## Provider verification and budget

Orbit sends Anthropic Messages to `https://api.aicredits.in` with model `anthropic/claude-haiku-5-5`. [Anthropic's Haiku 5.5 overview](https://platform.claude.com/docs/en/models/haiku-5-5/overview) lists a 1M window and 128K maximum output. The [AI Credits catalog](https://api.aicredits.in/v1/models) checked during implementation listed `anthropic/claude-haiku-5.5` with a 1,000,000-token context and no maximum output field. The [exact hyphenated metadata endpoint](https://api.aicredits.in/v1/models/anthropic/claude-haiku-5-5) returned 404. The earlier V2 audit documents successful Messages requests using the hyphenated ID. A catalog lookup cannot establish that the gateway accepts a larger request on that route.

**Expanded live runs are gated.** Defaults retain P0's local limits. If a requested window or output exceeds the confirmed ceiling, configuration throws before sending. Obtain the effective window and output cap for this exact Messages route and account from the gateway before setting the route-specific configuration below. The values are operator-supplied attestations. Orbit does not authenticate their provenance or contact a catalog on each request. A different alias cannot activate them. Offline tests supply synthetic ceilings.

| Setting                                    | Default | Expanded setting |
| ------------------------------------------ | ------: | ---------------: |
| Window                                     |  32,000 |           65,536 |
| Reserved and requested output              |   4,096 |            8,192 |
| Safety margin                              |   1,024 |            2,048 |
| Available input with both switches matched |  26,880 |           55,296 |

The manager computes `window - output - margin`. Expanding only the window also expands its safety margin, leaving 59,392 input. Expanding only output leaves 22,784. A larger output allowance reduces room for history at fixed capacity.

The local estimator rounds UTF-8 JSON bytes divided by three up to a whole token. The interactive path measures the envelope with model, max_tokens, stream flag, adapted system text, tool choice, definitions, conversation, every block, hints and digest. It measures again after redaction immediately before streaming. If redaction would alter a replayed assistant message the send fails closed. The standalone runner checks its nonstreaming envelope. The SDK's internal framing and provider tokenizer can differ from the local representation. The safety reserve reduces that risk without guaranteeing exact counts. A measured local overflow stops before sending.

`context_budget` means the local payload could not fit. `model_context_window_exceeded` is a provider stop. `max_tokens` is output exhaustion and retains P0's incomplete checkpoint. `turn_limit` is iteration exhaustion. No limit triggers an automatic extra generation.

## Code map

Paths are relative to `apps/anthropic/src`.

| Files                                                                         | Responsibility                                                                             |
| ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| New `ContextManager/config.ts`                                                | Flags, route identity, positive integer validation, ceilings and reserves                  |
| New `ContextManager/assembler.ts`                                             | Objective signals, result scoring, safe exchange selection, navigation and pair validation |
| New `ContextManager/diagnostics.ts`                                           | Typed component decisions and request accounting                                           |
| New `tools/core/format.ts`, `tools/filesystem/lines.ts`                       | Model-facing representations and bounded whole-line slicing                                |
| New `ContextManager/p1.test.ts`                                               | Offline regression and A–H tests                                                           |
| `ContextManager/manager.ts`, `ContextManager/budget.ts`, `contex.ts`          | Existing build entry point, optional context, final fitting and task instructions          |
| `agent/agent.ts`, `agent/state.ts`                                            | Model envelope, ordered result formatting, batch accounting, IDs and diagnostics           |
| `memory/evidence.ts`, `memory/pages.ts`                                       | P0 evidence links, line metadata, containment checks, restore flags                        |
| `orbit.ts`, `orbit/session.ts`, `orbit/web.ts`, `orbit/actions.ts`            | SDK adapter, history replay, registry options, command capture and recovery                |
| `retrieval/repository.ts`, `tools/index.ts`, `tools/core/{executor,types}.ts` | Search hit extraction, configuration and tool execution boundaries                         |
| `tools/filesystem/{list_file,read_file,search}.ts`                            | Directory pages, line-mode tool definition and search cursor behavior                      |

Also inspected the existing `memory/session.ts`, `tools/core/{define-tool,registry}.ts`, `tools/filesystem/{document,safe_path}.ts`, `tools/notes.ts`, Orbit credential handling, the Rust harness launcher, installed Anthropic SDK Messages and MessageStream types, and existing tests. The documentation lives in `docs/orbit-v3-p1-implementation.md`.

## Assembly lifecycle

1. Orbit creates a manager per submission and supplies the session's EvidenceStore. Existing history replay selects visible user/assistant pairs. Dynamic mode recognizes follow-up language, retains the immediate antecedent for follow-ups or incomplete responses, checks older turns for matching terms and retains explicit constraint or correction language. History remains labeled untrusted. External-only requests remain isolated.
2. The runner records complete provider responses and validated ordered executions. The execution list holds raw tool returns. AgentState builds the model-facing result representation once. P0 associates the execution, call ID, observations, range and content identity. Each result still corresponds to exactly one tool call.
3. Before each request, ContextManager calls the assembler. It combines objective flags, task matches, recent sources, repository candidates, note links and prior evidence availability. Typed selection state holds rankings, optional blocks and excluded call IDs. The original transcript remains intact.
4. The assembler retains the current task, rules, safety constraints, required tool definitions and latest exchange. For a simple request it can skip the root listing and navigation. Inventory requests favor indexed counts and listings. Source questions favor candidate definitions, imports and search locations. Architecture and investigation signals combine independently. The bounded repository index remains a snapshot.
5. Dynamic mode can skip older independent exchanges even with spare capacity. A mixed batch retains all required result blocks, with low-value bodies eligible for compact references. The assembler can remove exact repeated commentary from older plain exchanges. Protected assistant messages remain intact. Previous low-ranked omissions stay compact until relevance changes or a new call requests the page.
6. The existing fitter resolves duplicates, retires invalidated results, sheds optional hints and eligible dialogue under pressure, masks historical results and removes entire eligible pairs as a fallback. It then reconciles duplicate pointers against surviving full copies. Only remaining space can fund P0's ranked evidence details. Missing room for mandatory material raises BudgetExceeded.
7. Pair validation enforces chronological assistant/user exchanges, ordered IDs and result blocks before any trailing text. The adapter checks the final payload and sends it. The runner records usage, the stop and eventual termination separately from estimates.

Anthropic documents [tool call handling](https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls) and [thinking with tools](https://platform.claude.com/docs/en/build-with-claude/extended-thinking). Orbit conservatively retains exchanges containing assistant blocks outside plain text and client tool calls, including unknown or signed blocks. It does not parse their contents to score them. This can leave substantial unavoidable history. The alternative of deleting or rewriting signed data risks a protocol error. The tool and result sequence stays atomic even if a historical result body is shortened.

## Relevance and cost

The score adds independent signals. Keeping task-only index candidates separate from recent paths prevents a newly opened irrelevant file from receiving a second match bonus. RepositoryIndex already follows local imports from strong candidates.

| Signal                                                                      |        Points |
| --------------------------------------------------------------------------- | ------------: |
| Explicit linked claim or note                                               |            70 |
| Task path or excerpt term match                                             | 40 by default |
| Indexed task candidate or dependency                                        |            16 |
| Recent source                                                               |             8 |
| Inventory listing or file search for an inventory or architecture objective |            36 |
| Structural evidence for architecture                                        |            26 |
| Error, test or command evidence for investigation                           |            38 |
| Direct failure or fresh check                                               |            16 |
| Source search location                                                      |            20 |
| Linked follow-up claim                                                      |            20 |
| Remote evidence                                                             |            22 |
| Age zero, one or two since access                                           |       9, 6, 3 |
| Recently restored evidence                                                  |            30 |
| Repeated access after reaching 16 points                                    |       Up to 6 |
| Invalidated result                                                          | Fixed at −100 |

Subtract `min(18, floor(log2(1 + estimatedTokens / 256) × costWeight))`, with default weight 3. The logarithm gives large sources a bounded penalty. Dynamic mode considers scores of 16 or more relevant and also protects errors, non-retrievable information and protocol requirements. Relevance mode orders masking from low to high and compaction by the strongest result in each pair. This avoids dropping a valuable result just because a sibling scored poorly. Evidence enrichment uses the reverse order. With relevance disabled, pressure ranking uses the P0 policy. Dynamic assembly still uses objective signals for eligibility. Both flags work independently.

This is a lexical approximation of unresolved objectives. It has no semantic task tracker. In particular, a symbol-only excerpt cannot establish how a function works.

## Tool behavior

| Tool           | Selection and recovery                                                                                                                                                                                                                                                                                       |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| list_files     | Sorted directory-local names, directory suffixes, visible file and directory counts, ignored count, shown count, offset and nextOffset. Pages target 6,000 bytes. Counts reflect the existing listing policy and cover one directory.                                                                        |
| search_content | Compact mode groups matches by path, selects one hit per matching line and keeps one-based line numbers. Lines above 480 characters use marked excerpts around the match. Index limitations and cursor truncation are explicit. Character mode also shows a zero-based UTF-16 offset.                        |
| search_files   | Compact grouped paths with match count, index status and continuation cursor.                                                                                                                                                                                                                                |
| read_file      | A compact header precedes unchanged source text. It records the path, range, completeness and next offset. Empty files have a distinct label.                                                                                                                                                                |
| run_command    | The existing 8,192-character capture retains head and tail with a marked gap in filtered mode. The formatter prioritizes failure lines and nearby context, drops repeated progress and normally selects up to 3,600 characters. Very long errors may include a bounded preview. Exit status remains visible. |
| Other tools    | Existing notes, writes and web results retain their contracts and provenance. Tool errors retain the protocol error flag.                                                                                                                                                                                    |

A filtered command can be revisited in the same task using `run_command` with `{"command":":orbit-output <original-call-id>"}`. This reserved operation reads only a captured command result. It never executes the shell. Real commands still require approval. The portion beyond the bounded capture is unrecoverable and marked as such. A rerun would require the normal authorization path.

### Targeted reads

With line mode off, offset and limit still count zero-based UTF-16 units. With line mode on, offset starts at 1 and limit is a line count. A missing limit requests an automatic page beginning at the supplied offset or line 1. The automatic page threshold defaults to 2,000 estimated source tokens. Small files fit whole. The explicit range threshold defaults to 4,000. An oversized explicit request gives an error with a narrower limit. EOF bounds a request that extends past the last line. No remaining pages are fetched automatically.

Whole lines include their original LF or CRLF separators. A trailing newline does not create a phantom line. A single line too large for the allowance yields a usable UTF-16 offset for `unit="utf16"`. P0 uses absolute character spans internally for equality and hashing. Line headers and checkpoint references retain line units. Cache hits require a valid covering page or an identical auto-page request. Version, access, path containment, invalidation and fresh verification checks still apply. Extending overlaps may require decoding the source again.

The sender subtracts already-produced sibling results from the provisional page allowance. The full request check remains authoritative. Explicit multi-tool batches can still exceed the window. File reads use the existing decoder, so fewer model-facing characters do not imply fewer disk bytes.

### Illustrative examples

- A simple arithmetic question previously carried a root listing and navigation hints. Dynamic mode keeps project rules, required tools and the actual question while omitting those navigation components.
- A search hit on line 100 of `src/auth.ts` can feed `read_file({"path":"src/auth.ts","offset":100,"limit":80})`. In line mode this requests lines 100–179. In baseline mode the same numeric fields mean UTF-16 positions 100–179.
- An earlier relevant authentication implementation can survive while a newer unrelated listing is excluded. Repeating a masked read still restores actual text. A duplicate pointer is used only if another full copy survives.
- After an output cutoff Orbit still saves the partial visible answer, marks it incomplete and treats linked claims as requiring verification. P1 changes which prior context is selected for replay.

## Configuration and ablations

Use exported process environment variables. The Rust launcher passes them to Bun. The existing credential allowlist does not load these controls from project files. Use 1 for enabled and 0 or unset for disabled. Numeric overrides must be positive safe integers.

| Flag                      | Effect                                                       |
| ------------------------- | ------------------------------------------------------------ |
| ORBIT_EXPANDED_CONTEXT    | 65,536 window and 2,048 safety default                       |
| ORBIT_EXPANDED_OUTPUT     | 8,192 requested and reserved output                          |
| ORBIT_DYNAMIC_CONTEXT     | Task-driven navigation, dialogue and exchange selection      |
| ORBIT_RELEVANCE           | Cost-aware pressure ranking and retention                    |
| ORBIT_FILTER_TOOLS        | Compact tool formatting, listing pages and command recovery  |
| ORBIT_LINE_READS          | Line-based schema, line pagination and search-first guidance |
| ORBIT_CONTEXT_DIAGNOSTICS | Content-free request decision logs and P0 counters           |

`AGENT_BUDGET`, `ORBIT_OUTPUT_TOKENS` and `ORBIT_SAFETY_MARGIN` override the corresponding presets. `ORBIT_PAGE_TOKENS`, `ORBIT_RANGE_TOKENS`, `ORBIT_MATCH_WEIGHT` and `ORBIT_COST_WEIGHT` adjust selection parameters. Existing `ORBIT_CACHE_PAGES` and `ORBIT_EVIDENCE_TOKENS` remain available.

For expanded runs, set `ORBIT_VERIFIED_ROUTE` to `https://api.aicredits.in/v1/messages#anthropic/claude-haiku-5-5` and set `ORBIT_VERIFIED_WINDOW` and `ORBIT_VERIFIED_OUTPUT` to independently confirmed numeric ceilings. Unconfirmed dimensions retain baseline limits. Do not use test fixture ceilings as evidence of provider support.

| Arm | Window   | Output   | Dynamic | Relevance | Filter | Lines |
| --- | -------- | -------- | ------- | --------- | ------ | ----- |
| A   | P0       | P0       | 0       | 0         | 0      | 0     |
| B   | Expanded | Expanded | 0       | 0         | 0      | 0     |
| C   | P0       | P0       | 1       | 0         | 0      | 0     |
| D   | P0       | P0       | 0       | 1         | 0      | 0     |
| E   | P0       | P0       | 0       | 0         | 1      | 0     |
| F   | P0       | P0       | 0       | 0         | 0      | 1     |
| G   | P0       | P0       | 1       | 1         | 1      | 1     |
| H   | Expanded | Expanded | 1       | 1         | 1      | 1     |

For an offline check of one arm, run the following from `apps/anthropic`. Replace G with the desired letter. Mock callbacks intercept every generation.

```sh
bun test ./src/ContextManager/p1.test.ts -t 'ablation G '
```

For a later authorized trial, start a clean shell and clear numeric overrides. The following example selects G. It launches the protocol reader without submitting a task.

```sh
unset AGENT_BUDGET ORBIT_OUTPUT_TOKENS ORBIT_SAFETY_MARGIN
export ORBIT_EXPANDED_CONTEXT=0 ORBIT_EXPANDED_OUTPUT=0
export ORBIT_DYNAMIC_CONTEXT=1 ORBIT_RELEVANCE=1
export ORBIT_FILTER_TOOLS=1 ORBIT_LINE_READS=1
export ORBIT_CONTEXT_DIAGNOSTICS=1 ORBIT_HISTORY=1 ORBIT_TOOLS=0 AGENT_CACHE=0
bun --no-env-file --no-install apps/anthropic/src/orbit.ts 2> /tmp/orbit-G.jsonl
```

Use repository root for that example. Set ORBIT_ROOT to the frozen target checkout. Isolate HOME for each trial. Supply trusted credentials separately. Sending a real submit event can spend credits.

## Diagnostics

Interactive protocol mode emits a JSON record on stderr at submission completion with a requests array, P0 counters and persistence status. The Rust launcher discards stderr, so collect directly from the Bun process. Standalone diagnostic runs write numeric session summaries in the existing log directory and suppress raw turn dumps. Existing non-diagnostic standalone debugging logs retain their previous behavior and can contain sensitive content.

Each request has a local UUID, a provider request ID when available, a user turn, iteration, window, allowance, candidate, mandatory, optional, selected and excluded estimates, utilization, actual input and output if reported, estimate error and stop. The last trace includes task termination. Actual input includes cache read and creation tokens. Estimation error is estimated input minus actual input. Utilization divides estimated input by its local allowance.

Component entries group system text, definitions, task, eligible dialogue, assistant batches including calls, individual results, hints, digest and envelope. They record IDs, estimated cost, selected cost, score, reasons, compression and replay. Changing result and hint text uses transient fingerprints. Stable components use identity and serialized size. Traces omit source, prompts, arguments, provider block bodies and credentials. Tool metrics compare standard serialization of the produced tool return with its formatted representation and include available ranges, duplicate flags, repeated noninitial pages, restoration and rereads following omission.

Candidate totals cover the available formatted transcript and considered hints, before final selection. Pre-filtered dialogue outside the replay set and ungenerated navigation are outside that total. Envelope cost is a residual. Component rounding, repeated builds and redaction affect attribution. Excluded tokens estimate the net candidate-to-selected difference. Raw versus filtered cost does not measure an unexecuted alternative search, complete unsliced file or uncaptured shell output. Use provider usage for billing comparisons.

## Verification and experiment plan

The offline suite passed 77 Bun tests, including 26 P1 tests. All eight arms ran with mocked search and read batches. Rust passed 20 tests. The backend TypeScript check, UI type check, direct Bun bundle, Rust release build, integration script and PTY smoke test passed. The root Turbo build found no workspace build tasks. JSONL and PTY tests used an environment with working subprocess pipes and signal delivery.

```sh
(cd apps/anthropic && bun run typecheck && bun test ./src)
bun run check-types
bun run build
bun build apps/anthropic/src/orbit.ts --target=bun --packages=external --outdir /tmp/orbit-p1-build
cargo test --offline --manifest-path apps/orbit-tui/Cargo.toml
cargo build --offline --release --manifest-path apps/orbit-tui/Cargo.toml
python3 apps/orbit-tui/tests/integration.py
python3 apps/orbit-tui/tests/terminal_smoke.py
```

For later benchmarking, freeze one target tree and keep harness logs outside it. Use the same model, gateway, web availability, memory settings, permissions, prompts, iteration cap and retry policy. Start a fresh process and session for each arm and repetition. Run Q1 and Q2 in that same session even if Q1 hits max_tokens. Use the exact audit prompts alongside short questions, symbol lookups, ambiguous follow-ups and mixed investigations. Randomize arm order across matched repetitions. Run A, C, D, E, F and G first if route limits remain uncertain. Add B and H only after confirmation. Consider window-only and output-only trials to separate those effects.

Grade completion, actual follow-up continuity, correctness of source ranges and evidence availability before comparing provider usage, cost, latency, request counts and stops. Inspect final payloads for missing or stale evidence, estimate errors and duplicate delivery. The baseline arm keeps shared validation and protocol safeguards. Use the original P0 revision separately for a historical comparison. Ranking may miss synonyms, broad file names may overmatch, line pages can add calls, and stale search snapshots can disagree with fresh reads after edits. A larger output ceiling can increase spend. No paid P1 benchmark was run and no savings have been established.
