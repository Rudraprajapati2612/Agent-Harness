import { contextConfig } from "../ContextManager/config";
import { createRegistry } from "../tools";
import { readPublic, timed, WebError } from "../tools/web_search/http";
import type { WebOptions } from "../tools/web_search/web";

export function webConfig() {
  const flag = process.env.AGENT_WEB ?? "1";
  const enabled = ["1", "true"].includes(flag);
  const configured = !!process.env.FIRECRAWL_API_KEY;
  const fetch = enabled
    ? "Available"
    : ["0", "false"].includes(flag)
      ? "Disabled"
      : "Misconfigured";
  return {
    enabled,
    configured,
    fetch,
    search:
      enabled && !configured
        ? "Misconfigured (missing FIRECRAWL_API_KEY)"
        : fetch,
  };
}

export function orbitRegistry(external = false, options: WebOptions = {}) {
  const { enabled, configured } = webConfig();
  return createRegistry({
    web: enabled,
    search: configured,
    local: !external,
    filter: contextConfig().filter,
    lines: contextConfig().lines,
    memory: !external,
    options: {
      key: process.env.FIRECRAWL_API_KEY,
      token: process.env.GITHUB_TOKEN,
      ...options,
    },
  });
}

export function intent(task: string) {
  const urls = Array.from(
    task.matchAll(/\b(?:https?|ftp|file):\/\/[^\s<>"'`]+/gi),
    (m) => m[0].replace(/[.,;)\]]+$/, ""),
  );
  const url = urls[0];
  const words = task.replace(/\b\w+:\/\/\S+/g, " ");
  const search =
    /\b(?:search (?:the )?(?:web|internet)|web search|look up|online|latest (?:official )?(?:docs|documentation)|recent developments|search online)\b/i.test(
      words,
    );
  const local =
    /\b(?:local|workspace|checkout here|write (?:a |the )?(?:function|script|code|test)|change (?:a |the )?file|our (?:app|project|repo|code)|(?:my|this|current) (?:current )?(?:implementation|codebase|code|workspace)|in this (?:repo|project)|compare (?:my|our|this)|integrate|implement|install|patch|modify)\b/i.test(
      words,
    );
  const external = !!(url || search) && !local && !task.startsWith("!");
  return { url, urls, search, external };
}

export async function diagnostics(probe: boolean) {
  const c = webConfig();
  let github = c.enabled ? "Unverified" : "Disabled";
  if (probe && c.enabled) {
    try {
      const r = await timed(
        (s) =>
          readPublic(
            new URL("https://api.github.com/rate_limit"),
            s,
            process.env.GITHUB_TOKEN,
          ),
        undefined,
        2500,
      );
      const remaining = JSON.parse(r.body).resources.core.remaining;
      github = remaining > 0 ? "Available" : "Rate limited";
    } catch (e) {
      github =
        e instanceof WebError && e.message.includes("rate limit")
          ? "Rate limited"
          : "Unavailable";
    }
  }
  return {
    fetch: c.fetch,
    search: c.search,
    firecrawl: c.configured ? "Configured" : "Missing",
    github,
    tools:
      orbitRegistry()
        .list()
        .filter((t) => t.startsWith("web_"))
        .join(", ") || "none",
  };
}
