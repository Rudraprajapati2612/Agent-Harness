import { GATEWAY, contextConfig, requestOutput } from "./ContextManager/config";
import { BudgetExceeded, estimateTokens } from "./ContextManager/budget";
import { EvidenceStore } from "./memory/evidence";
import { PageCache } from "./memory/pages";
import type { AgentState } from "./agent/state";
import { createInterface } from "node:readline";
import { realpath } from "node:fs/promises";
import Anthropic from "@anthropic-ai/sdk";
import { z } from "zod";
import { runAgent, redact, continuationSuffix } from "./agent/agent";
import { ContextManager } from "./ContextManager/manager";
import { orbitRegistry, intent, webConfig, diagnostics } from "./orbit/web";
import { WebError, publicURL } from "./tools/web_search/http";
import { executeCall } from "./tools/core/executor";
import { Gate, actions, type Patch } from "./orbit/actions";
import {
  recordUsage,
  capacity,
  fresh,
  model,
  Store,
  commitDialogue,
  restoreDialogue,
  safeDialogue,
} from "./orbit/session";

import { credentials, credentialFile } from "./orbit/credentials";

const root = await realpath(process.env.ORBIT_ROOT ?? process.cwd());
const store = new Store(root);
let session = fresh();
let evidence = new EvidenceStore(new PageCache(root));
const gate = new Gate();
const patches = new Map<string, Patch>();
const toolsEnabled = process.env.ORBIT_TOOLS === "1";
let writable = toolsEnabled;
let active: { id: number; controller: AbortController } | undefined;
let closed = false;
function send(event: Record<string, unknown>) {
  if (!closed)
    process.stdout.write(redact(JSON.stringify({ v: 1, ...event })) + "\n");
}
async function ready() {
  send({
    type: "ready",
    session: session.session,
    model,
    mode: writable ? "Agent" : "Read",
    sessions: await store.recent(),
  });
  send({ type: "usage", usage: session.usage });
  send({ type: "memory", notes: session.notes });
}
function close() {
  closed = true;
  active?.controller.abort();
  gate.reset();
}
process.on("SIGTERM", close);
process.stdout.on("error", close);

