import { credentials } from "../src/orbit/credentials";
import { MODEL, GATEWAY } from "../src/ContextManager/config";
await credentials();
if (!process.env.AICREDITS_API_KEY) throw Error("Missing gateway credentials");
const messages = [
  { role: "user", content: "Compute 17*23+31*19. Give just the integer." },
];
async function probe(name: string, options: object, count = false) {
  const response = await fetch(
    GATEWAY + "/v1/messages" + (count ? "/count_tokens" : ""),
    {
      method: "POST",
      headers: {
        Authorization: "Bearer " + process.env.AICREDITS_API_KEY,
        "anthropic-version": "2023-06-01",
        "content-type": "application/json",
      },
      redirect: "error",
      signal: AbortSignal.timeout(30000),
      body: JSON.stringify({
        model: MODEL,
        messages,
        ...(!count && { max_tokens: 128 }),
        ...options,
      }),
    },
  );
  const r = (await response.json().catch(() => ({}))) as any;
  const u = r.usage;
  console.log(
    JSON.stringify({
      name,
      status: response.status,
      count: r.input_tokens,
      stop: r.stop_reason,
      blocks: r.content?.map((b: any) => [b.type, !!b.signature]),
      input: u?.input_tokens,
      read: u?.cache_read_input_tokens,
      write: u?.cache_creation_input_tokens,
      output: u?.output_tokens,
      thinking: u?.output_tokens_details?.thinking_tokens,
    }),
  );
}
await probe("count", {}, true);
await probe("default", {});
await probe("tiny", { max_tokens: 4 });
await probe("budget", {
  max_tokens: 1152,
  thinking: { type: "enabled", budget_tokens: 1024 },
});
await probe("disabled", { thinking: { type: "disabled" } });
await probe("adaptive", { thinking: { type: "adaptive" } });
await probe("low", { output_config: { effort: "low" } });
await probe("high", { output_config: { effort: "high" } });
for (const [name, settings] of Object.entries({
  default: {},
  disabled: { thinking: { type: "disabled" } },
  adaptive: { thinking: { type: "adaptive" } },
  low: { output_config: { effort: "low" } },
  high: { output_config: { effort: "high" } },
  budget: {
    max_tokens: 1152,
    thinking: { type: "enabled", budget_tokens: 1024 },
  },
})) {
  await probe("complex-" + name, {
    messages: [
      {
        role: "user",
        content:
          "Find the smallest positive integer x such that x mod 19=7, x mod 23=11 and x mod 31=3. Verify your answer and give only the integer.",
      },
    ],
    max_tokens: 384,
    ...settings,
  });
}
