import { registery } from "..";

export async function runTool(root: string, name : string, input : unknown) : Promise<string>{
    const tool = registery.get(name);
    
    return tool.execute(input, {root}); 
}