async function turn(id: number, text: string, signal: AbortSignal) {
  const emit = (e: Record<string, unknown>) => send({ ...e, id });
  const start = performance.now();
  const elapsed = () => (performance.now() - start) / 1000;
  const u = session.usage;
  u.rejected = undefined;
  let end: Record<string, unknown> = {
    type: "error",
    text: "Agent failed. Check workspace access, ripgrep and AGENT_BUDGET.",
  };
  const status = await credentials();
  const routing = intent(text);
  const external = routing.external;
  let firstFetch = true;
  const registry = orbitRegistry(external, {
    signal,
    async authorize(value) {
      if (redact(value) !== value)
        throw new WebError("Blocked credential in web request.");
      if (external && routing.url && firstFetch) {
        const initial = publicURL(routing.url);
        const github = initial.hostname === "github.com";
        if (
          value !== initial.href &&
          !(
            github &&
            value.replace(/\/$/, "") === initial.href.replace(/\/$/, "")
          )
        )
          throw new WebError("Fetch the exact user URL first.");
        firstFetch = false;
      }
      if (!external) {
        try {
          await gate.ask(
            id,
            signal,
            emit,
            "web:" + value,
            "Public web request: " + value,
            "Send this URL or search query outside the workspace.",
            "Only approve public input. Do not send local code or secrets.",
          );
        } catch {
          throw new WebError("Public web request denied.");
        }
      }
    },
  });
  if (writable && !external) {
    const { run, write } = actions(root, id, signal, gate, emit, patches);
    registry.register(run);
    registry.register(write);
  }
  let visible = "";
  let state: AgentState | undefined;
  let incomplete = false;
  const changed = new Set<string>();
  let modelStarted = false;
  let rejected = false;
  try {
    if (text.startsWith("!")) {
      if (!writable) {
        end = {
          type: "error",
          text: "Shell disabled. Set ORBIT_TOOLS=1 to enable approval-gated operations.",
        };
        return;
      }
      const command = text.slice(1).trim();
      if (!command || redact(command) !== command) {
        end = { type: "error", text: "Enter a command without credentials." };
        return;
      }
      const call = crypto.randomUUID();
      emit({ type: "tool", op: "Run", target: command, call });
      const r = await executeCall(
        { root },
        { id: call, name: "run_command", input: { command } },
        registry,
      );
      evidence.invalidate();
      if (r.isError) {
        emit({ type: "result", call, ok: false, detail: "Denied or failed" });
        end = {
          type: "error",
          text: "Command denied or failed. Check the command and workspace.",
        };
        return;
      }
      const { status, output } = JSON.parse(r.content);
      u.tools++;
      emit({
        type: "result",
        call,
        ok: status === 0,
        detail: "exit " + status,
      });
      if (output)
        emit({ type: "delta", message: crypto.randomUUID(), text: output });
      end = {
        type: "done",
        summary: elapsed().toFixed(2) + "s · exit " + status,
      };
      return;
    }
    try {
      for (const url of routing.urls)
        if (external || /@|token=|key=|signature=|password=/i.test(url))
          publicURL(url);
    } catch {
      end = {
        type: "error",
        text: "Invalid or unsupported public URL. Remove credentials or private addresses.",
      };
      return;
    }
    if (external) {
      const c = webConfig();
      if (!c.enabled) {
        end = {
          type: "error",
          text:
            "Web retrieval " +
            c.fetch.toLowerCase() +
            ". Set AGENT_WEB=1 in Orbit configuration.",
        };
        return;
      }
      if (!routing.url && !c.configured) {
        end = {
          type: "error",
          text: "Web search requires FIRECRAWL_API_KEY in Orbit configuration.",
        };
        return;
      }
    }
    if (redact(text) !== text) {
      end = { type: "error", text: "Remove credentials from the prompt." };
      return;
    }
    if (!process.env.AICREDITS_API_KEY) {
      end = {
        type: "error",
        text: `AI Credits · AICREDITS_API_KEY ${status}. Checked the environment and ${credentialFile}. Run orbit auth login in another terminal, then retry this prompt.`,
      };
      return;
    }
    const client = new Anthropic({
      baseURL: GATEWAY,
      apiKey: null,
      authToken: process.env.AICREDITS_API_KEY,
      maxRetries: 0,
    });
    function adapt(request: Anthropic.MessageCreateParamsNonStreaming) {
      if (external && !manager.state.stops.length)
        request.tool_choice = {
          type: "tool",
          name: routing.url ? "web_fetch" : "web_search",
          disable_parallel_tool_use: true,
        };
      if (writable && !external && request.system) {
        const writablePrompt = (text: string) =>
          text.replace(
            "You can read the project but cannot change or run it.",
            "You may request write_file and run_command. Each requires approval. Respect denials and never request credentials.",
          );
        request.system =
          typeof request.system === "string"
            ? writablePrompt(request.system)
            : request.system.map((block) => ({
                ...block,
                text: writablePrompt(block.text),
              }));
      }
      return request;
    }
    const config = contextConfig();
    const manager: ContextManager = await ContextManager.initialize({
      root,
      task: text,
      external,
      memory: !external,
      cache: process.env.AGENT_CACHE !== "0",
      budget: capacity,
      config,
      measure: (request) =>
        estimateTokens({
          ...adapt({ model, max_tokens: config.output, ...request }),
          stream: true,
        }),
      evidence: external ? undefined : evidence,
      registry,
    });
    if (!external)
      for (const note of session.notes.slice(-5))
        manager.state.memory.add(note, []);
    state = manager.state;
    state.userTurn = id;
    if (!external) restoreDialogue(session, state);
    const costBefore = u.cost ?? 0;
    let lastMessage = crypto.randomUUID();
    let lastFragment = "";
    const result = await runAgent({
      root,
      task: text,
      interactive: {
        manager,
        signal,
        async execute(call, run) {
          const args = (call.input ?? {}) as Record<string, unknown>;
          const op =
            (
              {
                read_file: "Read local",
                web_fetch:
                  typeof args.url === "string" &&
                  /github\.com\/[^/]+\/[^/]+/.test(args.url)
                    ? "Read remote"
                    : "Fetch URL",
                web_search: "Search web",
                list_files: "List",
                search_content: "Search code",
                search_files: "Search code",
                write_file: "Edit",
                run_command: "Run",
              } as Record<string, string>
            )[call.name] ?? call.name;
          let target = String(args.command ?? args.query ?? args.path ?? "");
          if (args.url) {
            try {
              const u = publicURL(String(args.url));
              target = u.host + u.pathname;
            } catch {
              target = "Invalid URL";
            }
          }
          emit({
            type: "tool",
            call: call.id,
            op,
            target: target.slice(0, 512),
          });
          const r = await run();
          u.tools++;
          let detail = (r.durationMs / 1000).toFixed(3) + "s";
          const web = call.name.startsWith("web_");
          if (web) {
            if (r.isError) detail = r.content + " · " + detail;
            else {
              const info = JSON.parse(r.content);
              detail =
                (info.kind ??
                  info.results.length +
                    (info.results.length === 1 ? " result" : " results")) +
                " · " +
                Buffer.byteLength(r.content) +
                " B · " +
                (info.cached ? "cached · " : "") +
                detail;
            }
          }
          if (call.name === "run_command" && !r.isError) {
            const status = JSON.parse(r.content).status;
            r.isError = status !== 0;
            detail = "exit " + status + " · " + detail;
          }
          if (call.name === "write_file" && !r.isError) {
            const patch = patches.get(String(args.path));
            if (patch) changed.add(patch.path);
            if (patch)
              detail =
                "+" + patch.added + " -" + patch.removed + " · " + detail;
          }
          emit({
            type: "result",
            call: call.id,
            ok: !r.isError,
            detail: r.isError && !web ? "Denied or failed · " + detail : detail,
          });
          emit({ type: "usage", usage: u });
          return r;
        },
      },
      async send(request) {
        signal.throwIfAborted();
        const outgoing = adapt({ ...request });
        const serialized = JSON.stringify(outgoing);
        const safe = redact(serialized);
        const prepared = JSON.parse(safe);
        // Never forward a modified signed assistant exchange.
        if (
          safe !== serialized &&
          outgoing.messages.some(
            (m, i) =>
              m.role === "assistant" &&
              JSON.stringify(m) !== JSON.stringify(prepared.messages[i]),
          )
        )
          throw Error("Unsafe assistant replay");
        const report = manager.state.budgets.at(-1);
        if (report) {
          report.estimatedInput = estimateTokens({ ...prepared, stream: true });
          if (report.estimatedInput > report.availableInput)
            throw new BudgetExceeded(report, "redacted", prepared);
          prepared.max_tokens = Math.min(
            prepared.max_tokens,
            requestOutput(config, report.estimatedInput, report.availableInput),
          );
        }
        const continuing = manager.state.phase === "continuation";
        if (!continuing) lastMessage = crypto.randomUUID();
        const message = lastMessage;
        if (visible && !continuing) visible += "\n\n";
        const startVisible = visible.length;
        const currentTrace = manager.state.traces.at(-1);
        if (currentTrace) currentTrace.outputLimit = prepared.max_tokens;
        modelStarted = true;
        u.requests++;
        let buffer = "";
        const keys = [
          process.env.AICREDITS_API_KEY,
          process.env.ANTHROPIC_API_KEY,
          process.env.ANTHROPIC_AUTH_TOKEN,
          process.env.FIRECRAWL_API_KEY,
          process.env.GITHUB_TOKEN,
        ].filter((k): k is string => !!k);
        const flush = (final: boolean) => {
          buffer = redact(buffer);
          let n = buffer.length;
          if (!final)
            for (const key of keys)
              for (let i = 1; i < key.length; i++)
                if (buffer.endsWith(key.slice(0, i)))
                  n = Math.min(n, buffer.length - i);
          if (n) {
            const text = buffer.slice(0, n);
            buffer = buffer.slice(n);
            visible += text;
            emit({ type: "delta", message, text });
          }
        };
        const stream = client.messages.stream(prepared, { signal });
        // Suppress claims about a remote task until a real result is available.
        const evidenced =
          !external ||
          manager.state.executions.some(
            (r) => !r.isError && r.name.startsWith("web_"),
          );
        stream.on("text", (delta) => {
          if (!evidenced) return;
          if (!visible) u.ttft = elapsed();
          buffer += delta;
          if (!continuing) flush(false);
        });
        const response = await stream.finalMessage().catch((error) => {
          rejected =
            error instanceof Anthropic.APIError &&
            (error.status === 401 || error.status === 403);
          throw error;
        });
        if (continuing)
          buffer = continuationSuffix(lastFragment, redact(buffer));
        flush(true);
        lastFragment = visible.slice(startVisible);
        const trace = manager.state.traces.at(-1);
        if (
          trace &&
          stream.request_id &&
          /^[a-zA-Z0-9_-]{1,128}$/.test(stream.request_id)
        )
          trace.providerRequestId = redact(stream.request_id);
        recordUsage(
          session,
          manager.state,
          response.usage,
          Array.isArray(prepared.system),
          prepared.max_tokens,
          response.stop_reason,
        );
        emit({ type: "usage", usage: u });
        return response;
      },
    });
    if (!external)
      session.notes = manager.state.memory.notes
        .slice(-20)
        .map((n) => safeDialogue(n.text, manager.state));
    if (result.reason === "max_tokens" || result.reason === "context_budget")
      incomplete = commitDialogue(
        session,
        result.state,
        visible,
        result.reason,
      );
    if (result.reason !== "end_turn") {
      const failure = result.state.failure;
      let detail = "";
      if (failure) {
        u.rejected = [failure.estimatedInput, failure.availableInput];
        detail =
          " · rejected " +
          failure.estimatedInput +
          " / " +
          failure.availableInput +
          " input tokens (" +
          failure.guard +
          ")";
        await store.saveFailure(failure).catch(() => {
          detail += " · diagnostic save failed";
        });
      }
      end = {
        type: "error",
        text: "Agent stopped · " + result.reason + detail,
      };
      return;
    }
    if (
      external &&
      !manager.state.executions.some(
        (r) => !r.isError && r.name.startsWith("web_"),
      )
    ) {
      end = {
        type: "error",
        text:
          manager.state.executions.find((r) => r.isError)?.content ??
          "No external source was retrieved.",
      };
      return;
    }
    commitDialogue(session, result.state, visible, result.reason);
    const files = [...patches.values()].filter((f) => changed.has(f.path));
    const changes = files.length
      ? files.length +
        " files changed +" +
        files.reduce((n, f) => n + f.added, 0) +
        " -" +
        files.reduce((n, f) => n + f.removed, 0) +
        " · "
      : "";
    const totals = result.state.tokens;
    end = {
      type: "done",
      summary:
        changes +
        elapsed().toFixed(2) +
        "s · " +
        totals.totalInput +
        "↓ " +
        totals.output +
        "↑" +
        (u.cost === undefined ? "" : " · $" + (u.cost - costBefore).toFixed(4)),
    };
  } catch {
    if (modelStarted)
      end = {
        type: "error",
        text: rejected
          ? "AI Credits denied access. Check orbit auth status, replace the key with orbit auth login and verify model access."
          : "AI Credits request failed. Check connectivity, model access and orbit auth status.",
      };
  } finally {
    u.seconds += elapsed();
    emit({ type: "usage", usage: u });
    emit({ type: "memory", notes: session.notes });
    const persistence = await store.save(session).catch(() => {
      send({
        type: "error",
        text: "Session could not be saved. Check storage permissions.",
      });
      return "failed";
    });
    if (state?.config.diagnostics)
      await store.saveTraces(session.session, state).catch(() => {
        send({
          type: "error",
          text: "Context diagnostics could not be saved.",
        });
      });
    if (process.env.ORBIT_CONTEXT_DIAGNOSTICS === "1")
      console.error(
        JSON.stringify({
          id,
          ...state?.evidence.stats,
          requests: state?.traces,
          persistence,
          incompleteSaved: Number(incomplete && persistence === "saved"),
        }),
      );
    evidence.finishTask();
    if (!closed && session.messages.length) await ready();
    active = undefined;
    emit(signal.aborted ? { type: "cancelled" } : end);
  }
}

