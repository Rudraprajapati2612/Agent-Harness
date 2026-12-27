# V2 benchmark against a fresh V1 control

**Preflight only. Paid trials and grading are pending approval.** No scores below are inferred from replay.

| Arm | Original trials | Held-out trials | Total | Status |
|---|---:|---:|---:|---|
| A · archived V1 with logging | 24 | 18 | 42 | Pending |
| B · V2 retrieval, memory and budget edits disabled | 24 | 18 | 42 | Pending |
| C · V2 defaults, 32,000 tokens | 24 | 18 | 42 | Pending |
| D · V2 stress, 16,000 tokens | TBD | TBD | 9 | Pending |

D uses the three tasks with the highest median peak input in C, breaking ties by task ID. Compare D with C on that same subset. A, B and C rotate order across trials. Each run gets a fresh process, the same frozen target and only the question. All use anthropic/claude-haiku-5-5, 4,096 output tokens per call, up to 20 turns, no web tools and no prompt caching.

## Offline checks

- Bun 1.4.5. All 60 [manifest](manifest.json) file hashes, exact file set and [original task](tasks.json) hash matched the archived worktree. The V1 logging copy differs from the target agent in instrumentation. Its tools and context source match byte for byte. The runner records separate V2 source hashes, checks the target before and after trials and keeps the [six held-out rubrics](tasks-v2.json) outside the target. Held-out SHA-256 before execution was `1c1f7355e485bb40ed89409691f8456fa9b7955e15b3d9ff068c985b608d558b`.
- Type check passed. Tests passed 22/25. [actions.test.ts](../src/orbit/actions.test.ts#L113) hit EOF waiting for ready and [the streaming test](../src/orbit/actions.test.ts#L170) received undefined instead of done. [web.test.ts](../src/orbit/web.test.ts#L255) received undefined instead of Read. Reproduced with an isolated home. Cause unresolved. No fixes applied. These exercise the Orbit subprocess. The benchmark invokes the coding agent directly.
- [Offline replay](replay.ts) passed all 24 archived trials, 95 turns and 303 calls. The [mock smoke batch](logs/20261227-142052-b961tu36/) passed all four modes with two requests each, checking tool lists, navigation hints, cache settings, model, output limit, memory state and budget reports.
- [Calibration](calibrate.ts) reused V1 calls from both broad tasks and absent-redis. Counts below cover trials with edits in requests actually sent to the mock. Failed budget attempts are excluded from edits.

| Budget | Pruned | Compacted | Both | Budget stops |
|---:|---:|---:|---:|---:|
| 32,000 | 0/9 | 0/9 | 0/9 | 0/9 |
| 18,000 | 6/9 | 1/9 | 1/9 | 0/9 |
| 16,000 | 8/9 | 5/9 | 5/9 | 0/9 |
| 14,000 | 7/9 | 6/9 | 6/9 | 2/9 |
| 12,000 | 9/9 | 6/9 | 6/9 | 3/9 |
| 10,000 | 6/9 | 5/9 | 5/9 | 9/9 |

16,000 triggered both edits without any budget stops in calibration. Recorded responses cannot adapt to edited evidence. Live activation and fact retention remain unmeasured.

## Cost and grading plan

The [historical batch](BASELINE.md) cost an estimated $0.06739 and the gateway reported ₹7.2247 for 24 trials. Scaling by 135/24 gives $0.38 or ₹40.64 at historical average usage. A threefold usage scenario is $1.14 or ₹121.92. These are projections, without a guaranteed ceiling. Longer tool loops, larger requests, gateway prices and retries can change the total.

Grade shuffled final text with task and rubric before revealing the arm. Score correct, partial or wrong per the original rubric. Review claims and citations against frozen files and logs separately. Track candidate suggestions before a file's first read separately from repository map examples, search hits and successful reads. Distinguish repeated paths from repeated content ranges. Inspect compacted requests against prior results and later answers for lost facts and repeat reads. A missing answer alone cannot establish forgetting.

Three trials per task cannot establish stable rankings, rare failure rates, or generalization beyond this snapshot. A single trial shifts task accuracy by 33 percentage points. Selecting stress tasks from C also limits comparisons across arms. The held-out questions were designed from this snapshot and are not an independent sample of future repositories.
