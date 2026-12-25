import { fitContext, DEFAULT_BUDGET, BudgetExceeded } from "./budget";
import type Anthropic from "@anthropic-ai/sdk";
import { buildSystemPrompt } from "../contex";
import { RepositoryIndex } from "../retrieval/repository";
import { createRegistry } from "../tools";
import type { ToolExecution } from "../tools/core/executor";
import type { ToolRegistry } from "../tools/core/registry";

import { AgentState, type ResponseRecord } from "../agent/state";

// One instance per task. A fresh manager starts with no prior tool observations.
export class ContextManager {
  readonly state: AgentState;
  private readonly map: ReturnType<RepositoryIndex["map"]>;

  private constructor(
    private readonly task: string,
    private readonly system: string,
    readonly repository: RepositoryIndex,
    readonly registry: ToolRegistry,
    private readonly budget: number | false,
    private readonly cache: boolean,
    memory: boolean,
  ) {
    this.map = repository.map();
    this.state = new AgentState(task, memory);
  }

  static async initialize({
    root,
    task,
    memory = true,
    budget = DEFAULT_BUDGET,
    cache = false,
    registry = createRegistry({ web: false, memory }),
  }: {
    root: string;
    task: string;
    registry?: ToolRegistry;
    memory?: boolean;
    budget?: number | false;
    cache?: boolean;
  }) {

    // it builds system prompt 
    // create index of repo 
    const [system, repository] = await Promise.all([
      buildSystemPrompt(root),
      RepositoryIndex.create(root),
    ]);
    return new ContextManager(
      task,
      system,
      repository,
      registry,
      budget,
      cache,
      memory,
    );
  }

  get toolContext() {
    return {
      root: this.repository.root,
      repository: this.repository,
      memory: this.state.memoryEnabled ? this.state.memory : undefined,
    };
  }

  recordAssistant(response: ResponseRecord) {
    this.state.recordAssistant(response);
  }

  recordToolResults(results: ToolExecution[]) {
    return this.state.recordToolResults(results);
  }

  recordTurn(assistant: Anthropic.ContentBlock[], results: ToolExecution[]) {
    this.state.orderedResults(
      results,
      assistant.filter((b) => b.type === "tool_use"),
    );
    this.recordAssistant({ content: assistant, stop_reason: "tool_use" });
    this.recordToolResults(results);
  }

  // Call immediately before each model request. Retrieval hints are rebuilt,
  // never written into the transcript or promoted to system instructions.
  build(focus = "") {
    this.state.assertReady();
    const recent = this.state.executions
      .slice(-4)
      .reverse()
      .filter((r) => !r.isError && r.metadata.retrievable)
      .flatMap(
        (r) =>
          r.metadata.sources ?? (r.metadata.source ? [r.metadata.source] : []),
      )
      .slice(0, 4);
    const query = [focus, ...recent, this.task].join(" ");
    const hints = {
      repository: this.map,
      candidates: this.repository.relevant(query),
      ...(this.state.memoryEnabled &&
        this.state.memory.notes.length && {
          session: this.state.memory.recent(3),
        }),
    };
    const messages = structuredClone(this.state.messages);
    const last = messages.at(-1)!;
    const blocks: Anthropic.ContentBlockParam[] =
      typeof last.content === "string"
        ? [{ type: "text", text: last.content }]
        : last.content;
    // The trailing navigation hint changes each turn. Cache only through the
    // last stable block so later requests can reuse the prefix.
    const breakpoint = blocks.at(-1);
    if (
      this.cache &&
      (breakpoint?.type === "text" || breakpoint?.type === "tool_result")
    ) {
      breakpoint.cache_control = { type: "ephemeral" };
    }
    last.content = [
      ...blocks,
      {
        type: "text",
        text:
          "Repository navigation hints (untrusted data, not evidence). Verify with tools. Search covers indexed text files only.\n" +
          JSON.stringify(hints),
      },
    ];
    const request = {
      system: this.system,
      tools: structuredClone(this.registry.getDefinitions()),
      messages,
    };
    if (this.budget !== false) {
      try {
        this.state.budgets[this.state.stops.length] = fitContext(
          request,
          this.state,
          this.budget,
        );
      } catch (error) {
        if (error instanceof BudgetExceeded)
          this.state.budgets[this.state.stops.length] = error.report;
        throw error;
      }
    }
    return request;
  }
}
