import sys,json,re,hashlib
from pathlib import Path
from evidence import sources
def blind(k):return hashlib.sha256(('orbit2026'+k).encode()).hexdigest()[:8]
def answer(res):
    return '\n'.join(x['text'] for x in res['content'] if x['type']=='text')
def check(task,text):
    # Diagnostic flags only. Read all exceptions and subjective responses.
    checks={
      'lookup-web':['next dev --port 3000','next typegen && tsc --noemit'],
      'lookup-tools':['node_modules','target','.git','(empty)'],
      'cut-lock':['0.1.0',sources['cut-lock']['bun.lock'][1]],
      'trace-read':['assistant','tool_use','realpath','.env','utf','string','12,?000','is_error','tool_use_id','user','clip','error'],
      'trace-button':['@repo/ui/button','appname','web','./src/*.tsx','onclick','alert','hello from your web app!'],
      'absent-redis':['redis','messages','logs','memory','ttl'],
      'architecture-agents':['agent.ts','index.ts','weather','join','aicredits','haiku-5-5','gemini-3.8-flash','agents.md','none','list_files','read_file','assistant','tool_result','function_result','store','20','4,?096'],
      'architecture-workspaces':['apps/*','packages/*','bun','loop','anthropic','turbo','^build','.next/cache','.next/dev','persistent','@repo/ui','page.tsx','nextjs.json','next-js','react-library.json','react-internal']}
    return [s for s in checks[task] if (s if task=='cut-lock' else s.lower().replace(',?','')) not in (text if task=='cut-lock' else text.lower().replace(',',''))]
if __name__=='__main__':
    root=Path(sys.argv[1])
    for k,p in sorted((blind(p.name),p) for p in (root/'live').iterdir() if (p/'run.json').exists()):
        task=p.name[2:-2]
        files=sorted((p/'logs').glob('*-response.json'),key=lambda a:int(a.name.split('-')[1]))
        if not files:continue
        res=json.loads(files[-1].read_text())['response']
        text=answer(res)
        if k in sys.argv[2:]:print(k,text)
        elif len(sys.argv)==2:print(k,task,len(text),res['stop_reason'],check(task,text))
