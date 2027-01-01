import { formatResult } from "../tools/core/format";
import { contextConfig } from "../ContextManager/config";
import { EvidenceStore } from "../memory/evidence";
import { SessionMemory } from "../memory/session";
import type { BudgetReport } from "../ContextManager/budget";
import type Anthropic from "@anthropic-ai/sdk";
import type { ToolExecution } from "../tools/core/executor";

export type ResponseRecord = Pick<
  Anthropic.Message,
  "content" | "stop_reason"
> & { usage?: Partial<Anthropic.Usage> };

export class AgentState {
  // First raw exchange represented in the current append-only transcript.
  historyStart?: number;
  phase: "investigation" | "synthesis" | "continuation" = "investigation";
  priorTokens = 0;
  spent = 0;
  previousOutput = 0;
  continuations = 0;
  gaps = 0;
  phaseReason = "initial investigation";
  transition(phase: AgentState["phase"], reason: string) {
    this.phase = phase;
    this.phaseReason = reason;
  }
  resets = 0;
  lastReset?: {
    request: number;
    reason: "repeated_reads" | "watermark";
    latencyMs?: number;
    before: number;
    after: number;
    retained: number;
    removed: number;
    deferred: number;
    attempt: number;
    pairs: number;
    retainedTokens: number;
    removedTokens: number;
  };
  rereadLoops = 0;
  failure?: import("../ContextManager/diagnostics").BudgetFailure;
  previousPayload = new Map<string, bigint>();
  userTurn = 1;
  readonly traces: import("../ContextManager/diagnostics").Trace[] = [];
  optionalHistory = false;
  dialogueCommitted = false;
  readonly memory = new SessionMemory();
  readonly budgets: BudgetReport[] = [];
  readonly sessionId = crypto.randomUUID();
  readonly messages: Anthropic.MessageParam[];
  readonly executions: ToolExecution[] = [];
  readonly filesRead: string[] = [];
  readonly errors: { turn: number; message: string; id?: string }[] = [];
  readonly truncations: { turn: number; reason: string; id?: string }[] = [];
  readonly stops: Anthropic.Message["stop_reason"][] = [];
  readonly tokens = {
    input: 0,
    cacheRead: 0,
    cacheWrite: 0,
    totalInput: 0,
    output: 0,
    peakInput: 0,
  };
  private pending: Anthropic.ToolUseBlock[] = [];

  constructor(
    readonly task: string,
    readonly memoryEnabled = true,
    readonly evidence = new EvidenceStore(),
    readonly config = contextConfig(),
  ) {
    this.messages = [{ role: "user", content: task }];
  }

  assertReady() {
    if (this.pending.length) throw new Error("Missing tool results");
    if (this.messages.at(-1)?.role !== "user")
      throw new Error("The session has finished");
  }

  recordAssistant(response: ResponseRecord) {
    if (this.phase === "continuation" && this.stops.at(-1) === "max_tokens") {
      // The truncated assistant remains audit-only, never a tool invocation.
      this.messages.push({
        role: "user",
        content: "Finish the answer without tools.",
      });
    } else this.assertReady();
    const content = structuredClone(response.content);
    for (const b of content) if (b.type === "text") this.evidence.link(b.text);
    this.pending =
      response.stop_reason === "tool_use"
        ? content.filter((block) => block.type === "tool_use")
        : [];
    if (response.stop_reason === "tool_use") {
      const ids = new Set(this.executions.map((r) => r.id));
      for (const call of this.pending) {
        if (ids.has(call.id)) throw Error("Duplicate tool call ID");
        ids.add(call.id);
      }
    }
    this.messages.push({ role: "assistant", content });
    this.stops.push(response.stop_reason);
    const u = response.usage;
    const input = u?.input_tokens ?? 0,
      read = u?.cache_read_input_tokens ?? 0,
      write = u?.cache_creation_input_tokens ?? 0;
    const totals = this.tokens;
    totals.input += input;
    totals.cacheRead += read;
    totals.cacheWrite += write;
    totals.totalInput += input + read + write;
    this.previousOutput = u?.output_tokens ?? 0;
    totals.output += u?.output_tokens ?? 0;
    totals.peakInput = Math.max(totals.peakInput, input + read + write);
    if (
      response.stop_reason === "max_tokens" ||
      response.stop_reason === "model_context_window_exceeded"
    ) {
      this.truncations.push({
        turn: this.stops.length,
        reason: response.stop_reason,
      });
    }
  }

  orderedResults(results: ToolExecution[], calls = this.pending) {
    const byId = new Map(results.map((r) => [r.id, r]));
    if (
      !calls.length ||
      calls.length !== results.length ||
      byId.size !== calls.length
    )
      throw new Error("Expected one result per tool call");
    return calls.map((call) => {
      const result = byId.get(call.id);
      if (result?.name !== call.name) throw new Error("Mismatched tool result");
      byId.delete(call.id);
      return structuredClone(result);
    });
  }

  recordToolResults(results: ToolExecution[], bodies?: string[]) {
    const ordered = this.orderedResults(results);
    const turn = this.stops.length;
    const blocks = ordered.map((result, i): Anthropic.ToolResultBlockParam => {
      const { id, name, content, metadata, isError } = result;
      this.executions.push(result);
      if (this.memoryEnabled) this.memory.observe(turn, result);
      if (isError) this.errors.push({ turn, id, message: content });
      else if (
        (name === "read_file" || name === "read_files") &&
        metadata.source
      )
        this.filesRead.push(metadata.source);
      if (metadata.truncated) this.truncations.push({ turn, id, reason: name });
      return {
        type: "tool_result",
        tool_use_id: id,
        is_error: isError,
        content: bodies?.[i] ?? formatResult(result, this.config),
      };
    });
    ordered.forEach((r, i) =>
      this.evidence.register(r, turn, blocks[i]!.content as string, this.task),
    );
    for (const n of this.memory.notes)
      if (n.evidence.length) this.evidence.link(n.text, n.evidence);
    this.messages.push({ role: "user", content: blocks });
    this.pending = [];
    return structuredClone(blocks);
  }
}
