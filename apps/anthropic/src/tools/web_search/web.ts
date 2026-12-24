import z from "zod";

import { defineTool } from "../core/define-tool";
import { searchWeb } from "./firecrawl";

export const webSearchTool = defineTool({
    name : "web_search",
    description : `
    Search the internet for technical documentation,
    libraries, APIs and recent information.

    Prefer official documentation.
    Use the site: operator when appropriate.

    Returns URLs, titles and descriptions.
    Use web_scrape to read full webpage content.
    `,
    schema : z.object({
        query : z.string(),
         limit: z.number().int().min(1).max(10).default(5)
    }),

    async execute({query, limit}) {
        const result = await searchWeb(query,limit);

        return JSON.stringify(result)
    },
})