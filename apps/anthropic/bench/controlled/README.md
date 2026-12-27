# Controlled Orbit evaluation

Run from apps/anthropic/bench. Requires the local V1 archive in logs, installed workspace dependencies, ripgrep, Python 3.11+ and Bun. Keep the original manifest, task set and grades. Do not run analyze.py against the original folder because its CLI writes metrics.

## Freeze and execute

`python3 -B controlled/batch.py freeze` creates a private batch under logs plus results/v2-<batch> and checks mock requests. Set D to logs/<batch> and O to results/v2-<batch>. The current snapshot driver targets exactly the original eight questions. Check provider rates and the account credential through the existing Orbit configuration before authorizing a paid run. The adapter's INR ceiling and pricing assumptions are experiment-specific. Validate them before reuse.

```sh
mkdir -p "$D/live"
python3 -B controlled/batch.py "$(basename "$O")"
```

The second command spends credits when there are pending trials. Reinvoking with the same result ID skips every recorded run and debits recorded charges or reservations. It stops on an exception. Check the last events.jsonl and run.json before resuming. A trial directory without run.json blocks resumption until its charges and state are reconciled. Do not delete attempts. A partially sent request may have been billed. Keep raw logs local and access restricted.

## Review and reproduce

```sh
python3 -B controlled/blind.py "$D"
python3 -B controlled/blind.py "$D" ANSWER_ID
python3 -B controlled/review.py "$O" '{"ANSWER_ID":{"grade":"correct"}}'
```

Use the original tasks.json and BASELINE.md. The diagnostic string checks can miss equivalent prose and can pass a mere catalog of names. Review the content, record a cause and review explanation on misses, and flag unsupported claims separately. Existing adjudications are never replaced by review.py. With review.json available, the following steps are offline.

```sh
python3 -B controlled/collect.py "$O"
python3 -B controlled/summarize.py "$O"
python3 -B controlled/charts.py "$O"
python3 -B controlled/tables.py "$O"
python3 -B controlled/audit.py "$O"
```

These regenerate the numeric appendix and trajectories. REPORT.md, SUMMARY.md and METHODS.md are authored separately. The release audit checks this experiment's observed invariants. For future runs with context edits, inspect surviving markers in each actual prepared request and adapt the retention audit. For failed transport or incomplete trials reconcile the partial usage, record infrastructure grades and review denominators before publishing. Do not interpret unavailable observations as zero.
