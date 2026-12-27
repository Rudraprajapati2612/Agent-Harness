# Orbit evaluation · 27 December 2026

**Full had the highest observed accuracy. Retrieval was the least expensive way to get a correct answer.** The full arm won by one answer over Retrieval. Neither used less total time, money or tokens than V1.

| Across 24 attempts | V1 archive | V2 Retrieval | V2 Full |
|---|---:|---:|---:|
| Correct / partial / wrong | 16 / 5 / 3 | 21 / 3 / 0 | 22 / 2 / 0 |
| Strict accuracy | 66.67% | 87.50% | 91.67% |
| Tokens per correct answer | 28,515 | 29,200 | 33,741 |
| INR per correct answer | 0.4515 | 0.4412 | 0.4891 |
| Seconds per correct answer | 19.13 | 15.32 | 15.36 |
| Total tokens | 456,233 | 613,205 | 742,296 |
| Gateway spend | ₹7.2247 | ₹9.2662 | ₹10.7610 |
| Elapsed seconds | 306.11 | 321.82 | 337.93 |

48 new sessions, 183 fresh responses, ₹20.0272 in gateway charges against ₹30 authorized. No reruns or dropped live trials. Both arms went 6/6 on the two historical retrieval misses. All five live partial answers reached the output limit with evidence already available.

**Prioritize coverage of required facts before elaboration and test bounded recovery on truncation.** Neither notes tool was called. Compaction was not exercised by this benchmark. The additional 315 provider input tokens on each matched opening request are attributable to offering note tools. One extra correct answer cannot establish a memory benefit.

[Engineering report](REPORT.md) · [Full tables and 10 figures](DATA.md) · [Protocol](METHODS.md) · [Per-trial records](task-results.json) · [Spend ledger](ledger.json)
