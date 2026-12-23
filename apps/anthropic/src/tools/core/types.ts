import Anthropic from "@anthropic-ai/sdk";

export interface ToolContext{
    root : string
}

export interface AgentTool{
    defination : Anthropic.Tool;

    execute(
        input : unknown,
        context : ToolContext
    ) : Promise<string>
}