import {
  BudgetExceeded,
  DEFAULT_BUDGET,
  OUTPUT_TOKENS,
} from "../ContextManager/budget";
import Anthropic from "@anthropic-ai/sdk";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ContextManager } from "../ContextManager/manager";
import { createRegistry } from "../tools";
import { executeCall } from "../tools/core/executor";
import type { ResponseRecord } from "./state";

type Request = Anthropic.MessageCreateParamsNonStreaming;
type AgentOptions = {
  root: string;
  task: string;
  send?: (request: Request) => Promise<ResponseRecord>;
  web?: boolean;
  memory?: boolean;
  budget?: number | false;
  cache?: boolean;
  logDir?: string;
  interactive?: {
    manager: ContextManager;
    signal: AbortSignal;
    execute: (
      call: Anthropic.ToolUseBlock,
      run: () => ReturnType<typeof executeCall>,
    ) => ReturnType<typeof executeCall>;
  };
};

export function redact(text: string) {
  for (const key of [
    process.env.AICREDITS_API_KEY,
    process.env.ANTHROPIC_AUTH_TOKEN,
    process.env.ANTHROPIC_API_KEY,
    process.env.FIRECRAWL_API_KEY,
    process.env.GITHUB_TOKEN,
  ]) {
    if (key)
      text = text
        .replaceAll(key, "[redacted]")
        .replaceAll(JSON.stringify(key).slice(1, -1), "[redacted]");
  }
  return text;
}

function createSender() {
  const client = new Anthropic({
    baseURL: "https://api.aicredits.in",
    authToken: process.env.AICREDITS_API_KEY,
  });
  return (request: Request) => client.messages.create(request);
}

export async function runAgent({
  root,
  task,
  send = createSender(),
  web = false,
  memory = true,
  budget = DEFAULT_BUDGET,
  cache = false,
  logDir,
  interactive,
}: AgentOptions) {
  // initialize context manager
  // context manager initialize state, memory and registry
  const manager =
    interactive?.manager ??
    (await ContextManager.initialize({
      root,
      task,
      memory,
      budget,
      cache,
      registry: createRegistry({ web, memory }),
    }));
  const state = manager.state;
  const dir = logDir ?? join("logs", state.sessionId);
  if (!interactive) await mkdir(dir, { recursive: true, mode: 0o700 });
  const record = (name: string, value: unknown) =>
    interactive
      ? Promise.resolve()
      : writeFile(
          join(dir, name + ".json"),
          redact(JSON.stringify(value, null, 2)),
          { flag: "wx", mode: 0o600 },
        );
  let output = "",
    reason = "turn_limit";
  try {
    for (let turn = 1; turn <= 20; turn++) {
      interactive?.signal.throwIfAborted();
      const base = "turn-" + turn;
      const req: Request = {
        model: "anthropic/claude-haiku-5-5",
        max_tokens: OUTPUT_TOKENS,
        ...manager.build(),
      };
      await record(base, req);
      const start = performance.now();
      let response: ResponseRecord;
      try {
        response = await send(req);
      } catch (error) {
        if (error instanceof BudgetExceeded) throw error;
        const failure = {
          turn,
          message: "Model request failed",
          status:
            error instanceof Anthropic.APIError ? error.status : undefined,
        };
        state.errors.push(failure);
        await record(base + "-error", {
          ...failure,
          latency_ms: performance.now() - start,
        });
        reason = "api_error";
        throw new Error(failure.message);
      }
      await record(base + "-response", {
        latency_ms: performance.now() - start,
        response,
      });
      manager.recordAssistant(response);
      const calls = response.content.filter(
        (block) => block.type === "tool_use",
      );
      if (response.stop_reason !== "tool_use" || !calls.length) {
        output = response.content
          .filter((block) => block.type === "text")
          .map((block) => block.text)
          .join("\n");
        reason = response.stop_reason ?? "unknown";
        break;
      }
      const results = [];
      for (const call of calls) {
        interactive?.signal.throwIfAborted();
        const run = () =>
          executeCall(manager.toolContext, call, manager.registry);
        results.push(
          await (interactive ? interactive.execute(call, run) : run()),
        );
      }
      await record(base + "-results", manager.recordToolResults(results));
    }
  } catch (error) {
    if (!(error instanceof BudgetExceeded)) throw error;
    reason = "context_budget";
    state.errors.push({ turn: state.stops.length + 1, message: error.message });
  } finally {
    await record("session", { reason, state });
  }
  return { output, reason, state };
}

if (import.meta.main) {
  const [root, ...words] = process.argv.slice(2);
  const task = words.join(" ");
  if (!root || !task) {
    console.error("Usage: bun run agent <root> <task>");
    process.exit(1);
  }
  try {
    const benchmark = process.env.AGENT_BENCH === "1";
    const { output, reason } = await runAgent({
      root,
      task,
      web: !benchmark && process.env.AGENT_WEB === "1",
      memory: !benchmark,
      budget: benchmark
        ? false
        : Number(process.env.AGENT_BUDGET ?? DEFAULT_BUDGET),
      cache: !benchmark && process.env.AGENT_CACHE === "1",
      logDir: benchmark ? "logs" : undefined,
    });
    if (output) console.log(redact(output));
    if (reason !== "end_turn") console.error("Stopped:", reason);
  } catch {
    console.error(
      "Agent failed. Check the project root, ripgrep and session logs.",
    );
    process.exitCode = 1;
  }
}
