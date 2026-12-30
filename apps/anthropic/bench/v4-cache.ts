import { credentials } from "../src/orbit/credentials";
import { MODEL, GATEWAY } from "../src/ContextManager/config";
import { rollCache } from "../src/ContextManager/cache";
import type { RequestContext } from "../src/ContextManager/budget";
import Anthropic from "@anthropic-ai/sdk";
await credentials();
if (!process.env.AICREDITS_API_KEY) throw Error("No credentials");
const client = new Anthropic({
  apiKey: null,
  authToken: process.env.AICREDITS_API_KEY,
  baseURL: GATEWAY,
  maxRetries: 0,
  timeout: 30000,
});
const req: RequestContext = {
  system: [
    {
      type: "text",
      text: "Synthetic cache test " + crypto.randomUUID() + ". Reply OK only.",
      cache_control: { type: "ephemeral" },
    },
  ],
  tools: [{ name: "sample", input_schema: { type: "object" } }],
  messages: [
    {
      role: "user",
      content: [
        {
          type: "text",
          text: "sample ".repeat(3200),
          cache_control: { type: "ephemeral" },
        },
      ],
    },
  ],
};
for (let i = 0; i < 6; i++) {
  if (i)
    req.messages.push(
      {
        role: "assistant",
        content: [
          { type: "tool_use", id: "example" + i, name: "sample", input: {} },
        ],
      },
      {
        role: "user",
        content: [
          {
            type: "tool_result",
            tool_use_id: "example" + i,
            content: "synthetic ".repeat(600),
          },
        ],
      },
    );
  const marks = rollCache(req);
  const body = {
    model: MODEL,
    ...req,
    thinking: { type: "disabled" as const },
  };
  const t = performance.now();
  const { input_tokens: count } = await client.messages.countTokens(body);
  const countMs = performance.now() - t;
  const { usage: u } = await client.messages.create({ ...body, max_tokens: 8 });
  console.log(
    JSON.stringify({
      i,
      marks,
      count,
      countMs,
      ordinary: u.input_tokens,
      read: u.cache_read_input_tokens,
      write: u.cache_creation_input_tokens,
      output: u.output_tokens,
    }),
  );
}
