import { updateNotesTool, readNotesTool } from "./notes";
import { searchFilesTool, searchContentTool } from "./filesystem/search";
import { ToolRegistry } from "./core/registry";
import { listFileTool } from "./filesystem/list_file";
import { readfileTool } from "./filesystem/read_file";
import { webSearchTool, webScrapeTool } from "./web_search/web";

export function createRegistry({ web = true, memory = false } = {}) {
  const registry = new ToolRegistry();
  for (const tool of [
    listFileTool,
    readfileTool,
    searchFilesTool,
    searchContentTool,
  ])
    registry.register(tool);
  if (web) {
    registry.register(webSearchTool);
    registry.register(webScrapeTool);
  }
  if (memory) {
    registry.register(updateNotesTool);
    registry.register(readNotesTool);
  }
  return registry;
}

export const registry = createRegistry();
export const tools = registry.getDefinitions();
export { registry as registery, tools as tool };
