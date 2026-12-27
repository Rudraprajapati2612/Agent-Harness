import { checkStatus, publicURL, WebError } from "./http";

export async function searchWeb(
  query: string,
  limit: number,
  signal: AbortSignal,
  key = process.env.FIRECRAWL_API_KEY,
) {
  if (!key)
    throw new WebError(
      "Web search requires FIRECRAWL_API_KEY in Orbit configuration.",
    );
  const response = await fetch("https://api.firecrawl.dev/v2/search", {
    method: "POST",
    redirect: "error",
    headers: {
      Authorization: "Bearer " + key,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ query, limit, sources: ["web"] }),
    signal,
  });
  checkStatus(response.status, response.headers, "Firecrawl");
  const reader = response.body?.getReader();
  if (!reader) throw new WebError("Empty Firecrawl response.");
  const chunks: Uint8Array[] = [];
  let size = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    if ((size += value.length) > 1_000_000) {
      await reader.cancel();
      throw new WebError("Firecrawl response too large.");
    }
    chunks.push(value);
  }
  const result = JSON.parse(Buffer.concat(chunks).toString());
  if (!result.success || !Array.isArray(result.data?.web))
    throw new WebError("Invalid Firecrawl response.");
  const seen = new Set<string>();
  const results = [];
  for (const item of result.data.web) {
    let u;
    try {
      u = publicURL(item.url);
    } catch {
      continue;
    }
    if (seen.has(u.href)) continue;
    seen.add(u.href);
    results.push({
      title: String(item.title || u.hostname).slice(0, 200),
      url: u.href,
      domain: u.hostname,
      snippet: String(
        item.description ?? item.snippet ?? item.markdown ?? "",
      ).slice(0, 550),
      published:
        String(item.publishedDate ?? item.date ?? "").slice(0, 50) || undefined,
    });
    if (results.length >= limit) break;
  }
  return results;
}
