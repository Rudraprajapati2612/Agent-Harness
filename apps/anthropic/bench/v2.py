"""Run --offline to exercise the four entry points. --paid requires explicit approval."""
import hashlib, json, os, shutil, statistics, subprocess, sys, time
from run import bench, prepare, save, tasks

original = bench / 'logs/20261223-130242-400h9waj'
held = bench / 'tasks-v2.json'
suite = tasks + json.loads(held.read_text())
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def verify(root):
    files = json.loads((bench/'manifest.json').read_text())['files']
    assert not any(p.is_symlink() for p in root.rglob('*'))
    assert {str(p.relative_to(root)):digest(p) for p in root.rglob('*') if p.is_file()} == files

def check(folder, mode):
    logs = folder/'logs'
    notes = mode in 'CD'
    tools = {'list_files','read_file'}
    if mode != 'A':
        tools.update(['search_files','search_content'])
    if notes:
        tools.update(['read_notes','update_notes'])
    responses = list(logs.glob('turn-*-response.json'))
    peaks = []
    for i in range(1,len(responses)+1):
        req = json.loads((logs/f'turn-{i}.json').read_text())
        assert req['model']=='anthropic/claude-haiku-5-5' and req['max_tokens']==4096
        assert {t['name'] for t in req['tools']} == tools
        assert '"cache_control":' not in json.dumps(req)
        if mode != 'A':
            assert req['messages'][-1]['content'][-1]['text'].startswith('Repository navigation hints')
        res = json.loads((logs/f'turn-{i}-response.json').read_text())['response']
        u = res['usage']
        assert not u.get('cache_read_input_tokens') and not u.get('cache_creation_input_tokens')
        peaks.append(u['input_tokens'])
    if mode != 'A':
        session = json.loads((logs/'session.json').read_text())
        state = session['state']
        assert state['memoryEnabled']==notes
        assert len(state['stops']) == len(responses)
        reports = state['budgets']
        assert len(reports)==(len(responses)+int(session['reason']=='context_budget') if notes else 0)
        assert all(b['availableInput']==(10880 if mode=='D' else 26880) for b in reports)
    return max(peaks,default=0)

def trial(batch, mode, task, rep, paid):
    root = batch/'context-engineering'
    verify(root)
    folder = batch / f"{mode}-{task['id']}-{rep}"
    folder.mkdir()
    args = ['bun','--no-env-file','--no-install']
    env = dict(PATH=os.environ['PATH'], HOME=os.environ['HOME'], AGENT_WEB='0', AGENT_CACHE='0')
    if paid:
        # Load only the gateway credential. Do not inherit arbitrary provider settings.
        if os.environ.get('AICREDITS_API_KEY'):
            env['AICREDITS_API_KEY'] = os.environ['AICREDITS_API_KEY']
        args += ['--preload',str(batch/'credential.ts')]
    else:
        args += ['--preload', str(batch/'mock.ts')]
        env['AICREDITS_API_KEY'] = 'offline-fixture'
    args += [str(batch/'v1/agent.ts')] if mode=='A' else [str(batch/'v2-entry.ts'),mode]
    start = time.monotonic()
    result = subprocess.run(args+[str(root),task['task']],cwd=folder,env=env,
                            stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    save(folder/'run.json',dict(task=task['id'],rep=rep,mode=mode,paid=paid,
                               seconds=time.monotonic()-start,exit=result.returncode))
    print(folder.name, result.returncode, flush=True)
    verify(root)
    if result.returncode:
        raise RuntimeError('Trial failed. Review logs before continuing.')
    return check(folder,mode)

def main(paid):
    os.umask(0o077)
    verify(original/'context-engineering')
    assert digest(held)=='1c1f7355e485bb40ed89409691f8456fa9b7955e15b3d9ff068c985b608d558b'
    assert len({t['id'] for t in suite})==len(suite)==14
    batch = prepare()
    print(batch,flush=True)
    shutil.copytree(original/'src', batch/'v1')
    assert digest(batch/'v1/agent.ts')=='bdba6cd07105258e062bbfbb3820f7dd61318c1b12b23e913da2783de2e9a3da'
    for name in ['contex.ts','tools.ts']:
        assert digest(batch/'v1'/name)==digest(batch/'context-engineering/apps/anthropic/src'/name)
    shutil.copyfile(bench/'v2-entry.ts',batch/'v2-entry.ts')
    manifest = json.loads((batch/'manifest.json').read_text())
    manifest.update(mode='ABCD',paid=paid,held_sha256=digest(held),v1=digest(batch/'v1/agent.ts'),
                    entry=digest(batch/'v2-entry.ts'),driver=digest(bench/'v2.py'))
    save(batch/'manifest.json',manifest)
    if paid:
        (batch/'credential.ts').write_text("""import {parse} from 'dotenv';
import {join} from 'node:path';
const key = process.env.AICREDITS_API_KEY || parse(await Bun.file(join(import.meta.dir,'../../../.env')).text()).AICREDITS_API_KEY;
if (!key?.trim()) throw Error('Missing credential');
process.env.AICREDITS_API_KEY = key.trim();
""")
    if not paid:
        (batch/'mock.ts').write_text("""import Anthropic from '@anthropic-ai/sdk';
let n=0;
globalThis.fetch=async()=>{throw Error('offline')};
Anthropic.Messages.prototype.create=async()=>({
  content:++n===1?[{type:'tool_use',name:'read_file',id:'m',input:{path:'README.md'}}]:[{type:'text',text:'mock'}],
  stop_reason:n===1?'tool_use':'end_turn',usage:{input_tokens:100,output_tokens:10}
});""")
        for mode in 'ABCD':
            trial(batch,mode,suite[0],0,False)
        return
    peaks = {t['id']:[] for t in suite}
    for rep, order in enumerate(['ABC','BCA','CAB'],1):
        for task in suite:
            for mode in order:
                peak = trial(batch,mode,task,rep,True)
                if mode=='C':
                    peaks[task['id']].append(peak)
    longest = sorted(suite,key=lambda t:(-statistics.median(peaks[t['id']]),t['id']))[:3]
    save(batch/'selection.json',dict(peaks=peaks,stress=[t['id'] for t in longest]))
    for rep in range(1,4):
        for task in longest:
            trial(batch,'D',task,rep,True)

if __name__=='__main__':
    if sys.argv[1:] not in (['--offline'],['--paid']) or not __debug__:
        sys.exit('Specify --offline or, after cost approval, --paid. Assertions required.')
    main(sys.argv[1]=='--paid')
