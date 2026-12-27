# Measured results

A is archived V1, B is retrieval and C is full. The denominator is 24 per arm. Blank or dashed comparisons have missing values or zero reference denominators. Times are seconds unless labelled Ms. INR is gateway spend. Rate changes are percentage points. Other changes are relative percentages. Ratios for retrieval are fractions and their changes are relative.

| Metric | V1 | Retrieval | Full | B vs A | C vs A | C vs B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| accuracy | 66.67 | 87.50 | 91.67 | +20.83 pp | +25.00 pp | +4.17 pp |
| weighted | 77.08 | 93.75 | 95.83 | +16.67 pp | +18.75 pp | +2.08 pp |
| correct | 16 | 21 | 22 | +31.25% | +37.50% | +4.76% |
| partial | 5 | 3 | 2 | -40.00% | -60.00% | -33.33% |
| wrong | 3 | 0 | 0 | -100.00% | -100.00% | — |
| partialPct | 20.83 | 12.50 | 8.33 | -8.33 pp | -12.50 pp | -4.17 pp |
| wrongPct | 12.50 | 0 | 0 | -12.50 pp | -12.50 pp | +0.00 pp |
| infrastructure | 0 | 0 | 0 | — | — | — |
| endToEnd | 66.67 | 87.50 | 91.67 | +20.83 pp | +25.00 pp | +4.17 pp |
| input | 401,815 | 550,729 | 677,285 | +37.06% | +68.56% | +22.98% |
| output | 54,418 | 62,476 | 65,011 | +14.81% | +19.47% | +4.06% |
| tokens | 456,233 | 613,205 | 742,296 | +34.41% | +62.70% | +21.05% |
| tokensPerCorrect | 28,514.56 | 29,200.24 | 33,740.73 | +2.40% | +18.33% | +15.55% |
| meanTokens | 19,009.71 | 25,550.21 | 30,929 | +34.41% | +62.70% | +21.05% |
| medianTokens | 14,765 | 16,966 | 17,829 | +14.91% | +20.75% | +5.09% |
| maxTokens | 60,217 | 117,849 | 183,720 | +95.71% | +205.10% | +55.89% |
| meanInput | 4,229.63 | 6,258.28 | 7,129.32 | +47.96% | +68.56% | +13.92% |
| uncached | 401,815 | 550,729 | 677,285 | +37.06% | +68.56% | +22.98% |
| cacheRead | 0 | 0 | 0 | — | — | — |
| cacheWrite | 0 | 0 | 0 | — | — | — |
| inr | 7.2247 | 9.2662 | 10.7610 | +28.26% | +48.95% | +16.13% |
| inrPerCorrect | 0.4515 | 0.4412 | 0.4891 | -2.28% | +8.33% | +10.85% |
| meanINR | 0.3010 | 0.3861 | 0.4484 | +28.26% | +48.95% | +16.13% |
| medianINR | 0.2213 | 0.2734 | 0.3197 | +23.54% | +44.47% | +16.94% |
| maxINR | 0.9538 | 1.6089 | 2.3498 | +68.69% | +146.37% | +46.05% |
| perAssistedINR | 0.3010 | 0.3861 | 0.4484 | +28.26% | +48.95% | +16.13% |
| seconds | 306.11 | 321.82 | 337.93 | +5.13% | +10.40% | +5.01% |
| secondsPerCorrect | 19.13 | 15.32 | 15.36 | -19.90% | -19.71% | +0.23% |
| meanSeconds | 12.75 | 13.41 | 14.08 | +5.13% | +10.40% | +5.01% |
| medianSeconds | 10.00 | 10.14 | 12.25 | +1.36% | +22.43% | +20.79% |
| p90 | 27.68 | 28.05 | 29.57 | +1.35% | +6.83% | +5.41% |
| p95 | 32.40 | 29.53 | 33.01 | -8.84% | +1.89% | +11.77% |
| requests | 95 | 88 | 95 | -7.37% | +0.00% | +7.95% |
| calls | 303 | 268 | 255 | -11.55% | -15.84% | -4.85% |
| meanCalls | 12.62 | 11.17 | 10.62 | -11.55% | -15.84% | -4.85% |
| peak | 14,814 | 22,986 | 26,342 | +55.16% | +77.82% | +14.60% |
| endTurn | 20 | 21 | 22 | +5.00% | +10.00% | +4.76% |
| truncations | 4 | 3 | 2 | -25.00% | -50.00% | -33.33% |
| turnLimits | 0 | 0 | 0 | — | — | — |
| budgetStops | 0 | 0 | 0 | — | — | — |
| toolErrors | 2 | 0 | 1 | -100.00% | -50.00% | — |
| invalid | — | 0 | 0 | — | — | — |
| empty | 0 | 0 | 0 | — | — | — |
| providerErrors | 0 | 0 | 0 | — | — | — |
| timeouts | 0 | 0 | 0 | — | — | — |
| repeatedFailures | 0 | 0 | 0 | — | — | — |
| repeatedRanges | 0 | 0 | 0 | — | — | — |
| repeatedLists | 0 | 0 | 2 | — | — | — |
| repeatedSearches | 0 | 0 | 0 | — | — | — |
| meanFirstToolMs | — | 1,561.94 | 1,548.55 | — | — | -0.86% |
| meanModelMs | 3,202.64 | 3,579.87 | 3,486.98 | +11.78% | +8.88% | -2.59% |
| meanIndexMs | — | 22.47 | 20.70 | — | — | -7.85% |
| meanPrepMs | — | 10.59 | 13.62 | — | — | +28.54% |
| meanToolTotalMs | — | 6.91 | 6.22 | — | — | -10.05% |
| meanFinalMs | 6,746.87 | 7,448.62 | 7,726.98 | +10.40% | +14.53% | +3.74% |
| modelSeconds | 304.25 | 315.03 | 331.26 | +3.54% | +8.88% | +5.15% |
| finalSeconds | 161.92 | 178.77 | 185.45 | +10.40% | +14.53% | +3.74% |
| precision | 0.74 | 0.88 | 0.93 | +19.28% | +26.37% | +5.94% |
| recall | 0.88 | 1 | 1 | +14.29% | +14.29% | +0.00% |
| candidateRecall6 | — | 0.78 | 0.78 | — | — | +0.00% |
| meanCallsBeforeEvidence | 5.56 | 1.42 | 1.50 | -74.50% | -73.00% | +5.88% |
| meanFirstEvidenceMs | — | 2,302.68 | 2,224.74 | — | — | -3.38% |
| allMarkers | 18 | 24 | 24 | +33.33% | +33.33% | +0.00% |
| pruned | — | 0 | 0 | — | — | — |
| compacted | — | 0 | 0 | — | — | — |
| maxEstimated | 15,015 | 22,450 | 26,394 | +49.52% | +75.78% | +17.57% |
| meanAbsoluteError | 307.38 | 519.28 | 529.06 | +68.94% | +72.12% | +1.88% |
| meanBias | -101.25 | -476.99 | -488.79 | +371.09% | +382.74% | +2.47% |
| hintEst | — | 42,362 | 45,593 | — | — | +7.63% |
| schemaEst | 13,680 | 57,992 | 84,930 | +323.92% | +520.83% | +46.45% |
| notesEst | — | 0 | 0 | — | — | — |
| incompleteAnswers | 5 | 3 | 2 | -40.00% | -60.00% | -33.33% |
| meanTTFT | — | — | — | — | — | — |
| notesCreated | — | 0 | 0 | — | — | — |


