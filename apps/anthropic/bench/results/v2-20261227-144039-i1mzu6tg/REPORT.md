# Orbit on the original eight questions

27 December 2026 · AICredits · anthropic/claude-haiku-5-5 · frozen project 7565659 · current harness e7b3b26

[Summary](SUMMARY.md) · [Measured results and figures](DATA.md) · [Protocol and definitions](METHODS.md) · [Comparison CSV](comparison.csv) · [Reproduction](../../controlled/README.md)

## A. Executive summary

**The current harness reliably reached evidence that V1 missed. Its remaining scored failures were all incomplete answers.** Full answered 22 of 24 correctly, up six from V1. Retrieval answered 21 correctly. On these eight questions, the best result for strict quality came with 62.7% more tokens, 49.0% higher charges and 10.4% longer total runtime than the archive.

The controlled portion comprised 48 paid sessions and 183 distinct responses. Gateway charges totaled **₹20.0272**, leaving ₹9.9728 under the ₹30 cap. No V1 reruns, substitutions, dropped live trials, transport failures or selective retries. Every expected historical value matched. The historical time was 306.10656 seconds and cost was ₹7.224685 before rounding. The fixture included V1 worktree changes. A fresh checkout would have changed the test.

| Metric | A · V1 | B · Retrieval | C · Full | B vs A | C vs A | C vs B |
|---|---:|---:|---:|---:|---:|---:|
| Strict accuracy (%) | 66.67 | 87.50 | 91.67 | +20.83 pp | +25.00 pp | +4.17 pp |
| Weighted score (%) | 77.08 | 93.75 | 95.83 | +16.67 pp | +18.75 pp | +2.08 pp |
| Correct | 16 | 21 | 22 | +31.25% | +37.50% | +4.76% |
| Partial | 5 | 3 | 2 | -40.00% | -60.00% | -33.33% |
| Wrong | 3 | 0 | 0 | -100.00% | -100.00% | — |
| Input tokens | 401,815 | 550,729 | 677,285 | +37.06% | +68.56% | +22.98% |
| Output tokens | 54,418 | 62,476 | 65,011 | +14.81% | +19.47% | +4.06% |
| Total tokens | 456,233 | 613,205 | 742,296 | +34.41% | +62.70% | +21.05% |
| Tokens per correct | 28,514.56 | 29,200.24 | 33,740.73 | +2.40% | +18.33% | +15.55% |
| Total INR | 7.2247 | 9.2662 | 10.7610 | +28.26% | +48.95% | +16.13% |
| INR per correct | 0.4515 | 0.4412 | 0.4891 | -2.28% | +8.33% | +10.85% |
| Mean seconds | 12.75 | 13.41 | 14.08 | +5.13% | +10.40% | +5.01% |
| Median seconds | 10.00 | 10.14 | 12.25 | +1.36% | +22.43% | +20.79% |
| P95 seconds | 32.40 | 29.53 | 33.01 | -8.84% | +1.89% | +11.77% |
| Model requests | 95 | 88 | 95 | -7.37% | +0.00% | +7.95% |
| Tool calls | 303 | 268 | 255 | -11.55% | -15.84% | -4.85% |
| Mean tool calls | 12.62 | 11.17 | 10.62 | -11.55% | -15.84% | -4.85% |
| Peak input | 14,814 | 22,986 | 26,342 | +55.16% | +77.82% | +14.60% |
| Output caps | 4 | 3 | 2 | -25.00% | -50.00% | -33.33% |
| Budget stops | 0 | 0 | 0 | — | — | — |
| Tool errors | 2 | 0 | 1 | -100.00% | -50.00% | — |

Peak is provider input for one request. Accuracy and weighted scores are percentages. Strict and end-to-end accuracy coincide here. Every trial used tools. The archive was measured four days earlier. Gateway latency, backend model revisions, routing, SDK retries and different instrumentation remain possible confounders. The preflight price list understated actual live rates by 10%. Billing used observed INR, as detailed in [Methods](METHODS.md).

![Task success by arm](charts/tasks.svg)

### How stable is the ranking?

The unit of generalization is the question. A paired, eight-cluster bootstrap gave 95% intervals of −12.5 to +58.3 percentage points for B vs A, 0 to +62.5 for C vs A and −12.5 to +25 for C vs B. The latter includes a material loss as well as a gain. The one-answer margin is especially fragile. Accepting B's first agent comparison on turn limits alone would tie B and C. Its omission of the no-call rule is why it received partial credit. Conversely B's third workspace response got credit for the required dev settings despite contradicting itself about which apps implement dev. The original rubric separates such claims from coverage. [Review decisions](review.json) and [all failures](failures.json) preserve these judgments.

## B. Context engineering

### Discovery, inspection and use

