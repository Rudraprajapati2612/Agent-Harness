I'll answer from the files already read, with line numbers taken from those reads. Scope: the web-tool path in `apps/anthropic/src/tools/web_search/`, `apps/anthropic/src/orbit/{web,web.test,credentials,actions}.ts`, and `apps/anthropic/src/tools/index.ts` / `core/define-tool.ts`. Not read in full: `orbit/actions.ts` past line 203 and `orbit/web.test.ts` past line 162 (the remaining 200 lines of the test file), plus the agent loop that calls `executeCall`. Those gaps are noted where they matter.

## 1. Complete execution flow

1. **Input.** A task string goes to `intent(task)` in `apps/anthropic/src/orbit/web.ts:42-59`. It extracts URLs with a regex (line 43-46), detects search phrasing (49-52) and local-work phrasing (53-56), and sets `external = (url||search) && !local && !task.startsWith("!")` (57). Test coverage: `orbit/web.test.ts:54-61`.
2. **Registry construction.** `orbitRegistry(external, options)` (`orbit/web.ts:25-40`) reads `webConfig()` (lines 5-23: `AGENT_WEB` flag, `FIRECRAWL_API_KEY` presence) and calls `createRegistry({web, search, local: !external, ...})`. `createRegistry` (`tools/index.ts:8-36`) registers local file tools only when `local` is true, and registers `web_search` only if `search` is true (line 28-29) and `web_fetch` whenever `web` is true (line 29). `webTools(options)` is invoked at line 27.
3. **Tool definition.** `defineTool` (`tools/core/define-tool.ts:20-39`) converts the Zod schema to JSON Schema for the model (line 24) and wraps `execute` with `schema.parse` (line 30).
4. **Model calls `web_fetch`** → `fetchTool.execute` (`tools/web_search/web.ts:144-158`):
   - `publicURL(url)` (line 145; defined `http.ts:18-45`).
   - Cache key `href#page` (146) and per-turn Map cache (94, 147).
   - `options.authorize?.(u.href)` (150) — the only user-permission hook in this path.
   - `timed(...)` wraps `github(...) ?? extract(await read(u, s))` (151-156).
5. **GitHub branch first:** `github()` (`github.ts:30-190`) returns `undefined` for non-GitHub hosts (37), so ordinary URLs fall through to `read` + `extract`.
6. **Ordinary URL:** `read` = `options.read ?? readPublic` wrapped by `charge()` budget (`web.ts:97-103`; budget 20, line 96). `readPublic` (`http.ts:154-162`) loops up to 5 hops calling `once()`.
7. **`once()`** (`http.ts:69-152`): DNS `lookup(all:true)` (75), reject if any resolved address is non-public (77-78), pick IPv4 preferred (79-80), connect to the numeric IP with `servername` for SNI (88-100), `Authorization` only for `api.github.com` with a token (81, 87). Redirect handling at 105-111. Status check at 113. Content-type allowlist at 114-121. Size check at 122-123 and streaming cap at 127-132.
8. **Extraction** `extract()` (`web.ts:14-82`): HTMLRewriter strips script/style/nav/aside/footer/header/form etc. (40-47), captures `main,article` text (55-57), falls back to `body` if empty (58-64), decodes four HTML entities (65-69), collapses whitespace (74-77). Links are capped at 16 (33) and resolved via `publicURL` (35).
9. **Paging** (`web.ts:159-190`): 12,000-char window (162), surrogate-pair guard (163-167), `nextOffset`, and the JSON payload is returned as the tool result.
10. **Search branch:** `web_search.execute` (`web.ts:112-133`) → `authorize(query)` (117) → `charge()` (118) → `searchWeb` (`firecrawl.ts:3-64`) with `redirect:"error"` (15) and a 1 MB cap (31).
11. **Error propagation:** `timed` converts everything into a `WebError` (`http.ts:164-194`). `executeCall` (not read) turns thrown errors into `isError` results, as shown by test `orbit/web.test.ts:45-53` (the read_file call returning `isError: true`).

