// Metadata only. Never infer a Messages output limit from a catalog context size.
import { GATEWAY, MODEL } from "../ContextManager/config";
import { credentials } from "./credentials";
import { z } from "zod";

const limit = z.number().int().positive().optional();
const metadata = z.object({
  id: z.literal(MODEL),
  context_length: limit,
  max_output_tokens: limit,
  endpoints: z.array(z.string()).optional(),
});
async function inspect() {
  await credentials();
  const key = process.env.AICREDITS_API_KEY;
  const response = await fetch(GATEWAY + "/v1/models", {
    headers: key ? { Authorization: "Bearer " + key } : {},
    redirect: "error",
    signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) throw Error("Catalog unavailable");
  const catalog = z
    .object({ data: z.array(z.object({ id: z.string() }).passthrough()) })
    .parse(await response.json());
  const model = metadata.parse(catalog.data.find((m) => m.id === MODEL));
  console.log(
    JSON.stringify(
      {
        model: MODEL,
        authenticated: !!key,
        messagesListed: model.endpoints?.includes("/v1/messages") ?? null,
        contextWindow: model.context_length ?? null,
        outputLimit: model.max_output_tokens ?? null,
        source: "catalog only",
      },
      null,
      2,
    ),
  );
}
inspect().catch(() => {
  console.error(
    "Unable to verify the exact model in the AI Credits catalog. No settings changed.",
  );
  process.exitCode = 1;
});
