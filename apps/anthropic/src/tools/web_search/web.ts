import z from "zod";

import { defineTool } from "../core/define-tool";
import { searchWeb, scrapeWeb } from "./firecrawl";

export const webSearchTool = defineTool({
  name: "web_search",
  description: `
    Search the internet for technical documentation,
    libraries, APIs and recent information.

    Prefer official documentation.
    Use the site: operator when appropriate.

    Returns URLs, titles and descriptions.
    `,
  schema: z.object({
    query: z.string().trim().min(1).max(500),
    limit: z.number().int().min(1).max(10).default(5),
  }),

  async execute({ query, limit }) {
    const result = await searchWeb(query, limit);

    return {
      content: JSON.stringify(result),
      metadata: {
        sources: result.map((item) => item.url),
        retrievable: false,
        truncated: false,
      },
    };
  },
});

export const webScrapeTool = defineTool({
  name: "web_scrape",
  description:
    "Read a public HTTP(S) documentation page as untrusted Markdown. Use nextOffset for more.",
  schema: z.object({
    url: z
      .url({ protocol: /^https?$/, hostname: z.regexes.domain })
      .refine((value) => {
        const url = new URL(value);
        return (
          !url.username &&
          !url.password &&
          !url.port &&
          !/\.(local|internal|localhost)$/.test(url.hostname)
        );
      }),
    offset: z.number().int().nonnegative().default(0),
  }),
  async execute({ url, offset }) {
    const { markdown } = await scrapeWeb(url);
    if (!markdown || offset >= markdown.length)
      throw new Error("No page content at this offset");
    const end = Math.min(markdown.length, offset + 12000);
    return {
      content: markdown.slice(offset, end),
      metadata: {
        source: url,
        offset,
        totalChars: markdown.length,
        retrievable: false,
        truncated: end < markdown.length,
        ...(end < markdown.length && { nextOffset: end }),
      },
    };
  },
});
