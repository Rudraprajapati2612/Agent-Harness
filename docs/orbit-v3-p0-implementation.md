# Orbit V3 Phase 1 implementation

## Scope and baseline

The local audit in `diagnostics/orbit-v2-context-audit/13-chatgpt-analysis.md` covers one two-question session at `68c6092`. It reported 614,947 input and 28,916 output tokens across 32 requests, 133 tool calls, ₹8.15824741 in charges and incomplete task completion. Of 77 duplicate reads, 71 followed masking. The audit estimated 132,745 tokens of duplicate first delivery and 60.51% replay. These categories overlap. Neither measures recoverable savings. **No paid V3 run has been performed.**

In V2, each submission created a fresh manager, index, memory and agent state. The runner recorded complete assistant and result batches. The manager cloned the raw transcript, attached hints and fitted the copy. Masking replaced large retrievable results with metadata. Compaction removed whole exchanges and rebuilt the first message from the current task and a temporary digest. That also discarded any previous dialogue attached to the first message. SessionMemory retained tool locations and explicit notes. The audit found zero saved notes.

On Q2, all seven reads of `ContextManager/budget.ts` succeeded. At the last send, three were compacted and four masked. On Q1, the interactive runner returned on `max_tokens` before appending either visible message. An empty conversation skipped the atomic save. Q2 consequently lacked the very findings it was asked to verify.

This change addresses evidence retention, duplicate reads and incomplete dialogue only. Provider, model, retries, iteration limit, pagination units, output allowance, context window and prompt caching settings are unchanged. Extraction and fitting are local and deterministic.

## Implementation map

Paths below are relative to `apps/anthropic/src`.

| File                                                                                | Role                                                                                         |
| ----------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `memory/evidence.ts` (new)                                                          | Session store, tool provenance, bounded observations, claim links, ranking and counters      |
| `memory/pages.ts` (new)                                                             | Revalidated page cache, serialized lookup and existing UTF-16 slicing rules                  |
| `tools/core/types.ts`, `tools/core/executor.ts`, `tools/filesystem/read_file.ts`    | Optional execution metadata, action invalidation, cache integration and explicit fresh reads |
| `agent/state.ts`, `agent/agent.ts`                                                  | Register ordered results and visible claims, preserve budget termination at send time        |
| `ContextManager/manager.ts`, `ContextManager/budget.ts`                             | Store injection, request measurement, duplicate resolution, evidence selection and fitting   |
| `orbit.ts`, `orbit/session.ts`                                                      | Session lifetime, wire size check, durable checkpoints, replay and diagnostic output         |
| `memory/evidence.test.ts`, `orbit/session.test.ts` (new), `orbit/stream.fixture.ts` | Offline regression tests and simulated SDK stream                                            |

Other inspected components include `memory/session.ts`, `tools/notes.ts`, `tools/core/define-tool.ts`, `tools/filesystem/{safe_path,document,search}.ts`, `retrieval/repository.ts`, `orbit/{actions,credentials}.ts`, the existing manager, agent, actions and web tests, and the V2 instrumentation README. The implementation document lives at repository root under `docs/`.

## State and lifetime

- Orbit owns an EvidenceStore per local session and canonical repository root. External-only requests use separate state and continue to exclude local history. Resuming from disk starts with a cold cache. Standalone managers create an isolated store by default.
- During a task, the entries map is keyed by original tool call ID. Each record has a session-local evidence ID, a reference to the ordered ToolExecution, creation and last-read iterations, read and restore counts, estimated serialized content tokens, status, observation and optional agent claim. Errors are recorded for diagnostic excerpts and excluded from successful citations.
- File executions carry internal FilePage data with the canonical relative path, version, SHA-256 of the returned page, requested and returned half-open ranges, first line and fresh flag. The model-facing full result still uses content and metadata. The duplicate key combines path, version, actual range and page hash. Different limits ending at the same EOF can match.
- The page cache holds bounded page strings and copied metadata. It detaches small slices from larger decoded inputs. The active task's existing execution history still owns raw results. After a submission, finishTask releases execution references and retains bounded per-page counts and claim text for revalidated matches. The evidence map and counters never become a prompt or disk cache.
- SessionMemory still validates note IDs. Only visible literal citations such as `a.ts:12`, backticked paths, and notes with validated IDs can link claims. A link identifies a source, without establishing that a claim is true. Raw excerpts are observations. Agent statements remain unverified even if the author calls them verified. No automatic verification status is inferred from symbols, read success or test exit status.

## Request lifecycle