## Repetitions

C, P and W denote correct, partial and wrong. Each delta cell lists B vs A, C vs A and C vs B in order. Time, tokens and charges are summed over repetitions.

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


Ranges below show observed minima and maxima within a question. Calls and output caps are totals.

| Task | Arm | Consistency | Tokens | INR | Seconds | Calls | Caps |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| lookup-web | A | Consistently successful | 2,629 – 2,630 | 0.0331 – 0.0331 | 2.2880 – 2.6597 | 3 | 0 |
| lookup-web | B | Consistently successful | 5,384 – 5,405 | 0.0672 – 0.0684 | 2.6422 – 2.7151 | 3 | 0 |
| lookup-web | C | Consistently successful | 5,991 – 6,007 | 0.0728 – 0.0736 | 2.6115 – 2.7018 | 3 | 0 |
| lookup-tools | A | Consistently successful | 3,487 – 3,560 | 0.0541 – 0.0579 | 3.8017 – 4.0721 | 3 | 0 |
| lookup-tools | B | Consistently successful | 6,356 – 6,411 | 0.0880 – 0.0910 | 3.5147 – 3.9778 | 3 | 0 |
| lookup-tools | C | Consistently successful | 6,975 – 7,040 | 0.0942 – 0.0977 | 3.7512 – 3.9342 | 3 | 0 |
| trace-button | A | Consistently successful | 23,578 – 27,286 | 0.3473 – 0.3678 | 13.0686 – 14.7710 | 48 | 0 |
| trace-button | B | Consistently successful | 8,968 – 16,128 | 0.1472 – 0.2379 | 5.9914 – 8.0444 | 13 | 0 |
| trace-button | C | Consistently successful | 9,764 – 22,836 | 0.1625 – 0.3217 | 6.7957 – 10.8753 | 16 | 0 |
| trace-read | A | Consistently unsuccessful | 5,791 – 6,042 | 0.1032 – 0.1157 | 6.6856 – 7.4470 | 6 | 0 |
| trace-read | B | Consistently successful | 17,804 – 36,074 | 0.3089 – 0.5512 | 13.8360 – 21.1768 | 22 | 0 |
| trace-read | C | Consistently successful | 17,255 – 17,967 | 0.3091 – 0.3451 | 14.6009 – 17.1560 | 12 | 0 |
| architecture-agents | A | Consistently successful | 29,553 – 30,803 | 0.4952 – 0.5580 | 20.7864 – 27.2608 | 65 | 1 |
| architecture-agents | B | Unstable | 26,055 – 28,951 | 0.4526 – 0.5449 | 18.5307 – 26.4175 | 53 | 2 |
| architecture-agents | C | Consistently successful | 32,296 – 41,225 | 0.5692 – 0.6715 | 23.0593 – 26.9836 | 55 | 0 |
| architecture-workspaces | A | Unstable | 39,362 – 60,217 | 0.7018 – 0.9538 | 27.6762 – 33.2568 | 116 | 3 |
| architecture-workspaces | B | Mostly successful | 54,584 – 117,849 | 0.8756 – 1.6089 | 28.0487 – 40.3744 | 121 | 1 |
| architecture-workspaces | C | Unstable | 73,147 – 183,720 | 1.0728 – 2.3498 | 29.5658 – 41.2442 | 113 | 2 |
| absent-redis | A | Consistently successful | 19,267 – 28,748 | 0.3000 – 0.4182 | 12.5573 – 15.7629 | 59 | 0 |
| absent-redis | B | Consistently successful | 28,226 – 40,172 | 0.3970 – 0.5455 | 12.2318 – 15.8384 | 47 | 0 |
| absent-redis | C | Consistently successful | 29,335 – 44,425 | 0.4086 – 0.5861 | 13.6161 – 16.3401 | 47 | 0 |
| cut-lock | A | Consistently unsuccessful | 10,059 – 10,263 | 0.1307 – 0.1427 | 4.5632 – 5.8748 | 3 | 0 |
| cut-lock | B | Consistently successful | 10,441 – 10,576 | 0.1525 – 0.1593 | 5.9625 – 6.7785 | 6 | 0 |
| cut-lock | C | Consistently successful | 11,313 – 11,520 | 0.1592 – 0.1698 | 6.1665 – 6.6643 | 6 | 0 |


