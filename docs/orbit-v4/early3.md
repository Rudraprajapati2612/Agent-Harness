I'll answer from the source already read. I have not yet read the remaining 163 lines of `web.test.ts` (342–363), the orbit session/stream wiring that calls `intent()`, or `ContextManager`'s use of `external`. Those gaps are flagged where they matter.

## 1. Execution flow

1. **Task entry and classification.** `intent(task)` extracts URLs with a regex, strips them, and sets `external = (url || search) && !local && !task.startsWith("!")` (`apps/anthropic/src/orbit/web.ts:42-59`). The local-intent regex includes words like "integrate", "implement", "my codebase" (`web.ts:53-56`). Tests cover the classification cases (`apps/anthropic/src/orbit/web.test.ts:54-61`).
2. **Registry construction.** `orbitRegistry(external, options)` reads `webConfig()` (`web.ts:25-40`), which turns `AGENT_WEB` and `FIRECRAWL_API_KEY` into `enabled`/`configured` (`web.ts:5-23`). It passes `options.key = FIRECRAWL_API_KEY` and `options.token = GITHUB_TOKEN` into `createRegistry` (`web.ts:34-38`).
3. **Tool registration.** `createRegistry` in `apps/anthropic/src/tools/index.ts:8-36` calls `webTools(options)` only when `web` is true. It registers `web_search` only if `search` is true, and always registers `web_fetch`. Local filesystem tools are registered only when `local` is true.
4. **Tool definition.** `defineTool` (`apps/anthropic/src/tools/core/define-tool.ts:20-39`) converts the Zod schema to JSON Schema, wraps `execute` with `schema.parse`, and returns `executeResult`/`execute`.
5. **Per-turn state.** `webTools` (`apps/anthropic/src/tools/web_search/web.ts:93-197`) creates a doc cache, a search cache, a budget of 20 outbound requests (`web.ts:96-103`), and closes over the credentials from `WebOptions` (`web.ts:84-90`).
6. **`web_search`.** It checks the cache (`web.ts:112-124`), calls `options.authorize`, charges the budget, and calls `searchWeb` under `timed`. `searchWeb` (`apps/anthropic/src/tools/web_search/firecrawl.ts:3-64`) POSTs to Firecrawl with `redirect: "error"` (`firecrawl.ts:13-22`), caps the body at 1 MB (`firecrawl.ts:26-36`), and filters results through `publicURL` (`firecrawl.ts:42-50`).
7. **`web_fetch`.** `publicURL(url)` validates the URL (`web.ts:145`). The cache key is `href#page` (`web.ts:146`). On a miss, it calls `authorize`, then `timed(async s => (await github(u,page,read,s,token)) ?? (await extract(await read(u,s))))` (`web.ts:151-156`). After that it slices the content into 12,000-character windows, avoiding a split surrogate pair (`web.ts:161-168`), and returns JSON with `nextOffset`/`truncated` (`web.ts:170-193`).
8. **GitHub branch.** `github()` (`apps/anthropic/src/tools/web_search/github.ts:30-190`) returns `undefined` for non-GitHub hosts (`github.ts:37`), so the URL falls through to the generic path. For GitHub URLs it calls the REST API via `read(new URL(api+path), signal, token)` (`github.ts:50-53`).
9. **Generic page path.** `extract` (`web.ts:14-82`) uses `HTMLRewriter` to remove script/nav/footer etc. (`web.ts:39-54`), captures `main,article` text and links (`web.ts:55-57`), falls back to `body` if empty (`web.ts:58-64`), and decodes only four HTML entities (`web.ts:65-69`).
10. **HTTP.** `readPublic` (`apps/anthropic/src/tools/web_search/http.ts:154-162`) follows up to 4 redirects by calling `once` repeatedly. `once` (`http.ts:69-152`) does its own DNS lookup, rejects any non-public address (`http.ts:75-78`), connects to the numeric IP with `servername` set for SNI (`http.ts:88-100`), and enforces redirect and content-type/size limits (`http.ts:105-112`, `116-135`).
11. **Timeout.** `timed` (`http.ts:164-194`) combines a 15 s `AbortSignal.timeout` with the parent signal and races the work against an abort promise.
12. **Error propagation.** `executeCall` (`apps/anthropic/src/tools/core/executor.ts:35-73`) returns the message only for `WebError`/`FileReadError`/`ZodError`, and otherwise returns the constant "Tool failed…" string, so upstream bodies are not leaked.
13. **Final answer.** The tool result JSON enters the model context via the agent loop (not verified in this pass; see gaps).

## 2. Function responsibility table

| Function | Location | Responsibility |
|---|---|---|
| `intent` | orbit/web.ts:42-59 | Extract URLs; classify external vs local |
| `webConfig` | orbit/web.ts:5-23 | Map env to enabled/configured flags |
| `orbitRegistry` | orbit/web.ts:25-40 | Build registry with credentials in options |
| `diagnostics` | orbit/web.ts:61-96 | Optional live GitHub rate-limit probe (2.5 s) |
| `createRegistry` | tools/index.ts:8-36 | Conditional tool registration |
| `defineTool` | tools/core/define-tool.ts:20-39 | Schema→JSON Schema, parse-then-execute |
| `webTools` | tools/web_search/web.ts:93-197 | Caches, budget, `web_search`/`web_fetch` tools |
| `extract` | web.ts:14-82 | HTML → text/title/links |
| `searchWeb` | tools/web_search/firecrawl.ts:3-64 | Firecrawl call, size cap, result sanitising |
| `github` | tools/web_search/github.ts:30-190 | GitHub API routing and document shaping |
| `publicURL` | tools/web_search/http.ts:18-45 | Scheme/host/port/credential/param validation |
| `publicAddress` | http.ts:8-16 | Unicast/IP-range check |
| `once` | http.ts:69-152 | DNS check, pinned connect, one request |
| `readPublic` | http.ts:154-162 | Redirect loop (≤4) |
| `checkStatus` | http.ts:55-67 | Map HTTP status to safe WebError text |
| `timed` | http.ts:164-194 | 15 s timeout + parent abort + error mapping |
| `executeCall` | tools/core/executor.ts:35-73 | Catch-all error sanitisation |
| `ToolRegistry.get` | tools/core/registry.ts:16-28 | Lookup with `web_scrape`/`read_files` aliases |
| `credentials` | orbit/credentials.ts:38-72 | Load allowed keys from env/config files |

