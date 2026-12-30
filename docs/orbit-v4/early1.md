I'll answer from the source already read. Scope: I read `tools/web_search/{http,web,github,firecrawl}.ts`, `orbit/web.ts`, `orbit/web.test.ts` (lines 1–162 of 363), `tools/index.ts`, `tools/core/define-tool.ts`, and `orbit.ts` lines 1–179 of 625. I have not read the rest of `orbit.ts` (where `turn` dispatches `web_fetch`/`web_search` and handles the final answer), `tools/core/executor.ts`, `tools/core/format.ts`, the remainder of `web.test.ts` (163–363), or `agent/agent.ts`. Those gaps are called out below.

## 1. Complete execution flow

1. **Submit.** A task string enters `turn(id, text, signal)` at `apps/anthropic/src/orbit.ts:62`.
2. **Credentials.** `credentials()` is called at `orbit.ts:72` (its source is not read).
3. **Classification.** `intent(task)` at `orbit/web.ts:42–59` extracts URLs with a regex, strips trailing punctuation, and sets `search` if a search phrase matches. It sets `local` if a workspace phrase matches. `external = (url || search) && !local && !task.startsWith("!")`. `orbit.ts:73–74` uses the result.
4. **Registry.** `orbit.ts:76` calls `orbitRegistry(external, {signal, authorize, …})`. `orbit/web.ts:25–40` calls `createRegistry({web, search, local: !external, …})`. `createRegistry` in `tools/index.ts:8–36` registers local file tools only when `local` is true. It registers `web_search` only when `search` is true, and `web_fetch` whenever `web` is true.
5. **Pre-fetch URL check.** `orbit.ts:168–178` runs `publicURL` on each routed URL when `external` is true or the URL contains a credential-like marker. On failure it returns a fixed error message.
6. **Authorize hook.** `orbit.ts:78–109` runs before each outbound request. It redacts the value, rejects credential-containing values, and enforces that the first fetch matches the user URL exactly (GitHub trailing-slash tolerated). For non-external turns it asks the approval gate.
7. **Tool definitions.** `defineTool` at `tools/core/define-tool.ts:20–39` converts the zod schema to JSON Schema and exposes `executeResult`, which parses input through the schema before `execute`.
8. **Web tools.** `webTools(options)` at `tools/web_search/web.ts:93–197` builds two tools with a per-turn Map cache, a budget of 20 requests (`web.ts:96–103`), and the `authorize` call before each network step.
9. **`web_fetch.execute`.** `web.ts:144–194`: `publicURL` → cache key → `authorize` → `timed(async s => (await github(...)) ?? (await extract(await read(u,s))))` → cache store → paging by 12,000 characters with surrogate-pair safety (`web.ts:161–168`) → JSON result.
10. **`web_search.execute`.** `web.ts:112–133`: cache by query+limit → `authorize` → budget charge → `timed(searchWeb(...))` → JSON results.
11. **Search provider.** `searchWeb` in `firecrawl.ts:3–63` calls `https://api.firecrawl.dev/v2/search` with `redirect: "error"`, bearer key, 1 MB cap, and per-URL re-validation with `publicURL` and dedup.
12. **GitHub branch.** `github()` at `github.ts:30–191` runs before the generic path and returns `undefined` for non-GitHub hosts (`github.ts:37`). It calls `api.github.com` via `read` and produces profile, repo, README, file, directory, issue, or PR documents.
13. **Generic fetch.** `readPublic` → `once` in `http.ts:154–162` and `http.ts:69–152`: DNS lookup, `publicAddress` check on every resolved address, connect to a numeric IP with SNI set to the hostname, content-type allowlist, 2 MB cap, manual redirects (max 4).
14. **Timeout.** `timed` at `http.ts:164–194` (15 s default) combines `AbortSignal.timeout` with the parent signal and maps aborts to `WebError`.
15. **HTML extraction.** `extract` at `web.ts:14–82` uses HTMLRewriter to strip noise elements, capture `main,article` text (falling back to `body`), take the title, and collect up to 16 links.
16. **Error propagation.** `WebError` (`http.ts:7`) messages are returned to the model via `executeCall`. The executor catches `WebError` and turns it into `isError` results (`tools/core/executor.ts:2` imports it; body not read).
17. **Final answer.** The model's final text is produced by `runAgent` (`orbit.ts` imports it at line 10). That loop and the `done`/`error` emission are in the unread part of `orbit.ts` (lines 180–625).

## 2. Function-level responsibility table

| Function | Location | Responsibility |
|---|---|---|
| `intent` | `orbit/web.ts:42–59` | URL extraction, search/local phrase classification, external flag |
| `webConfig` | `orbit/web.ts:5–23` | Reads `AGENT_WEB`, `FIRECRAWL_API_KEY` |
| `orbitRegistry` | `orbit/web.ts:25–40` | Assembles registry; passes key `FIRECRAWL_API_KEY` and token `GITHUB_TOKEN` |
| `diagnostics` | `orbit/web.ts:61–96` | Probes GitHub rate limit with 2.5 s timeout |
| `createRegistry` | `tools/index.ts:8–36` | Gates local vs web vs search vs memory tools |
| `defineTool` | `tools/core/define-tool.ts:20–39` | Schema → definition; parse-then-execute |
| `webTools` | `tools/web_search/web.ts:93–197` | Tool definitions, per-turn cache, 20-request budget, authorize hook |
| `extract` | `web.ts:14–82` | HTML → title/text/links |
| `publicAddress` | `http.ts:8–16` | IP is unicast; blocks metadata IP 168.63.129.16; IPv6 limited to 2000::/3 |
| `publicURL` | `http.ts:18–45` | Scheme, host, port, credentials, length, sensitive query keys, strips hash |
| `checkStatus` | `http.ts:55–67` | Maps 429/403/401/other to `WebError` |
| `once` | `http.ts:69–152` | DNS lookup, IP validation, pinned connect, redirect/status/type/size handling |
| `readPublic` | `http.ts:154–162` | Redirect loop, max 4 hops |
| `timed` | `http.ts:164–194` | Timeout/cancel race; error normalization |
| `github` | `github.ts:30–191` | GitHub-specific retrieval |
| `searchWeb` | `firecrawl.ts:3–63` | Firecrawl search call, size cap, result validation |
| `executeCall` | `tools/core/executor.ts` | Not read |