## 2. Function-level responsibility table

| Symbol | Location | Responsibility |
|---|---|---|
| `intent` | orbit/web.ts:42-59 | Extracts URLs; classifies task as external vs local |
| `webConfig` | orbit/web.ts:5-23 | Reads `AGENT_WEB`, `FIRECRAWL_API_KEY`; computes availability |
| `orbitRegistry` | orbit/web.ts:25-40 | Builds registry; passes `token`/`key` from env into options |
| `diagnostics` | orbit/web.ts:61-96 | Optional GitHub rate-limit probe with 2.5 s timeout (66-75) |
| `createRegistry` | tools/index.ts:8-36 | Chooses local/web/memory tools |
| `defineTool` | tools/core/define-tool.ts:20-39 | JSON Schema generation and Zod input parsing |
| `webTools` | tools/web_search/web.ts:93-197 | Per-turn caches, budget, the two tool definitions |
| `extract` | web.ts:14-82 | HTML → text, title, links |
| `fetchTool.execute` | web.ts:144-194 | Routing (GitHub vs web), caching, paging |
| `search.execute` | web.ts:112-133 | Firecrawl search with caching |
| `publicURL` | http.ts:18-45 | URL validation: scheme, credentials, port, host, sensitive params |
| `publicAddress` | http.ts:8-16 | IP range check (rejects metadata IP 168.63.129.16) |
| `checkStatus` | http.ts:55-67 | Maps HTTP status to WebError messages |
| `once` | http.ts:69-152 | Single request with DNS pin, redirect detection, size/type checks |
| `readPublic` | http.ts:154-162 | Redirect loop (max 4 redirects, 5 requests) |
| `timed` | http.ts:164-194 | 15 s timeout + parent abort + error normalisation |
| `github` | github.ts:30-190 | GitHub API → Document (profile/org, repo, README, file, dir, issue, PR) |
| `repoSummary` | github.ts:17-28 | Projection of repo metadata |
| `searchWeb` | firecrawl.ts:3-64 | POST to Firecrawl, size cap, dedupe, snippet truncation |
| `credentials` | orbit/credentials.ts:38-72 | Merges env/config files; validates; fail-closed on error (66-70) |
| `redact` | imported at orbit/actions.ts:17 (definition not read) | Used by shell output (actions.ts:126) |

## 3. GitHub retrieval vs ordinary website retrieval

| Aspect | GitHub (`github.ts`) | Ordinary web (`http.ts`, `web.ts`) |
|---|---|---|
| Trigger | host is github.com / www.github.com (github.ts:37) | everything else (web.ts:151-156) |
| Transport | `read` to `https://api.github.com/...` (github.ts:51) — JSON | `read` to the original URL — HTML/text |
| Auth | `GITHUB_TOKEN` as Bearer, **only** to `api.github.com` (http.ts:81, 87) | none |
| Redirects | any redirect on api origin is blocked (http.ts:107) | https→http downgrade blocked; cross-host redirects allowed up to 4 hops (105-111, 156) |
| Content types | JSON from the API (http.ts:117 allows `application/json`) | html/plain/markdown/csv/xhtml/json (117) |
| Paging | profile repos list, 100 per page, `nextPage` from `link` header or `public_repos` (github.ts:57-106) | 12,000-char slices (web.ts:162) |
| Private-repo guard | `r.private !== false` → error (github.ts:121-122) | none (no concept) |
| Directory listing | first 80 entries (github.ts:170-175) | n/a |
| Readme fallback | missing README yields metadata-only document (github.ts:157-166) | n/a |
| Extraction | base64 decode, NUL-byte rejection (github.ts:177-180) | HTMLRewriter pipeline (web.ts:39-69) |
| Rate-limit handling | 403 with `x-ratelimit-remaining: 0` or `retry-after` → "rate limit" (http.ts:58-62) | same function, generic service name |

