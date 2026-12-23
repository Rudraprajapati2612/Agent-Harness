// import Anthropic from "@anthropic-ai/sdk";

// const client = new Anthropic({
//     baseURL : "https://api.aicredits.in",
//     authToken : process.env.AICREDITS_API_KEY
// });


// const message = await client.messages.create({
//     model : "anthropic/claude-haiku-5-5",
//     max_tokens : 1024,
//     messages : [{role : "user", content : "What is weather of Surat"}]
// })
// const response = message.content.filter(block=> block.type === "text").map(block => block.text).join("\n");

// console.log("\n========== CLAUDE RESPONSE ==========\n");
// console.log(response);
// console.log("\n=====================================\n");

import { searchWeb } from "./tools/web_search/firecrawl";

const results = await searchWeb(
  "ElysiaJS middleware documentation",
  3
);

console.log(results);