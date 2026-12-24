import { z } from "zod";
import type Anthropic from "@anthropic-ai/sdk";
import {
  asResult,
  type AgentTool,
  type ToolContext,
  type ToolResult,
} from "./types";

interface ToolConfig<T extends z.ZodObject> {
  name: string;
  description: string;
  schema: T;
  execute(
    input: z.output<T>,
    context: ToolContext,
  ): Promise<string | ToolResult>;
}

export function defineTool<T extends z.ZodObject>(config: ToolConfig<T>) {
  const definition: Anthropic.Tool = {
    name: config.name,
    description: config.description,
    input_schema: z.toJSONSchema(config.schema, {
      io: "input",
    }) as Anthropic.Tool["input_schema"],
  };

  async function executeResult(input: unknown, context: ToolContext) {
    return asResult(await config.execute(config.schema.parse(input), context));
  }

  return {
    definition,
    executeResult,
    async execute(input, context) {
      return (await executeResult(input, context)).content;
    },
  } satisfies AgentTool;
}
