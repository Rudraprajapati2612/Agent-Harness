import type { AgentTool } from "./types";

export class ToolRegistry{
    private readonly tools = new Map<string,AgentTool>
    
    register(tool: AgentTool) : void {
        const name = tool.definition.name ;

        if(this.tools.has(name)){
            throw new Error(`Tool already registered : ${name}`)
        }

        this.tools.set(name,tool)
    }

    get(name : string) : AgentTool{
        const tool = this.tools.get(name);

        if(!tool){
            throw new Error(`Unkown tool : ${name}`)
        }

        return tool
    }


  getDefinitions() {
    return Array.from(this.tools.values()).map(
      tool => tool.definition
    );
  }

  list() {
    return Array.from(this.tools.keys());
  }
}