import {runAgent} from "./src/agent/agent"
import {ContextManager} from "./src/ContextManager/manager"
import {RepositoryIndex} from "./src/retrieval/repository"
import {credentials} from "./src/orbit/credentials"
import Anthropic from "@anthropic-ai/sdk"
import {appendFileSync,writeFileSync} from "node:fs"
import assert from "node:assert/strict"
const [mode,root,task,limit]=process.argv.slice(2)
const live=limit!==undefined, memory=mode==="C", now=()=>performance.now(), start=now()
const save=(data:any)=>appendFileSync("events.jsonl",JSON.stringify(data)+"\n")
let indexMs,prepared=[],manager,spent=0,turn=0
const create=RepositoryIndex.create
RepositoryIndex.create=async(...args)=>{
 const t=now(), repo=await create(...args)
 indexMs=now()-t
 save({indexMs,indexed:repo.documents.map(d=>d.path)})
 return repo
}
const build=ContextManager.prototype.build
ContextManager.prototype.build=function(...args){
 manager=this
 const t=now()
 try{return build.apply(this,args)}
 finally{prepared.push(now()-t)}
}
const key=live ? (await credentials(),process.env.AICREDITS_API_KEY) : "mock"
assert(key && ["B","C"].includes(mode))
const client=new Anthropic({baseURL:"https://api.aicredits.in",authToken:key,maxRetries:0})
const model="anthropic/claude-haiku-5-5"
let stage="configuration"
try{
 const result=await runAgent({root,task,web:false,cache:false,memory,budget:memory?32000:false,logDir:"logs",
 send:async req=>{
  turn++
  stage="configuration"
  const names=["list_files","read_file","search_files","search_content",...(memory?["update_notes","read_notes"]:[])]
  assert.deepEqual(req.tools.map(x=>x.name),names)
  const hint=req.messages.at(-1).content.at(-1).text
  assert(hint.startsWith("Repository navigation hints") && JSON.parse(hint.split("\n")[1]).candidates.length<=6)
  assert(req.model===model && req.max_tokens===4096 && !JSON.stringify(req).includes('"cache_control":'))
  assert(manager.state.memoryEnabled===memory && manager.state.task===task)
  assert(memory?manager.state.budgets.at(-1).availableInput===26880:!manager.state.budgets.length&&!JSON.parse(hint.split("\n")[1]).session)
  if(!live) return {content:[{type:"text",text:"mock"}],stop_reason:"end_turn"}
  const frozen=await Bun.file("../../configuration.json").json()
  assert.deepEqual(req.tools,frozen[mode].tools)
  assert(new Bun.CryptoHasher("sha256").update(req.system).digest("hex")===frozen.system_sha256)
  // Reserve one token per UTF-8 byte plus protocol allowance, worst cache write and full completion.
  const upper=Buffer.byteLength(JSON.stringify(req))+4096
  const reserve=(upper*30+4096*75)*(upper>=100000?5:1)/1e6+.001
  if(spent+reserve>Number(limit)){stage="budget";throw Error()}
  save({turn,reserve,upper,prepMs:prepared.at(-1),elapsedMs:now()-start})
  stage="provider"
  const t=now()
  const res=await client.messages.create(req)
  const u=res.usage, cost=u.cost
  stage="accounting"
  assert(Number.isFinite(cost)&&cost>0 && Math.abs(cost-u.cost_details.prompt_cost_inr-u.cost_details.completion_cost_inr)<1e-6)
  spent+=cost
  save({response:turn,cost,ms:now()-t,elapsedMs:now()-start,model:res.model})
  assert(cost<=reserve && res.model==="claude-haiku-5-5" && u.input_tokens+(u.cache_creation_input_tokens||0)+(u.cache_read_input_tokens||0)<=upper)
  stage="harness"
  return res
 }})
 save({finished:result.reason,prepared,spent})
}catch{save({failed:stage,prepared,spent});process.exitCode=1}
