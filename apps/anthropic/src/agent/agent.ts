import { budgetFailure } from "../ContextManager/diagnostics";
import {
  MODEL,
  GATEWAY,
  contextConfig,
  requestOutput,
  type ContextConfig,
} from "../ContextManager/config";
import {
  BudgetExceeded,
  estimateTokens,
  type RequestContext,
} from "../ContextManager/budget";
import Anthropic from "@anthropic-ai/sdk";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ContextManager } from "../ContextManager/manager";
import { createRegistry } from "../tools";
import { executeCall } from "../tools/core/executor";
import type { ResponseRecord } from "./state";

const MAX_TURNS = 20;
type Request = Anthropic.MessageCreateParamsNonStreaming;
type AgentOptions = {
  root: string;
  task: string;
  send?: (request: Request) => Promise<ResponseRecord>;
  web?: boolean;
  memory?: boolean;
  budget?: number | false;
  config?: ContextConfig;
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

// A model can echo the last sentence before continuing. Only trim a
// substantial exact overlap, preserving short repeated code and punctuation.
export function continuationSuffix(previous: string, next: string) {
  if (!previous) return next;
  if (next.startsWith(previous)) return next.slice(previous.length);
  for (let n = Math.min(12000, previous.length, next.length); n >= 32; n--)
    if (previous.endsWith(next.slice(0, n))) return next.slice(n);
  return next;
}

function createSender() {
  const client = new Anthropic({
    baseURL: GATEWAY,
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
  config = contextConfig(),
  budget = config.window,
  cache = budget !== false && process.env.AGENT_CACHE !== "0",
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
      config,
      cache,
      registry: createRegistry({
        web,
        memory,
        filter: config.filter,
        lines: config.lines,
      }),
    }));
  manager.startRun();
  const state = manager.state;
  const dir = logDir ?? join("logs", state.sessionId);
  if (!interactive) await mkdir(dir, { recursive: true, mode: 0o700 });
  const record = (name: string, value: unknown) =>
    interactive || (state.config.diagnostics && name !== "session")
      ? Promise.resolve()
      : writeFile(
          join(dir, name + ".json"),
          redact(JSON.stringify(value, null, 2)),
          { flag: "wx", mode: 0o600 },
        );
  let continuation: RequestContext | undefined;
  let output = "",
    reason = "turn_limit";
  try {
    for (let turn = 1; turn <= MAX_TURNS; turn++) {
      interactive?.signal.throwIfAborted();
      const base = "turn-" + turn;
      const req = {
        model: MODEL,
        max_tokens: state.config.output,
        ...(continuation ?? manager.build()),
      };
      const size = estimateTokens(req);
      const limit = state.budgets.at(-1)?.availableInput ?? state.config.input;
      if (!interactive && size > limit)
        throw new BudgetExceeded(
          {
            availableInput: limit,
            estimatedInput: size,
            pruned: 0,
            compacted: 0,
          },
          "standalone",
          req,
        );
      const measured = state.budgets.at(-1)?.estimatedInput ?? size;
      req.max_tokens = requestOutput(
        state.config,
        Math.max(measured, size),
        limit,
      );
      const trace = state.traces.at(-1);
      if (trace) trace.outputLimit = req.max_tokens;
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
        if (continuation && !interactive?.signal.aborted) {
          reason = "max_tokens";
          break;
        }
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
      if (
        response.stop_reason !== "tool_use" ||
        !calls.length ||
        req.tool_choice?.type === "none"
      ) {
        const text = response.content
          .filter((block) => block.type === "text")
          .map((block) => block.text)
          .join("\n");
        const suffix = continuation ? continuationSuffix(output, text) : text;
        output += suffix;
        reason = response.stop_reason ?? "unknown";
        if (continuation) {
          if (reason !== "end_turn" || !suffix.trim() || calls.length)
            reason = "max_tokens";
        } else if (reason === "max_tokens" && turn < MAX_TURNS) {
          continuation = manager.continuation(req, redact(text));
          if (continuation) continue;
        } else if (reason === "tool_use") {
          reason = "turn_limit";
        }
        break;
      }
      const results = [];

      for (const call of calls) {
        interactive?.signal.throwIfAborted();
        const run = () =>
          executeCall(manager.toolContext, call, manager.registry);
        const result = await (interactive
          ? interactive.execute(call, run)
          : run());
        results.push(result);
      }
      await record(
        base + "-results",
        manager.recordToolResults(results, turn === MAX_TURNS - 1),
      );
    }
  } catch (error) {
    if (!(error instanceof BudgetExceeded)) throw error;
    reason = "context_budget";
    state.failure = budgetFailure(state, error);
    if (!interactive)
      await writeFile(
        join(dir, "context-failure.json"),
        JSON.stringify(state.failure),
        { flag: "wx", mode: 0o600 },
      );
    output = state.messages
      .flatMap((m) =>
        m.role === "assistant" && Array.isArray(m.content)
          ? m.content.flatMap((b) => (b.type === "text" ? [b.text] : []))
          : [],
      )
      .join("\n");
    state.errors.push({ turn: state.stops.length + 1, message: error.message });
  } finally {
    const lastTrace = state.traces.at(-1);
    if (lastTrace) lastTrace.termination = reason;
    await record(
      "session",
      state.config.diagnostics || state.failure
        ? {
            reason,
            requests: state.traces,
            counters: state.evidence.stats,
            failure: state.failure,
          }
        : { reason, state },
    );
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
      budget: benchmark ? false : contextConfig().window,
      cache: !benchmark && process.env.AGENT_CACHE !== "0",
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