## 3. GitHub retrieval vs ordinary website retrieval

| Aspect | GitHub (`github.ts`) | Ordinary site (`http.ts` + `web.ts:extract`) |
|---|---|---|
| Entry | Called first in `web.ts:153`; returns `undefined` to fall through | Fallback `?? extract(read(u,s))` at `web.ts:153–154` |
| Transport | Always `read` against `https://api.github.com` (`github.ts:51`) | Direct URL via `readPublic` |
| Auth | `Authorization: Bearer` only when `origin === https://api.github.com` and a token exists (`http.ts:81,87`) | Never sends a token |
| Content | JSON → structured text (`github.ts:84–97`, `120–190`) | HTML → text via HTMLRewriter (`web.ts:39–70`); plain/markdown/json passed through |
| Pagination | Profile pages of 100 repos; `nextPage` from Link header or count (`github.ts:98–106`) | Character offset paging only |
| Private repos | Rejected: `r.private !== false` throws (`github.ts:121–122`) | No equivalent check |
| Path validation | `file` requires ref and rejects `.`/`..`/separators (`github.ts:142–148`); repo name regex (`github.ts:111`) | Generic `publicURL` only |
| Size | Directory cap 80 entries (`github.ts:170`); binary rejected (`github.ts:180`) | 2 MB cap (`http.ts:53,122–134`) |
| Errors | 404 on bare repo → metadata-only document (`github.ts:157–167`) | Any non-2xx → `WebError` |
| Rate limit | `checkStatus` 429/403 with headers (`http.ts:55–62`); diagnostics probe (`orbit/web.ts:61–96`) | Same `checkStatus` |

GitHub-specific tests: `orbit/web.test.ts:112–162` covers profile pagination, repo+README, file blob, issue, PR. Coverage of org, rate limit, private rejection, and binary rejection is not verified in the read portion (163–363 unread).

## 4. Five edge cases and test status

1. **SSRF / DNS rebinding and private IPs.** Connect pinned to validated numeric address (`http.ts:75–98`), all resolved addresses must be public (`http.ts:77`). **Tested?** The read portion of tests imports `publicAddress`/`publicURL` (`web.test.ts:6–13`) but I did not read the assertions; **partially verified / unconfirmed.**
2. **Redirect to non-HTTPS or to a private host.** Each hop re-runs `publicURL` (`http.ts:106`); GitHub API redirects are refused (`http.ts:107`). Hop limit 4 (`http.ts:156`). **Tested?** Not confirmed in read lines.
3. **Oversized response.** Declared `content-length` check (`http.ts:122`) and streaming cap (`http.ts:127–132`); Firecrawl streaming cap (`firecrawl.ts:31–34`). **Tested?** Not confirmed.
4. **Timeout vs. parent abort.** `timed` distinguishes "timed out" from "cancelled" (`http.ts:176`). **Tested?** Not confirmed; `timed` is imported at `web.test.ts:9`.
5. **Credential leakage into URLs/queries.** `publicURL` rejects sensitive query keys (`http.ts:36–38`); `authorize` redacts values (`orbit.ts:79`); tokens only sent to api.github.com (`http.ts:87`). **Tested?** Imports suggest a test, but assertions are unread.

Also noted: `authorize` runs only for `web_fetch`/`web_search` entry points; the per-turn budget of 20 requests (`web.ts:96–103`) counts only `read` and search calls.

## 5. Three performance opportunities

1. **Cache across turns.** `docs` and `searches` Maps (`web.ts:94–95`) are created per `webTools()` call, so every turn refetches the same GitHub profile/README. A bounded TTL cache keyed by normalized URL would avoid repeated API calls and conserve the GitHub rate limit.
2. **Parallel GitHub sub-requests.** `github()` issues `get(base)` then `get(README)` sequentially (`github.ts:120`, `151`); profile fetch then repo list is also serial (`github.ts:55`, `57`). Independent calls can be `Promise.all`-ed.
3. **Avoid double HTML parsing.** `extract` runs HTMLRewriter twice on the full body (cleaning pass at `web.ts:39–54`, then capture pass at `55–57`, and a third on fallback at `61–63`). Combining cleaning and capture into one pass, or caching the cleaned string, reduces CPU on 2 MB pages.

## 6. Prioritized engineering roadmap

1. **Verify the unread security tests** (`web.test.ts:163–363`) and the `turn`/`runAgent` path in `orbit.ts:180+` and `agent/agent.ts`. Confirm the final-answer path and error propagation. This is the highest priority because claims in sections 3–4 about test coverage are not yet confirmed.
2. **Cross-turn cache and TTL** for GitHub and fetch results (perf item 1).
3. **Test gaps to add:** redirect-to-private, redirect-to-http, timeout vs. parent cancel, 2 MB limit on both paths, private-repo rejection, and binary-file rejection, if the unread tests don't already cover them.
4. **Parallelize GitHub sub-requests** (perf item 2) and **single-pass HTML extraction** (perf item 3).
5. **Consolidate the budget/authorize logic** so `read` budget charges are not split between the `read` wrapper and search (`web.ts:96–118`), and document the 20-request limit in the tool description.