Observed asymmetry: GitHub API responses are parsed with `JSON.parse` (github.ts:52) without a try/catch. A malformed body therefore raises a raw `SyntaxError`, which `timed` converts to the generic "Web request failed" message (http.ts:188-190). It is not a `WebError` with a specific message.

## 4. Five important edge cases and test coverage

1. **SSRF / private-IP and DNS-rebinding.** `publicAddress` + pinned IP (http.ts:77-100). **Not tested directly**: `web.test.ts` imports `publicAddress` (line 8) but the 162 lines read contain no assertion on it. Only the first 162 of 363 lines were read, so I cannot rule out later coverage — treat as *unverified*.
2. **Redirect to a non-public or downgraded target.** http.ts:105-111 and 156-160. **Not verified** in the read portion; the test file imports `checkStatus` and `timed` (lines 9-10) but none of the read tests exercise a 3xx response.
3. **Response size overflow.** Both `Content-Length` pre-check (http.ts:122-123) and stream cap (127-132), plus Firecrawl (firecrawl.ts:31-34). **Not in the read tests.**
4. **GitHub private repo and token scope.** github.ts:121-122 and token only to `api.github.com` (http.ts:87). **Not in the read tests.** The fixture in `web.test.ts:112-162` returns `private:false` throughout.
5. **Timeout and abort.** `timed` (http.ts:164-194) with 15 s and parent abort. **Not in the read tests** (`timed` is imported at line 9 but the read portion has no timeout case).

Also tested (for contrast): cache hit (`web.test.ts:82-110`, asserts `requests === 1`), GitHub profile pagination (`web.test.ts:112-162`), and the registry env-var gating (`web.test.ts:64-80`).

## 5. Three performance improvement opportunities

1. **Parallelise DNS-validated fetch with cache of resolved addresses across redirects.** `once` runs a fresh `lookup` on every hop (http.ts:75), and `readPublic` runs up to 5 hops serially (156-160). Caching the resolved set per host within a turn would cut DNS calls on repeated same-host fetches.
2. **Stream extraction instead of buffering.** `once` concatenates all chunks into a string (http.ts:124-137) and `extract` then runs **three** HTMLRewriter passes over the full body (web.ts:39-64). Feeding chunks directly into one rewriter pass would avoid holding 2 MB plus two intermediate strings.
3. **Share the GitHub inventory across pages.** `github()` re-fetches `/users/{owner}` on every page (github.ts:55), even though `web_fetch` already caches per `href#page`. A small per-owner cache of the profile would avoid one API call per page and conserve the 60-req/h unauthenticated quota.

## 6. Prioritized engineering roadmap

1. **Confirm and add tests for SSRF/redirect/size/timeout paths** (edge cases 1-3, 5 above). These are the security-relevant paths and are not visible in the read test code. Verify first by reading `orbit/web.test.ts` lines 163-363.
2. **Make GitHub JSON parse failures typed** (github.ts:52): wrap in try/catch and throw `WebError("GitHub API returned invalid JSON.")`.
3. **Clarify the `authorize` default.** `options.authorize` is optional (web.ts:89, 117, 150) and `orbitRegistry` does not pass one (orbit/web.ts:34-38). Confirm whether an external-mode session skips user permission for URLs; if so, document it.
4. **Add a cross-host redirect policy test** for `readPublic` (http.ts:156-160) and the GitHub API no-redirect rule (http.ts:107).
5. **Performance items 1-3 above**, after correctness tests are in place.

## Limits of this answer

- Not read: `orbit/actions.ts` beyond line 203, `orbit/web.test.ts` beyond line 162, `executeCall` and `redact` definitions, and the agent loop that invokes `intent`/`orbitRegistry`. Statements about those are inferred from call sites only.
- Line numbers cite the files as read; I did not execute anything.