
import { z } from "zod";
import { readFile } from "node:fs/promises";
import { defineTool } from "../core/define-tool";

// import { safepah } from "../tools";
import { safePath } from "./safe_path";
export const readfileTool = defineTool({
    name : "read_file",
    description : "Read a file from the project",

    schema : z.object({
        path : z.string().min(1)
    }),

    async execute({path}, contex) {
        const sp = await safePath(contex.root,path)
        return readFile(sp,"utf-8")
    },
})