import { updateNotesTool, readNotesTool } from "./notes";
import { searchFilesTool, searchContentTool } from "./filesystem/search";
import { ToolRegistry } from "./core/registry";
import { listFileTool } from "./filesystem/list_file";
import { readfileTool } from "./filesystem/read_file";
import { webTools, type WebOptions } from "./web_search/web";

export function createRegistry({
  web = true,
  memory = false,
  local = true,
  search = true,
  options = {} as WebOptions,
} = {}) {
  const registry = new ToolRegistry();
  if (local)
    for (const tool of [
      listFileTool,
      readfileTool,
      searchFilesTool,
      searchContentTool,
    ])
      registry.register(tool);
  if (web) {
    const tools = webTools(options);
    if (search) registry.register(tools.search);
    registry.register(tools.fetchTool);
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
