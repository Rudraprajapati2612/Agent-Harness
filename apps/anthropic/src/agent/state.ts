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
  ) {
    this.messages = [{ role: "user", content: task }];
  }

  assertReady() {
    if (this.pending.length) throw new Error("Missing tool results");
    if (this.messages.at(-1)?.role !== "user")
      throw new Error("The session has finished");
  }

  recordAssistant(response: ResponseRecord) {
    this.assertReady();
    const content = structuredClone(response.content);
    for (const b of content) if (b.type === "text") this.evidence.link(b.text);
    this.pending = content.filter((block) => block.type === "tool_use");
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

  recordToolResults(results: ToolExecution[]) {
    const ordered = this.orderedResults(results);
    const turn = this.stops.length;
    const blocks = ordered.map((result): Anthropic.ToolResultBlockParam => {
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
        // Web tools already include provenance and pagination in their JSON.
        content:
          !isError &&
          (name === "web_fetch" ||
            name === "web_search" ||
            name === "web_scrape")
            ? content
            : JSON.stringify({ content, metadata }),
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
