import { progressError } from "../../memory/progress";
import { FileReadError } from "../filesystem/document";
import { WebError } from "../web_search/http";
import { registry as defaultRegistry } from "..";
import { asResult, type ToolContext, type ToolResult } from "./types";
import type { ToolRegistry } from "./registry";

export async function runToolResult(
  context: ToolContext,
  name: string,
  input: unknown,
  registry: ToolRegistry = context.registry ?? defaultRegistry,
): Promise<ToolResult> {
  const tool = registry.get(name);
  return tool.executeResult
    ? tool.executeResult(input, context)
    : asResult(await tool.execute(input, context));
}

export async function runTool(
  root: string,
  name: string,
  input: unknown,
): Promise<string> {
  return defaultRegistry.get(name).execute(input, { root });
}

export interface ToolExecution extends ToolResult {
  id: string;
  name: string;
  durationMs: number;
  isError: boolean;
}

// The runner owns execution. Even failed calls must get a matching tool_result.
export async function executeCall(
  context: ToolContext,
  call: { id: string; name: string; input: unknown },
  registry: ToolRegistry = context.registry ?? defaultRegistry,
): Promise<ToolExecution> {
  const { id, name, input } = call;
  const start = performance.now();
  let result: ToolResult;
  let isError = false;
  try {
    result = await runToolResult(context, name, input, registry);
  } catch (error) {
    isError = true;
    // Do not return third-party HTTP response bodies or filesystem details.
    result = asResult(
      (name === "update_progress" ? progressError(error) : undefined) ??
        (error instanceof WebError || error instanceof FileReadError
          ? error.message
          : error instanceof Error && error.name === "ZodError"
            ? "Invalid arguments. Check the tool input schema."
            : "Tool failed. Check the tool name, access and input."),
    );
  }
  const recovery =
    context.config?.filter &&
    typeof input === "object" &&
    input &&
    "command" in input &&
    typeof input.command === "string" &&
    input.command.startsWith(":orbit-output ");
  if (name === "write_file" || (name === "run_command" && !recovery)) {
    context.evidence?.invalidate();
    await context.repository?.refresh();
  }
  return {
    id,
    name,
    ...result,
    isError,
    durationMs: performance.now() - start,
  };
}
