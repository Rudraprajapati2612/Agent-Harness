import type { SessionMemory } from "../../memory/session";
import type Anthropic from "@anthropic-ai/sdk";
import type { RepositoryIndex } from "../../retrieval/repository";

export interface ToolContext {
  root: string;
  registry?: import("./registry").ToolRegistry;
  config?: import("../../ContextManager/config").ContextConfig;
  pageBudget?: number;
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
    // File offsets use one-based lines when lines is present, otherwise UTF-16. Search cursors count hits.
    offset?: number;
    nextOffset?: number;
    totalChars?: number;
    sources?: string[];
    indexLimited?: boolean;
    listing?: { files: number; dirs: number; ignored: number; shown: number };
    lines?: {
      start: number;
      end: number;
      total: number;
      requestedLimit?: number;
    };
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
