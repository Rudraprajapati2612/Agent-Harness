import type { AgentTool } from "./types";

export class ToolRegistry {
  private readonly tools = new Map<string, AgentTool>();

  register(tool: AgentTool): void {
    const name = tool.definition.name;

    if (this.tools.has(name)) {
      throw new Error(`Tool already registered : ${name}`);
    }

    this.tools.set(name, tool);
  }

  get(name: string): AgentTool {
    // Accept the former spelling without advertising a duplicate tool.
    const tool =
      this.tools.get(name) ??
      (name === "web_scrape" ? this.tools.get("web_fetch") : undefined) ??
      (name === "read_files" ? this.tools.get("read_file") : undefined);

    if (!tool) {
      throw new Error(`Unknown tool : ${name}`);
    }

    return tool;
  }

  getDefinitions() {
    return Array.from(this.tools.values()).map((tool) => tool.definition);
  }

  list() {
    return Array.from(this.tools.keys());
  }
}