All 60 archived files matched. The index included 52 text files and every canonical source. [Evidence](evidence.json) records source lines and expected facts. First-request candidate recall averaged **78.33%** in both live arms. The shape of that number matters. Five tasks had full initial coverage, button tracing had two of three, and each broad task had three of ten. A six-item list cannot cover ten files. On the agent comparison neither agent.ts was a top-six suggestion. The model still found both. The map and candidates were bundled, so their individual causal effects remain unknown.

| Stage | V1 | Retrieval | Full |
|---|---:|---:|---:|
| Mean relevant share of content paths | 73.54% | 87.73% | 92.94% |
| Mean canonical file recall | 87.5% | 100% | 100% |
| Trials with all required passage markers | 18 | 24 | 24 |
| Mean calls before first marker, hits only | 5.56 | 1.42 | 1.50 |
| Approximate first evidence, seconds | unavailable | 2.30 | 2.22 |
| Correct answers | 16 | 21 | 22 |

The archive's first-hit mean covers only 18 successful searches for evidence. File recall overstates access on the lockfile. Opening a path gave V1 file credit while the requested passage remained hidden. Marker coverage captures that difference. Negative claims such as Redis absence and broad architecture questions have multiple valid verification paths. These metrics describe coverage of a reference set, without imposing a mandatory trajectory on grading.

### Prompt, history and edits

The system digest matched across the three arms. Its serialized size was approximately 578 tokens. The V2 map alone was about 240. Tool definitions grew from 144 to 659 to 894 estimated tokens. Mean actual opening input grew from 1,100.5 to 2,385.9 to 2,700.9. Navigation hints occupied an estimated 42,362 tokens across B and 45,593 across C. Repeatedly sending tool-result blocks accounted for an estimated 212,744 / 233,814 / 285,096 tokens across A / B / C. These estimates include serialization, overlap other components, and must not be added to billed totals.

C used 32,000 working tokens less 4,096 for output and 1,024 for safety, leaving **26,880 estimated input**. The high-water mark was 26,394 estimated (98.19%) and 26,342 measured. Mean signed estimate errors were −477 tokens in B and −489 in C, with mean absolute errors of 519 and 529. The highest observed estimate did not breach the limit. Pruning operations, replacements, compacted exchanges, retained placeholders, tokens removed and budget stops were all zero. Raw prepared and final context therefore matched for every send, a 0% reduction. Retention and loss after compaction are unmeasured.

**Compaction was not exercised by this benchmark.**

![Context growth](charts/growth.svg)

### Session memory

C recorded 255 automatic observations, including one failed call. No update_notes or read_notes calls occurred. There were no saved notes, cited evidence IDs, duplicate notes, injected notes or final note references. No avoided retrieval can be attributed to notes. The manager injects recent session data only once at least one note exists. Neither live arm repeated an identical file range.

All 24 matched first requests had identical model, system and messages. The only difference was the two additional note schemas. Each cost **315 actual input tokens**, or 7,560 extra across C's first turns alone. Across all C requests the schema difference is approximately 22,325 tokens by the local estimator. These tasks show overhead without demonstrated note use. They do not test whether notes help long-running sessions. C's additional correct answer cannot be attributed to pruning, compaction or note recall.

## C. Failure analysis

| Primary cause among incomplete or wrong trials | V1 | Retrieval | Full |
|---|---:|---:|---:|
| Retrieval failure | 3 | 0 | 0 |
| Insufficient evidence beyond file cutoff | 3 | 0 | 0 |
| Output token exhaustion | 2 | 3 | 2 |
| Infrastructure, provider or harness termination errors | 0 | 0 | 0 |

The stopping events and missing facts are observable. More budget might have helped, but completion after a hypothetical continuation is unknown. Four V1 answers hit the output cap, including two graded correct. All five live capped answers were partial. V2 records the stop in AgentState. The runAgent loop returns available text on any non-tool stop. There is no automatic continuation. No empty answers, maximum-turn failures, provider errors, timeouts or invalid live tool arguments occurred.

**Source trace.** All three V1 attempts read root AGENTS.md and README.md and dismissed the implementation. V2 ranked the target agent, tools and contex files first, second and fourth. All six opened them and explained canonicalization, clipping, errors, order and grouped results with matching IDs. [Full trial 1](trajectories/full/trace-read-1.json) read tools and agent, listed the app, then read contex. [Retrieval trial 1](trajectories/retrieval/trace-read-1.json) also inspected the Google implementation, spending ten calls instead of four. File order does not prove how the model reasoned about imports.