1. Validate tool arguments and execute through the existing registry and permission gates. Associate every ordered result with its call before the next build. Extract short source lines, declarations, literal task matches, search hits with line numbers, errors or failing test text. Fall back to a bounded raw excerpt.
2. Clone the transcript and append normal navigation hints. Mark invalidated file results stale. Group identical reads and provisionally keep the newest full copy. This reserves enough space for the requested page even if older pairs disappear.
3. Rank candidates by linked claim, task filename, verification activity, repeat count and recency. Mask lower-ranked eligible results first. Protect pinned notes' sources during masking and preserve the latest complete exchange. Remove oldest complete pairs only if necessary. Preserve the first user message including prior dialogue.
4. Reconcile duplicate groups against surviving blocks. Prefer the earlier active copy if it survived and the swap fits. Otherwise keep the newest full copy. All compact pointers name a surviving tool call. If a historical group loses its full copy, remove all its pointers. The statuses are pending, active, duplicate, masked, compacted and invalid.
5. Spend remaining input space on ranked evidence. Enrich masked blocks in place and attach compacted excerpts to the first user message as untrusted data. Try a location-only reference if detail is too expensive. Skip evidence already present in full. Under extreme pressure only the minimal omission marker may fit. The store remains available for rereads.
6. Re-estimate after changes. Orbit includes the model envelope, stream flag, tool choice and writable system adjustment during fitting and checks the redacted request again before streaming. With the default configuration, the local allowance is 32,000 minus 4,096 output and 1,024 safety, or 26,880 estimated input tokens. An irreducible oversized request stops with context_budget. Actual provider tokenization can differ from UTF-8 bytes divided by three.

## Read decisions

| Condition                        | Filesystem                                                          | Final model payload                                                            |
| -------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| Same unchanged page still active | Revalidate and reuse when cached                                    | One full copy and a short pointer per remaining duplicate                      |
| Masked or compacted              | Revalidate, restore cached text or read on eviction                 | Full text in the newest exchange when the earlier copy is unavailable          |
| Contained range                  | Slice one covering page                                             | Exact requested text and normal offsets, including surrogate boundary handling |
| Extending overlap                | Read through the original decoder                                   | One coherent page without stitching                                            |
| Change, denial or deletion       | Invalidate affected data, read anew or return the normal safe error | Stale results cannot supply pointers                                           |
| Explicit `fresh: true`           | Bypass page reuse                                                   | Prefer the new result for the group                                            |

Every lookup checks the canonical root, safePath policy, read access and a version composed of device, inode, size, nanosecond modification/change times and mode. Path and version are checked again before return. A fresh decode also checks cached slices for disagreements. Concurrent lookups queue through insertion. Writes and commands conservatively invalidate local file data even if the action failed, since partial mutations are possible. The standalone shell path also clears the cache.

### Illustrative execution

In V2, two calls could deliver two identical pages or leave a bare omission at answer time. With P0, if call `r1` survives in full, a repeated call can carry `{"unchanged":"r1"}`. If the earlier exchange is removed, the repeated call carries actual source instead. Under later pressure an older result might become:

```json
{
  "omitted": true,
  "id": "ev_1",
  "path": "a.ts",
  "range": [0, 42],
  "observation": "1:export function check() {"
}
```

A cache hit alone can still deliver the entire page. Restoration costs input tokens. Potential reductions come from excluding redundant copies, retaining sufficiently useful evidence to avoid future calls, and keeping the previous answer available so a follow-up can refer to its actual subject. References, schema changes and history replay add input. Total usage can increase.

## Incomplete dialogue

Previously an output cutoff could leave an empty message list. A cutoff now commits exactly one user and assistant pair before reporting the original error. The assistant text comes from the visible stream and can be empty. The following example omits unrelated session fields.

```json
[
  { "user": true, "text": "Inspect a.ts" },
  {
    "user": false,
    "text": "a.ts:1 might fail because",
    "incomplete": true,
    "reason": "max_tokens",
    "sources": [
      {
        "path": "a.ts",
        "range": [0, 42],
        "unverified": "a.ts:1 might fail because",
        "requiresFreshRead": true
      }
    ]
  }
]
```

No continuation is sent. Successful visible end_turn responses retain the original pair shape. The per-task commit guard prevents double appends. Existing redaction, root-specific storage, history opt-out, private temporary files and atomic rename remain in place. Dialogue sanitization also filters common credential assignments, recognizable private keys and direct whole-file echoes. The checkpoint stores no raw tool batches, provider content blocks or private reasoning. Old files without checkpoint fields load normally.

Replay selects up to 16 recent messages, trims older pairs to the existing byte cap, and shortens oversized text on a copy to preserve the most recent cutoff. The history is labeled untrusted and incomplete answers are explicitly explained. The model is asked to reread cited paths before verification. The first task block continues to carry the history through compaction.

## Controls and diagnostics

