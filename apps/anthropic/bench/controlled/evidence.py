"""Canonical sources. Additional evidence can support answers without entering the core recall denominator."""
A='apps/anthropic/src/'
W='apps/web/'
U='packages/ui/'
sources={
'lookup-web':{W+'package.json':['next dev --port 3000','next typegen && tsc --noEmit']},
'lookup-tools':{A+'tools.ts':['"node_modules", "target", ".git"','(empty)']},
'trace-button':{W+'app/page.tsx':['@repo/ui/button','appName="web"'],U+'package.json':['./src/*.tsx'],U+'src/button.tsx':['use client','Hello from your ${appName} app!','onClick']},
'trace-read':{A+'agent.ts':['res.content','tool_use_id: call.id','String(e)','is_error = true','content: results','clip('],A+'tools.ts':['typeof p','realpath(root)','realpath(path.resolve','startsWith(".env")','utf8','isAbsolute'],A+'contex.ts':['12000','input.slice','input.length - MAX_CHARS']},
'architecture-agents':{f'apps/{app}/'+file:markers for app in ['anthropic','loop'] for file,markers in {
 'package.json':['src/agent.ts'],'src/index.ts':['weather'],'src/contex.ts':['AGENTS.md','None','top_level_files'],'src/tools.ts':['list_files','read_file'],
 'src/agent.ts':['process.argv','20',*(['aicredits','claude-haiku-5-5','4096','content: results'] if app=='anthropic' else ['gemini-3.8-flash','store : false','function_result'])]}.items()},
'architecture-workspaces':{'package.json':['apps/*','packages/*','turbo run build','turbo run dev','bun'],'turbo.json':['^build','!.next/cache','!.next/dev','"cache": false','"persistent": true'],W+'package.json':['@repo/ui','next'],W+'app/page.tsx':['@repo/ui/button'],W+'tsconfig.json':['nextjs.json'],W+'eslint.config.js':['next-js'],U+'tsconfig.json':['react-library.json'],U+'eslint.config.mjs':['react-internal'],'apps/anthropic/package.json':['@anthropic-ai/sdk'],'apps/loop/package.json':['@google/genai']},
'absent-redis':{A+'agent.ts':['messages.push','logs/turn-','JSON.stringify(req']},
'cut-lock':{'bun.lock':['"yocto-queue": ["yocto-queue@0.1.0"','sha512-rVksvsnNCdJ/ohGc6xgPwyN8eheCxsiLM8mxuE/t/mOVqJewPuO1miLpTHQiRgTKCLexL4MeAFVagts7HmNZ2Q==']}}
def supporting(task,path):
    if path in sources[task]:return True
    if task=='architecture-workspaces':return path.startswith(('packages/eslint-config/','packages/typescript-config/')) or path in [U+'package.json',U+'src/button.tsx','apps/loop/src/agent.ts',A+'agent.ts']
    if task=='architecture-agents':return path in ['package.json','apps/anthropic/AGENTS.md','apps/loop/AGENTS.md','AGENTS.md']
    if task=='absent-redis':return path.startswith('apps/anthropic/') or path in ['package.json','bun.lock']
    if task=='trace-button':return path in ['package.json',W+'package.json',W+'tsconfig.json','bun.lock']
    return task=='trace-read' and path in ['apps/anthropic/package.json',A+'index.ts']
