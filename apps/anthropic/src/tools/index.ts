import { searchFilesTool, searchContentTool } from "./filesystem/search";
import { ToolRegistry } from "./core/registry";
import { listFileTool } from "./filesystem/list_file";
import { readfileTool } from "./filesystem/read_file";
import { webSearchTool } from "./web_search/web";

export const registery = new ToolRegistry();

registery.register(listFileTool);
registery.register(readfileTool);
registery.register(webSearchTool);
registery.register(searchFilesTool);
registery.register(searchContentTool);

export const tool = registery.getDefinitions();
