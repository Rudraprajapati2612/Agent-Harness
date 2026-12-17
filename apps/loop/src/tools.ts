import { realpath,readFile,readdir } from "node:fs/promises";
import type {Interactions} from "@google/genai";
import path from "node:path"
export const tools : Interactions.Tool[] = [
    {
        type : "function",
        name : "list_files",
        description : "List the files and folder inside a project diractory",
        // it is the input provided by the model 
        parameters : {
            type : "object",
            properties : {
                path :{
                    type : "string", 
                    description : "Relative Path, '.' for the root"
                }
            },
            required : ["path"]
        },
    },
    {
        type : "function",
        name : "read_file",
        description : "Read a file from the project",
        parameters : {
            type: "object",
            properties : {
                path : {
                    type : "string",
                    description : "Read file path"
                }
            },
            required : ["path"]
        }
    }
]

async function safePath(root:string, p:string):Promise<String>{
    // it's a root folder of project i gave permission to an agent
    //  like user/rudra/projects/Engram
    const base = await realpath(root);
    // currently where agent is searching in which directory
    const full = await realpath(path.resolve(base,p));
    // this means currently which file currenlty agent is reading or searching
    const rel = await path.relative(base,full);

    if(rel === ".." || rel.startsWith(".." +path.sep) || path.isAbsolute(rel)){
        throw new Error("Invalid Path or Outside a Project");
    }

     if (path.basename(full).startsWith(".env")){
      throw new Error("Secret files are blocked");
     }


     return full

}

export async function runTool(root:string, name: string, input: unknown):Promise<string>{
    const p = (input as {path ?: unknown}).path; 

    if (typeof p != "string"){
        throw new Error("Path must be string")
    }

    const sp = await safePath(root,p);
    if (name === "list_files"){
        const entries = await readdir(sp.toString(), { withFileTypes: true });
   
        return entries
      .filter((e) => !["node_modules", "target", ".git"].includes(e.name))
      .map((e) => (e.isDirectory() ? e.name + "/" : e.name))
      .join("\n") || "(empty)";
    }

     if (name === "read_file") return readFile(sp.toString(), "utf8");
  
     throw new Error(`Unknown tool: ${name}`);
}