| Environment variable        | Default | Meaning                                                                                                                                                                         |
| --------------------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ORBIT_CACHE_PAGES`         | 64      | Maximum retained pages and cross-task provenance entries. Zero disables page retention                                                                                          |
| `ORBIT_EVIDENCE_TOKENS`     | 512     | Maximum optional evidence expansion per fit within available input. Also bounds serialized checkpoint sources at three bytes per estimated token. Zero disables optional detail |
| `ORBIT_CONTEXT_DIAGNOSTICS` | off     | Set to 1 for one JSON record per Orbit submission on stderr                                                                                                                     |

The evidence overhead is incremental over minimal omission markers. It includes escaped optional references and digest framing. Replay of previous dialogue is charged to the ordinary input budget. Diagnostic counters are separate from provider usage. Standalone AgentState logs serialize the evidence store as counters only.

- `evidenceCreated`, `evidenceInvalidated`, `duplicateReads`, `overlaps`, `filesystemCacheHits` and `staleCacheInvalidations` describe execution. A hit avoids decoding a file but still performs access and metadata checks. Cache invalidations count removed pages.
- `evidenceRestored` counts reacquisition after loss of an active copy, including prior-task matches. `repeatedRestores` counts subsequent reacquisitions for a tracked key. Explicit fresh verification is excluded from restore counts.
- `retainedBeforePruning` counts lost blocks with store records across builds. `evidenceTokens` accumulates optional expansion. `duplicatePayloadsPrevented` counts surviving compact duplicate blocks per build. `estimatedDuplicateTokensAvoided` sums positive differences between estimated original and pointer content sizes. Repeated builds can count the same block again. These are local construction metrics, without a counterfactual V2 fit or any guarantee the provider billed less.
- `persistence` is saved, skipped or failed. `incompleteSaved` counts successful cutoff saves. `previousFindingsRestored` counts linked claims in the immediately preceding replayed response. Use normal SDK usage and provider charge records separately.

## Offline verification

From repository root, the following checks passed during implementation.

| Command                                                                                                       | Result                                                                                                      |
| ------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `cd apps/anthropic && bun test ./src`                                                                         | 51 passed, including 24 new tests. Mocked cutoff, disk reload and follow-up used exactly three SDK requests |
| `cd apps/anthropic && bun run typecheck`                                                                      | Passed                                                                                                      |
| `bun run check-types`                                                                                         | Passed for the UI workspace                                                                                 |
| `bun run build`                                                                                               | No configured workspace build tasks                                                                         |
| `cd apps/anthropic && bun build ./src/orbit.ts --target=bun --packages=external --outdir /tmp/orbit-p0-build` | Passed                                                                                                      |
| `cargo test --offline --manifest-path apps/orbit-tui/Cargo.toml`                                              | 20 passed                                                                                                   |
| `cargo build --offline --release --manifest-path apps/orbit-tui/Cargo.toml`                                   | Passed                                                                                                      |
| `python3 apps/orbit-tui/tests/integration.py` and `python3 apps/orbit-tui/tests/terminal_smoke.py`            | Passed                                                                                                      |

The JSONL subprocess tests and SIGTERM smoke check required a run outside the restricted sandbox. The provider fixture intercepts fetch locally. Run the permission test under an ordinary user whose access changes with chmod.

## Benchmark protocol for a later authorized run

1. Keep the audit archive immutable. Use a fresh isolated workspace snapshot matching the V2 file inventory, including the original CONTEXT_REPORT.md. Keep the V3 harness and output logs outside the audited tree to avoid changing what Orbit counts. Record both revisions, environment and inventory differences.
2. Use a fresh HOME, one backend process, the same Read mode, web tools available, memory on, explicit caching off, retries zero, same model and limits. Launch Bun with `--no-env-file --no-install`, set ORBIT_ROOT to the snapshot and enable ORBIT_CONTEXT_DIAGNOSTICS. Keep history enabled. Keep credentials outside logs.
3. Adapt a copy of the V2 observer to the new source locations. The archived line-number patcher targets V2. Do not run the historical one-shot driver. Verify instrumentation offline against the stream fixture first. Collect redacted SDK bodies, usage, cost, status, request IDs, call IDs, returned ranges and final surviving blocks. Separate stderr diagnostics from protocol stdout.
4. Initialize protocol v1 and submit the exact Q1 and Q2 text from the audit's “Prompts as submitted” section. Wait for Q1's terminal event even if it is max_tokens. Send Q2 in that same session without retry or continuation. Check that its first input contains the previous partial answer and source links if available. Test cold resume in a separate experiment.
5. Compare provider input/output, requests, calls, actual INR cost, latency, peaks and stop reasons by question. Separately recompute V2-style duplicate deliveries and replay estimates from final payloads. Match by canonical file, version and returned range. Distinguish exact source, pointer, excerpt, omission and removed pair. Inspect budget.ts at answer time. Never subtract local estimates from billed totals.
6. Grade whether Q1 completed the requested inventory and whether Q2 actually investigated the same three findings against current source. Record regressions in citation accuracy and stale reads. Repeat under matched conditions when authorized to characterize model variability.

## Remaining risks

Metadata validation assumes reliable filesystem change timestamps. Coarse or unusual filesystems can conceal edits until a fresh read. Concurrent external mutation after validation remains possible. Cache eviction, conservative invalidation and serialized lookups can increase I/O or latency. The page limit bounds the additional cache, while the existing task transcript and repository index still consume memory. Ranking and excerpts are heuristic. They can miss relevant bodies, multiline findings or ambiguous citations. No semantic conclusion is guaranteed. Redaction patterns cannot recognize every arbitrary secret or transformed quotation. Treat session files and diagnostic captures as sensitive. Large protected batches can still stop a task. Provider counts and task quality require a controlled live comparison.