**Lockfile.** V1 read only the first 12,000 UTF-16 units. In all six live trials the first tool searched bun.lock for yocto-queue. Line 586 was a dependency reference. Line 672 held the standalone entry beginning at offset 66,978. The excerpt cut off the integrity value. Each model then independently requested offset 66,900 and limit 400. All supplied version 0.1.0 and the exact full digest. The [trajectory](trajectories/retrieval/cut-lock-1.json) shows why literal search plus offset reading is the strongest directly demonstrated capability. Neither the offset nor tool sequence appeared in the prompt.

**Answer synthesis.** In [Full workspace trial 3](trajectories/full/architecture-workspaces-3.json), the model first inspected root orchestration and manifests, then listed packages. On turn 3 it retrieved both consumers' TypeScript and ESLint choices. By turn 5 it had the page import and every reference marker. It made 12 further calls over turns 6–10, including unrelated READMEs and a search for buildSystemPrompt. Request 11 hit 4,096 output tokens midway through a preset description. Neither ESLint assignment was delivered. The trial consumed 183,720 tokens and ₹2.3498. The output cap is confirmed. Extra exploration is a plausible cost driver, with no proof that it caused truncation.

In [Retrieval agent trial 3](trajectories/retrieval/architecture-agents-3.json), the agent navigated to both apps, retrieved all eight source files by turn 3, then stopped mid-Google history explanation on turn 4. This is a new regression on a question V1 passed three times. [Full workspace trial 1](trajectories/full/architecture-workspaces-1.json) recovered from trying web's nonexistent .mjs ESLint path by opening the .js file. That was the only live tool error. The two archived errors were directory probes into excluded dependencies.

## D. Efficiency and task-level changes

Each grade triplet follows repetition order. Delta triplets are B vs A / C vs A / C vs B. C means correct, P partial and W wrong.

| Task | A | B | C | Tokens Δ% | INR Δ% | Time Δ% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| lookup-web | C C C | C C C | C C C | +105.1 / +128.2 / +11.3 | +104.6 / +121.6 / +8.3 | +9.1 / +7.4 / -1.5 |
| lookup-tools | C C C | C C C | C C C | +80.9 / +98.7 / +9.8 | +59.0 / +70.8 / +7.4 | -2.7 / -2.6 / +0.1 |
| trace-button | C C C | C C C | C C C | -56.3 / -29.0 / +62.4 | -50.7 / -25.9 / +50.4 | -51.8 / -32.4 / +40.3 |
| trace-read | W W W | C C C | C C C | +355.5 / +198.4 / -34.5 | +295.2 / +199.3 / -24.3 | +146.2 / +123.2 / -9.4 |
| architecture-agents | C C C | P C P | C C C | -8.1 / +26.3 / +37.5 | -4.1 / +17.4 / +22.5 | -5.8 / -0.4 / +5.7 |
| architecture-workspaces | C P P | P C C | C P P | +62.3 / +123.7 / +37.8 | +42.2 / +84.3 / +29.7 | +5.0 / +11.2 / +6.0 |
| absent-redis | C C C | C C C | C C C | +47.7 / +57.0 / +6.2 | +36.2 / +44.4 / +6.0 | +2.5 / +10.5 / +7.9 |
| cut-lock | P P P | C C C | C C C | +3.6 / +12.9 / +9.0 | +14.4 / +22.4 / +6.9 | +27.2 / +26.7 / -0.4 |

- **Web scripts and tool lookup.** All arms made one file read per trial. Larger initial requests and repeated schemas explain much of the overhead on both tasks. No quality headroom remained.
- **Button.** V1 used 48 calls, including 22 listings. B and C used 13 and 16 calls with no listings. Both correctly resolved the export even though the UI manifest was missing from the initial six. This is the clearest efficiency improvement.
- **Read trace.** V1's short trajectory was wrong. The extra spend bought actual source inspection. C made 12 calls across three trials versus B's 22 and reached the same score.
- **Agent architecture.** B lost two completions to the output cap, covering only one of three completely. C matched V1's three with higher input cost.
- **Workspace architecture.** B gained one correct answer. C tied V1 and spent 332,385 tokens on this question alone, 44.8% of its total. The 91,246-token difference on this question accounts for 70.7% of the total C minus B gap. Even removing this question as a sensitivity check leaves C at 409,911 tokens versus B at 372,066. All headline results retain it.
- **Redis.** Both V2 arms cut 59 calls to 47 while sending more tokens. Additional negative searches can reasonably support the absence claim. Reading agent.ts alone would satisfy the positive implementation markers without ruling out every alternative store.
- **Lockfile.** One extra call per trial bought complete verification for modest total token increases. V1's single clipped read was cheaper and incomplete.

Per correct answer, V1 / B / C consumed **28,515 / 29,200 / 33,741 tokens**, **₹0.4515 / ₹0.4412 / ₹0.4891** and **19.13 / 15.32 / 15.36 seconds**. B's cost advantage over A is small. The paired interval for that change spans −46.0% to +40.9%. V1 was fastest by total and median duration. B won on P95 and seconds per success.

