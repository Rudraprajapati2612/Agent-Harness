import { schedule } from "../tools/core/schedule";
import { allocation, capabilities, cost } from "./policy";
import { budgetFailure } from "../ContextManager/diagnostics";
import {
  MODEL,
  GATEWAY,
  contextConfig,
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
  send?: (request: Request, signal: AbortSignal) => Promise<ResponseRecord>;
  web?: boolean;
  memory?: boolean;
  budget?: number | false;
  config?: ContextConfig;
  cache?: boolean;
  logDir?: string;
  interactive?: {
    manager: ContextManager;
    lifecycle?: (label: string) => void;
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

export async function checkCount(
  client: Anthropic,
  request: Request,
  signal: AbortSignal,
  limit: number,
  estimate: number,
) {
  if (
    estimate < limit * 0.8 ||
    !capabilities(GATEWAY, request.model).countTokens
  )
    return;
  const { model, messages, tools, system, thinking, tool_choice } = request;
  const count = await client.messages
    .countTokens(
      { model, messages, tools, system, thinking, tool_choice },
      { signal, timeout: 5000, maxRetries: 0 },
    )
    .catch(() => undefined);
  signal.throwIfAborted();
  if (count && count.input_tokens > limit)
    throw new BudgetExceeded(
      {
        estimatedInput: count.input_tokens,
        availableInput: limit,
        pruned: 0,
        compacted: 0,
      },
      "standalone",
      request as RequestContext,
    );
  return count?.input_tokens;
}
function createSender(manager: ContextManager) {
  const client = new Anthropic({
    baseURL: GATEWAY,
    maxRetries: 0,
    apiKey: null,
    authToken:
      process.env.AICREDITS_API_KEY ?? process.env.ANTHROPIC_AUTH_TOKEN,
  });
  return async (request: Request, signal: AbortSignal) => {
    const limit =
      manager.state.budgets.at(-1)?.availableInput ??
      manager.state.config.input;
    const measured =
      manager.state.budgets.at(-1)?.estimatedInput ??
      manager.estimator.estimate(estimateTokens(request));
    const count = await checkCount(client, request, signal, limit, measured);
    if (count !== undefined) manager.applyCount(count, request);
    return client.messages.create(request, { signal });
  };
}

export async function runAgent({
  root,
  task,
  send,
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
  const transmit = send ?? createSender(manager);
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
  let original: RequestContext | undefined;
  const started = performance.now();
  let continuation: RequestContext | undefined;
  let output = "",
    reason = "turn_limit";
  try {
    for (let turn = 1; turn <= MAX_TURNS; turn++) {
      interactive?.signal.throwIfAborted();
      const base = "turn-" + turn;
      interactive?.lifecycle?.("Assembling context");
      const assemblyStart = performance.now();
      if (!continuation) await manager.validateSources();
      const context = continuation ?? manager.build();
      if (!continuation) original = context;
      const disable =
        state.phase !== "investigation" &&
        capabilities(GATEWAY, MODEL).disableThinking;
      const req = {
        model: MODEL,
        max_tokens: state.config.output,
        ...context,
        ...(disable && { thinking: { type: "disabled" as const } }),
      };
      const size = interactive
        ? estimateTokens(req)
        : manager.preflight(req, "standalone");
      const limit = state.budgets.at(-1)?.availableInput ?? state.config.input;
      const measured = state.budgets.at(-1)?.estimatedInput ?? size;
      req.max_tokens = allocation(state, Math.max(measured, size), limit);
      const trace = state.traces.at(-1);
      if (trace)
        Object.assign(trace, {
          outputLimit: req.max_tokens,
          reason: state.phaseReason,
          policy: disable ? "disabled" : "provider default",
          stage: continuation
            ? "continuation"
            : state.phase === "synthesis"
              ? "synthesis"
              : turn === 1
                ? "planning"
                : state.executions.at(-1)?.isError
                  ? "recovery"
                  : "evidence interpretation",
          assemblyMs: performance.now() - assemblyStart,
          continuations: state.continuations,
        });
      if (req.max_tokens < 1) {
        reason = continuation ? "max_tokens" : "session_budget";
        break;
      }
      await record(base, req);
      const start = performance.now();
      let response: ResponseRecord;
      try {
        const timeout = AbortSignal.timeout(state.config.timeout);
        const signal = interactive
          ? AbortSignal.any([interactive.signal, timeout])
          : timeout;
        response = await Promise.race([
          transmit(req, signal),
          new Promise<never>((_, reject) =>
            signal.addEventListener("abort", () => reject(signal.reason), {
              once: true,
            }),
          ),
        ]);
        const u = response.usage;
        if (u)
          state.spent +=
            cost(
              u.input_tokens ?? 0,
              u.output_tokens ?? 0,
              u.cache_read_input_tokens ?? 0,
              u.cache_creation_input_tokens ?? 0,
            ) ?? 0;
        if (trace) trace.providerMs = performance.now() - start;
      } catch (error) {
        if (trace)
          trace.error = interactive?.signal.aborted
            ? "cancelled"
            : error instanceof Error && error.name === "TimeoutError"
              ? "timeout"
              : "provider failure";
        interactive?.signal.throwIfAborted();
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
      if (response.stop_reason === "tool_use") {
        const ids = new Set(state.executions.map((e) => e.id));
        const invalid = response.content.some((b) => {
          if (b.type !== "tool_use") return false;
          if (
            !b.id ||
            !b.name ||
            ids.has(b.id) ||
            !b.input ||
            typeof b.input !== "object" ||
            Array.isArray(b.input)
          )
            return true;
          ids.add(b.id);
          return false;
        });
        if (invalid) {
          reason = continuation ? "max_tokens" : "invalid_tool_call";
          if (trace) trace.error = "invalid tool call";
          break;
        }
      }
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
        if (
          continuation &&
          (!suffix.trim() ||
            calls.length ||
            !["max_tokens", "end_turn"].includes(reason))
        ) {
          reason = "max_tokens";
        } else if (reason === "max_tokens" && turn < MAX_TURNS) {
          continuation = manager.continuation(original!, redact(output));
          if (continuation) continue;
        } else if (reason === "tool_use") {
          reason = "turn_limit";
        }
        break;
      }
      const toolStart = performance.now();
      interactive?.lifecycle?.("Executing tools");
      const results = await schedule(
        calls,
        state.config,
        async (call) => {
          const run = () =>
            executeCall(manager.toolContext, call, manager.registry);
          return interactive ? interactive.execute(call, run) : run();
        },
        interactive?.signal,
      ).catch((error) => {
        if (trace)
          trace.error = interactive?.signal.aborted
            ? "cancelled"
            : "tool failure";
        if (error instanceof Error && error.name === "TimeoutError") return;
        throw error;
      });
      if (!results) {
        reason = "tool_timeout";
        break;
      }
      if (trace) trace.toolMs = performance.now() - toolStart;
      interactive?.lifecycle?.("Assembling context");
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
    output ||= state.messages
      .flatMap((m) =>
        m.role === "assistant" && Array.isArray(m.content)
          ? m.content.flatMap((b) => (b.type === "text" ? [b.text] : []))
          : [],
      )
      .join("\n");
    state.errors.push({ turn: state.stops.length + 1, message: error.message });
  } finally {
    const lastTrace = state.traces.at(-1);
    if (lastTrace) {
      lastTrace.termination = interactive?.signal.aborted
        ? "cancelled"
        : reason;
      lastTrace.taskMs = performance.now() - started;
    }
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
