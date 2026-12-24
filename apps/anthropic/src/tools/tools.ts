import Anthropic from "@anthropic-ai/sdk";
import { realpath,readFile,readdir } from "node:fs/promises";
import path from "node:path"
import { searchWeb,scrapeWeb } from "./web_search/firecrawl";
// import { safePath } from "./filesystem/safe_path";
export const tools : Anthropic.Tool[] = [
  {
    name: "list_files",
    description: "List the files and folders inside a project directory.",
    input_schema: {
      type: "object",
      properties: {
        path: {
          type: "string",
          description: "Relative path, '.' for the root."
        }
      },
      required: ["path"]
    }
  },
  {
    name: "read_file",
    description: "Read a file from the project.",
    input_schema: {
      type: "object",
      properties: {
        path: {
          type: "string",
          description: "Relative file path."
        }
      },
      required: ["path"]
    }
  },
  {
    name : "web_search",
    description : `
    Search the internet for technical documentation,
      libraries, APIs, GitHub issues and recent information.

      Prefer official documentation for technical questions.
      Use the site: operator when the official domain is known.

      Returns URLs, titles and descriptions, not full
      webpage content. Use web_scrape to read a webpage.
    `,
    input_schema :{
      type : "object",
      properties : {
        query : {
          type : "string",
          description : "A precise web search query"
        },
        limit : {
          type : "integer",
          description : "Number of search result default to 5",
          minimum : 1,
          maximum : 10
        },        
      },
      required : ["query"]
    }
  },

  {
    name : "web_scrape",
    description : `
     Retrieve the actual content of a public webpage
      as Markdown.

      Use this tool to read relevant documentation
      discovered through web_search.
    `,
    input_schema : {
      type : "object",
      properties : {
        url : {
          type : "string",
          description : "The public HTTP or HTTPS urls to read. "
        }
      },
      required : ["url"]
    },
  }
];



// export async function runTool(root:string, name: string, input: unknown):Promise<string>{
//     const p = (input as {path ?: unknown}).path; 

//     if (typeof p != "string"){
//         throw new Error("Path must be string")
//     }

//     const sp = await safePath(root,p);
//     if (name === "list_files"){
//         const entries = await readdir(sp.toString(), { withFileTypes: true });
   
//         return entries
//       .filter((e) => !["node_modules", "target", ".git"].includes(e.name))
//       .map((e) => (e.isDirectory() ? e.name + "/" : e.name))
//       .join("\n") || "(empty)";
//     }

//      if (name === "read_file") return readFile(sp.toString(), "utf8");
  
//      throw new Error(`Unknown tool: ${name}`);
// }