const id = z.number().int().positive();
const schema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("initialize") }),
  z.object({ type: z.literal("diagnose"), probe: z.boolean().optional() }),
  z.object({ type: z.literal("change_mode") }),
  z.object({ type: z.literal("shutdown") }),
  z.object({ type: z.literal("submit"), id, text: z.string().min(1) }),
  z.object({ type: z.literal("cancel"), id }),
  z.object({ type: z.literal("resume"), session: z.string() }),
  z.object({
    type: z.literal("decide"),
    id,
    permission: z.string(),
    decision: z.enum(["once", "session", "deny", "explain"]),
  }),
]);
try {
  for await (const line of createInterface({
    input: process.stdin,
    crlfDelay: Infinity,
  })) {
    if (closed) break;
    const raw = JSON.parse(line);
    if (raw.v !== 1) throw Error();
    const c = schema.parse(raw);
    if (c.type === "shutdown") break;
    if (c.type === "diagnose") {
      const credential = await credentials();
      const tools = orbitRegistry().list();
      if (writable)
        tools.push("write_file (approval)", "run_command (approval)");
      send({
        type: "diagnostics",
        workspace: root,
        model,
        provider: "AI Credits",
        credential,
        web: await diagnostics(c.probe === true),
        permissions: tools.join(", "),
      });
      continue;
    }
    if (c.type === "initialize") {
      await credentials();
      await ready();
      continue;
    }
    if (c.type === "cancel") {
      if (active?.id === c.id) active.controller.abort();
      continue;
    }
    if (c.type === "decide") {
      gate.decide(c.id, c.permission, c.decision);
      continue;
    }
    if (active) {
      send({ type: "error", text: "Agent busy" });
      continue;
    }
    if (c.type === "change_mode") {
      if (!toolsEnabled)
        send({
          type: "error",
          text: "Read only · Set ORBIT_TOOLS=1 before launch to enable approval-gated Agent mode.",
        });
      else {
        gate.reset();
        writable = !writable;
        await ready();
      }
      continue;
    }
    if (c.type === "resume") {
      const data = await store.load(c.session).catch(() => null);
      if (!data) {
        send({ type: "error", text: "Session unavailable" });
        continue;
      }
      gate.reset();
      patches.clear();
      session = data;
      evidence = new EvidenceStore(new PageCache(root));
      send({ type: "history", messages: data.messages });
      await ready();
      continue;
    }
    active = { id: c.id, controller: new AbortController() };
    void turn(c.id, c.text, active.controller.signal);
  }
} catch {
  send({ type: "error", text: "Invalid Orbit protocol input" });
} finally {
  close();
}
