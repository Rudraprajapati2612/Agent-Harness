// Two paid requests with synthetic data only. Never index the working tree.
import Anthropic from "@anthropic-ai/sdk";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ContextManager } from "../src/ContextManager/manager";
import { GATEWAY, MODEL } from "../src/ContextManager/config";
import { credentials } from "../src/orbit/credentials";

await credentials();
if (!process.env.AICREDITS_API_KEY) throw Error("Missing Orbit credentials");
const client = new Anthropic({
  apiKey: null,
  authToken: process.env.AICREDITS_API_KEY,
  baseURL: GATEWAY,
  maxRetries: 0,
  timeout: 30000,
});
const root = await mkdtemp(join(tmpdir(), "orbit-cache-"));
try {
  await writeFile(
    join(root, "AGENTS.md"),
    crypto.randomUUID() + "\n" + "a b c d ".repeat(1400),
  );
  const manager = await ContextManager.initialize({
    root,
    task: "Reply only OK.",
    cache: true,
  });
  manager.startRun();
  for (let i = 0; i < 2; i++) {
    const request = manager.build();
    request.messages.push(
      { role: "assistant", content: "OK" },
      { role: "user", content: "Check " + i + ". Reply only OK." },
    );
    const { usage } = await client.messages.create({
      model: MODEL,
      max_tokens: 16,
      ...request,
    });
    console.log({
      input: usage.input_tokens,
      write: usage.cache_creation_input_tokens,
      read: usage.cache_read_input_tokens,
    });
    if (i && !usage.cache_read_input_tokens) process.exitCode = 1;
  }
} catch (error) {
  console.error(
    "Gateway probe failed",
    error instanceof Anthropic.APIError
      ? (error.status ?? error.name)
      : "request error",
  );
  process.exitCode = 1;
} finally {
  await rm(root, { recursive: true, force: true });
}
