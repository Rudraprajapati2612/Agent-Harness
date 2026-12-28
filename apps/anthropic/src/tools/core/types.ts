import type { SessionMemory } from "../../memory/session";
import type Anthropic from "@anthropic-ai/sdk";
import type { RepositoryIndex } from "../../retrieval/repository";

export interface ToolContext {
  root: string;
  evidence?: import("../../memory/evidence").EvidenceStore;
  memory?: SessionMemory;
  repository?: RepositoryIndex;
}

export interface ToolResult {
  file?: import("../../memory/pages").FilePage;
  content: string;
  metadata: {
    source?: string;
    retrievable: boolean;
    truncated: boolean;
    // File offsets count UTF-16 code units. Search cursors count matches.
    offset?: number;
    nextOffset?: number;
    totalChars?: number;
    sources?: string[];
    indexLimited?: boolean;
  };
}

export interface AgentTool {
  definition: Anthropic.Tool;
  execute(input: unknown, context: ToolContext): Promise<string>;
  executeResult?(input: unknown, context: ToolContext): Promise<ToolResult>;
}

export function asResult(value: string | ToolResult): ToolResult {
  return typeof value === "string"
    ? { content: value, metadata: { retrievable: false, truncated: false } }
    : value;
}