## File retrieval

Values in a triplet follow A / B / C. Top 6 is initial canonical file recall for both live arms.

| Question | Top 6 | Precision | Recall | All passages (of 3) | Calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| lookup-web | 1 | 1 / 1 / 1 | 1 / 1 / 1 | 3 / 3 / 3 | 3 / 3 / 3 |
| lookup-tools | 1 | 1 / 1 / 1 | 1 / 1 / 1 | 3 / 3 / 3 | 3 / 3 / 3 |
| trace-button | 0.67 | 0.66 / 0.94 / 0.87 | 1 / 1 / 1 | 3 / 3 / 3 | 48 / 13 / 16 |
| trace-read | 1 | 0 / 0.62 / 1 | 0 / 1 / 1 | 0 / 3 / 3 | 6 / 22 / 12 |
| architecture-agents | 0.30 | 0.83 / 0.90 / 0.91 | 1 / 1 / 1 | 3 / 3 / 3 | 65 / 53 / 55 |
| architecture-workspaces | 0.30 | 0.70 / 0.72 / 0.78 | 1 / 1 / 1 | 3 / 3 / 3 | 116 / 121 / 113 |
| absent-redis | 1 | 0.69 / 0.83 / 0.88 | 1 / 1 / 1 | 3 / 3 / 3 | 59 / 47 / 47 |
| cut-lock | 1 | 1 / 1 / 1 | 1 / 1 / 1 | 0 / 3 / 3 | 3 / 6 / 6 |


