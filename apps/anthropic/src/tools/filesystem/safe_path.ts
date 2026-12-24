import Anthropic from "@anthropic-ai/sdk";
import { realpath,readFile,readdir } from "node:fs/promises";
import path from "node:path"


export async function safePath(root:string, p:string):Promise<string>{
    // it's a root folder of project i gave permission to an agent
    //  like user/rudra/projects/Engram
    const base = await realpath(root);
    // currently where agent is searching in which directory
    const full = await realpath(path.resolve(base,p));
    // this means currently which file currenlty agent is reading or searching
    const rel =  path.relative(base,full);

    if(rel === ".." || rel.startsWith(".." +path.sep) || path.isAbsolute(rel)){
        throw new Error("Invalid Path or Outside a Project");
    }

     if (path.basename(full).startsWith(".env")){
      throw new Error("Secret files are blocked");
     }


     return full

}