## 3. GitHub vs ordinary website retrieval

| Aspect | GitHub (`github.ts`) | Ordinary site (`web.ts extract`) |
|---|---|---|
| Routing | Host must be github.com/www (`github.ts:37`) | Any other host reaches `extract` (`web.ts:153-154`) |
| Transport | REST API `api.github.com` via `read` (`github.ts:51`) | Direct page fetch (`web.ts:154`) |
| Auth | Bearer `GITHUB_TOKEN` only when origin is api.github.com (`http.ts:81,87`) | None |
| Redirects | Any redirect on API origin is blocked (`http.ts:107`) | Same-protocol redirect only (`http.ts:107`) |
| Content | JSON → summary / README (base64) / file / issue (`github.ts:131-189`) | HTML → text (`web.ts:17-82`) |
| Pagination | Profile lists 100 repos/page, `nextPage` (`github.ts:62-106`) | Single document, 12k-char windows (`web.ts:161-168`) |
| Private repos | Rejected (`github.ts:121-122`) | N/A |
| Directory cap | 80 entries (`github.ts:170`) | N/A |
| Size limit | 2 MB (`http.ts:53,122`) | 2 MB (same) |

## 4. Five edge cases and test coverage

1. **Private IP / DNS rebinding / SSRF** — Blocked by `publicAddress` on all resolved addresses (`http.ts:75-78`) with connection pinned to a numeric IP (`http.ts:88-100`). *Partly tested*: IP literals and unsafe hosts are tested (`web.test.ts:166-187`), but not rebinding or DNS returning mixed addresses.
2. **Redirect to non-public host or downgrade** — `publicURL` re-validates each hop (`http.ts:106`) and `readPublic` caps at 4 (`http.ts:156`). *Not tested*: no test exercises a redirect response; the test file's `fixture` never returns 3xx (`web.test.ts:24-26`).
3. **Timeout / abort** — `timed` returns "timed out" (`http.ts:186-187`). *Tested* at 5 ms (`web.test.ts:198-200`). Cancellation by parent signal is not tested.
4. **Credential leakage in URL or output** — `publicURL` rejects token-like query params (`http.ts:36-38`), and `executeCall` hides raw errors (`executor.ts:46-55`). *Tested* (`web.test.ts:175`, `208-214`). Note: the test asserts the error text is hidden, but the `GITHUB_TOKEN` header is never asserted as absent from logs.
5. **Oversized or truncated response** — 2 MB cap (`http.ts:122-132`) and 12k windowing (`web.ts:161-168`), plus Firecrawl 1 MB cap (`firecrawl.ts:31-34`). *Partly tested*: windowing and cache are tested (`web.test.ts:82-110`), but the 2 MB and 1 MB limits are not.

Additional gap: `ContextManager` and the session layer that consume `external` were not read in this pass.

## 5. Three performance opportunities

1. **Parallel GitHub fan-out.** In `github()` the profile repo list is fetched once, but repo-detail/README requests run serially through the model's tool loop (`github.ts:50-53`, `web.test.ts:314-340`). A batched `web_fetch` that accepts several URLs would cut round trips.
2. **Stream-and-stop reads.** `once` buffers the full body up to 2 MB before parsing (`http.ts:124-141`) even though `web_fetch` only returns 12k chars at a time (`web.ts:162`). Stopping the stream once the extracted text is long enough would reduce memory and bandwidth for large pages.
3. **Shared DNS cache and connection reuse.** `once` calls `lookup` every time (`http.ts:75`) and sets `agent: false` (`http.ts:98`), so every request opens a fresh TCP/TLS connection. A short-TTL DNS/connection pool keyed by host would reduce latency on repeated GitHub API calls. Note this must keep the pinned-IP safety property.

## 6. Prioritized roadmap

1. **Add redirect tests** (highest risk): a 3xx to `http://` and to a private IP must be rejected; the 4-hop limit must hold (`http.ts:105-112, 156-161`).
2. **Add DNS-mixed-result and rebinding tests** for `once` (`http.ts:75-78`).
3. **Assert that the GitHub token never appears in any returned content or error**, and that it is sent only to api.github.com (`http.ts:81,87`).
4. **Test the 2 MB and 1 MB size caps** (`http.ts:122-132`, `firecrawl.ts:31-34`).
5. **Test parent-signal cancellation** in `timed` (`http.ts:168-180`).
6. **Add the batching and streaming optimisations** from section 5 once the above is covered.
7. **Verify the consumer path**: read `ContextManager` and the session/stream code to confirm `external` gates which tools the model receives. The test at `web.test.ts:28-62` covers this, but I did not read the implementation.

**Scope of this result:** based on `apps/anthropic/src/orbit/web.ts`, `tools/index.ts`, `tools/core/*`, `tools/web_search/*`, `orbit/credentials.ts`, `orbit/web.test.ts` lines 1–341, and `orbit/actions.ts` lines 1–203. Not read: `web.test.ts` lines 342–363, `actions.ts` lines 204–306, the session/stream wiring, and `ContextManager`.