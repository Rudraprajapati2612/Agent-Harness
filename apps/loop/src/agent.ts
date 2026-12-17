
import { GoogleGenAI} from "@google/genai";
import type {Interactions} from "@google/genai"
import { buildSystemPrompt, clip } from "./contex";
import { mkdir } from "node:fs/promises";
import { runTool, tools } from "./tools";
const [root,task] = process.argv.slice(2);

if (!root||!task){
    console.error("Give proper Folder structure")
    process.exit(1)
}

const client = new GoogleGenAI({});
const model = "gemini-3.8-flash";
const system_instruction =  await buildSystemPrompt(root);

const history : Interactions.Step[] = [
    {type:"user_input",content:[{type:"text", text: task}]}
]  

await mkdir("logs", {recursive : true});

let finished = false ;

for (let turn = 1; turn <=20 && !finished ; turn++){
    const req = {model,system_instruction,tools,input : history,store : false}

    await Bun.write(`logs/turn-${turn}.json`,JSON.stringify(req,null,2));

//     for (const [key, value] of Object.entries(req)) {
//     try {
//         JSON.stringify(value);
//         console.log(`${key}: OK`);
//     } catch (error) {
//         console.log(`${key}: FAILED`, error);
//     }
// }

    const res = await client.interactions.create(req);

    const steps = res.steps ?? [];

    history.push(...steps);


    const calls = steps.filter((s)=> s.type === "function_call");

    if(calls.length ===0 ){
        console.log(res.output_text ?? `No Text: ${res.status}`);
        finished = true;
        continue
    }

    for(const call of calls){
        console.log(`> ${call.name} ${JSON.stringify(call.arguments)}`);
        
        let text : string;

        let is_error = false;

        try{
            text = clip(await runTool(root,call.name, call.arguments))
        }catch(e){
            text = String(e)
            is_error = true
        }

        history.push({
            type: "function_result",
            name : call.name,
            call_id : call.id,
            is_error,
            result : [{type : "text", text}]
        });
    }
}

if(!finished){
    console.log("Stopped reached 20 turns");
}