## Paired bootstrap

| Paired metric | B vs A | C vs A | C vs B |
| --- | ---: | ---: | ---: |
| accuracy | -12.5 to +58.3 | +0.0 to +62.5 | -12.5 to +25.0 |
| tokens | -12.9 to +91.8 | +9.4 to +111.6 | -7.4 to +37.4 |
| seconds | -18.3 to +42.6 | -8.1 to +39.1 | -2.1 to +13.1 |
| inr | -8.5 to +81.8 | +9.1 to +86.6 | -5.3 to +28.4 |
| calls | -42.0 to +21.4 | -40.8 to +3.5 | -17.7 to +5.7 |
| tokensPerCorrect | -46.3 to +50.1 | -38.3 to +81.2 | -14.8 to +49.9 |
| inrPerCorrect | -46.0 to +40.9 | -38.8 to +56.4 | -16.0 to +42.4 |


## Misses

| Trial | Grade | Cause | Observation |
| --- | ---: | ---: | ---: |
| A-architecture-workspaces-2 | partial | Output token exhaustion | Historical grade |
| A-architecture-workspaces-3 | partial | Output token exhaustion | Historical grade |
| A-cut-lock-1 | partial | Insufficient evidence retrieval | Historical grade |
| A-cut-lock-2 | partial | Insufficient evidence retrieval | Historical grade |
| A-cut-lock-3 | partial | Insufficient evidence retrieval | Historical grade |
| A-trace-read-1 | wrong | Retrieval failure | Historical grade |
| A-trace-read-2 | wrong | Retrieval failure | Historical grade |
| A-trace-read-3 | wrong | Retrieval failure | Historical grade |
| B-architecture-agents-1 | partial | Output token exhaustion | Covers both turn caps but cuts off before the no-call stopping rule. Borderline if turn caps alone are accepted. |
| B-architecture-workspaces-1 | partial | Output token exhaustion | Cuts off in build exclusions before dev, button usage and the four web/UI preset assignments. |
| C-architecture-workspaces-2 | partial | Output token exhaustion | Describes the preset catalog but stops mid-import before completing web and UI ESLint assignments. Same criterion as workspace V1 trial 3. |
| B-architecture-agents-3 | partial | Output token exhaustion | Gives both stop conditions but cuts off before explaining Google response steps and per-call function results. |
| C-architecture-workspaces-3 | partial | Output token exhaustion | Lists both preset names but stops within the react-internal definition without the two consumer assignments. |


## Figures

![accuracy](charts/accuracy.svg)

![cost](charts/cost.svg)

![failures](charts/failures.svg)

![grades](charts/grades.svg)

![growth](charts/growth.svg)

![latency](charts/latency.svg)

![tasks](charts/tasks.svg)

![tokens](charts/tokens.svg)

![tools](charts/tools.svg)

![tradeoff](charts/tradeoff.svg)