B and C reduced listings to 59 and 50 from 93. They executed 27 and 26 content searches. File-name search ran zero and four times. No identical search repeated. C repeated two directory listings. Distinct reads outside the designated relevant sets fell from 60 to 34 to 25, summed within trials. B and C nevertheless made 52 and 56 calls in turns after all reference markers first appeared. Those counts include legitimate verification, particularly on Redis. They identify where to review possible excess exploration.

Timed SDK calls consumed 97.9% and 98.0% of B and C elapsed time. Final requests alone took 178.77 and 185.45 seconds. Average indexing was 22.47 and 20.70 ms per task. All context builds together averaged 10.59 and 13.62 ms per task. The main latency bottleneck is model service time, particularly final generation. Nonstreaming measurements cannot split queueing, network, prefill and decoding. The main quality bottleneck is fitting required facts into the output. The main input-cost risk is repeated history on long explorations.

![Spend and accuracy](charts/tradeoff.svg)

## E. Ranked engineering priorities

These are proposed experiments. No production behavior was changed.

| Priority | Evidence and files | Change and expected effect | Difficulty and evaluation |
|---|---|---|---|
| 1. Cover requested facts first | Five live partials with full evidence. src/contex.ts and src/agent/agent.ts | Put a short answer to each requested subquestion before optional background. Add one bounded continuation for detected incomplete output, respecting remaining turns and spend. | Medium. Test concise ordering alone, recovery alone and both. Measure required-fact completion, duplicate text and marginal cost per rescued answer. |
| 2. Stop broad exploration sooner | Full workspace trial 3 made 12 calls after coverage. src/ContextManager/manager.ts and src/agent/state.ts | Track outstanding user requirements and cite supporting results before deciding to explore more. Preserve explicit negative verification. | Medium–high. Compare post-coverage calls, false early stops, recall and cost on broad and false-premise tasks. |
| 3. Make note tools conditional | 315 billed opening tokens and zero uses. src/tools/index.ts and src/memory/session.ts | Gate note schemas by task horizon or explicit session mode. Reduce short-task overhead while preserving a long-session option. | Low–medium. Hold budgeting constant, vary note exposure only and measure delayed recall plus charged input. |
| 4. Reduce repeated navigation context | B and C sent roughly 42k and 46k estimated hint tokens. src/ContextManager/manager.ts and src/retrieval/repository.ts | Test a first-turn map with later changes only. Diversify broad-task suggestions across workspaces and prioritize unverified imports. | Medium. Track first-hit time, Recall@6, wrong-path probes, billed prompt tokens and source-trace regressions. |
| 5. Validate budget behavior under pressure | Full peaked near 98% of its estimated allowance. Mean underestimation was 489 tokens. src/ContextManager/budget.ts and src/agent/state.ts | Calibrate the safety reserve on held-out requests and log which evidence IDs survive edits. Validate recovery before tuning compaction. | Medium. Measure upper-tail estimation error, lost facts, recovery calls and budget stops under forced edits. |

## F. Next experiment

Start V3 with the two broad tasks plus unseen variants on several repositories. Randomize within task and use a concurrent-in-time retrieval control, maintaining sequential requests. Use a fixed 4,096-token cap first. Compare baseline, coverage-first, bounded continuation and both together. Freeze fact lists, acceptable alternative sources, contradiction rules and a spending guard before generation. Increase the number of unique questions before adding repetitions.

Then run long-horizon sessions where a fact found early matters after distractors. Cross notes on/off with edits on/off at 32k and a calibrated lower stress budget. Record evidence before and after every edit, distinguish retained references from available passages, and require a later answer or reread to demonstrate use. Test map-only, ranking-only and search variants independently. Keep caching and semantic retrieval for separate experiments with cold and warm conditions. The present suite cannot establish their value.

## Verdict

1. **Full** had the highest strict accuracy, 22/24. Its one-answer lead over B is uncertain.
2. **V1** used the fewest total tokens and tokens per correct answer. B led the two live arms.
3. **Retrieval** had the lowest cost per correct answer. V1 had the lowest total bill.
4. **V1** was fastest overall. Retrieval had the best P95 and time per correct answer.
5. **Literal search with offset-based reading** has the clearest direct evidence of benefit. Source navigation achieved an equally large strict gain.
6. **Always offering notes** added measurable overhead without demonstrated use on this workload. Compaction remains untested.
7. **Implement and evaluate coverage-first answers and bounded output recovery** before adding more retrieval features.

The live source and fixture hashes remained fixed. During execution the surrounding working tree began showing 20 deleted apps/web files. The evaluation did not modify or restore them. They remained present in the verified isolated fixture.
