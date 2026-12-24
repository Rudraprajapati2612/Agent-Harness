import {z} from "zod";

import Anthropic from "@anthropic-ai/sdk";

import type { AgentTool,ToolContext } from "./types";

//  it show what developer must provide when creating new tool 
interface ToolConfig<T extends z.ZodObject> {
    name : string;
    description : string;
    schema : T;

    execute:(
        input : z.output<T>,
        contex : ToolContext
    ) => Promise<string>;
}

export function defineTool<T extends z.ZodObject>(
    config : ToolConfig<T>
): AgentTool{
    const definition : Anthropic.Tool = {
        name : config.name,
        description : config.description,

        input_schema : z.toJSONSchema(config.schema,{
            io : "input"
        }) as Anthropic.Tool["input_schema"]
    };
    
    return {
        definition,

        async execute(input, context) {
            const validateInput = config.schema.parse(input);
            return config.execute(
                validateInput,
                context
            )
        },
    }
}