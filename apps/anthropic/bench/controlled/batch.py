import sys,os,json,random,fcntl,time,subprocess,hashlib,shutil
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from run import bench,root,app,prepare,git,save,tasks
from v2 import verify,digest,original
from analyze import measure,load
assert __debug__
os.umask(0o077)
def sha(s):return hashlib.sha256(s.encode()).hexdigest()
def run(d,mode,t,limit=None):
    d.mkdir()
    start=time.monotonic()
    env={k:os.environ[k] for k in ('PATH','HOME','XDG_CONFIG_HOME','ORBIT_CONFIG_DIR','AICREDITS_API_KEY') if k in os.environ}
    p=subprocess.run(['bun','--no-env-file','--no-install',str(batch/'entry.ts'),mode,str(target),t['task']]+([] if limit is None else [str(limit)]),env=env,cwd=d,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    return dict(seconds=time.monotonic()-start,exit=p.returncode)
def check():
    verify(target)
    assert all(digest(batch/p)==h for p,h in m['runner'].items())
    assert digest(batch/'entry.ts')==m['adapter'] and digest(bench/'tasks.json')==m['tasks_sha256']
if sys.argv[1]=='freeze':
    verify(original/'context-engineering')
    batch=prepare()
    target=batch/'context-engineering'
    out=bench/'results'/('v2-'+batch.name)
    out.mkdir(parents=True)
    shutil.copyfile(Path(__file__).with_name('entry.ts'),batch/'entry.ts')
    m=load(batch/'manifest.json')
    r=load(bench/'metrics.json')['runs']
    for k,v in r.items():assert measure(original/k)|load(bench/'grades.json')[k]==v
    seed=20261227
    rng=random.Random(seed)
    order=[]
    for rep in range(1,4):
        for t in rng.sample(tasks,8):
            for mode in rng.sample('BC',2):order.append(f"{mode}-{t['id']}-{rep}")
    m.update(mode='BC',branch=git('branch','--show-current'),status=git('status','--short'),seed=seed,order=order,
      source_sha256=sha(json.dumps(m['runner'],sort_keys=True)),adapter=digest(batch/'entry.ts'),lock=digest(root/'bun.lock'),
      node=subprocess.check_output(['node','-v'],text=True).strip(),dependencies={k:load(app/'node_modules'/k/'package.json')['version'] for section in ['dependencies','devDependencies'] for k in load(app/'package.json')[section]},
      historical={p.name:digest(p) for p in bench.glob('*.json')},rubric=digest(bench/'BASELINE.md'))
    save(out/'manifest.json',m)
    check()
    cfg=dict(model='anthropic/claude-haiku-5-5',provider='https://api.aicredits.in',max_tokens=4096,turns=20,cache=False,web=False,retries=0,cap_INR=30,estimate_INR=14.45)
    for mode in 'BC':
        d=batch/('mock-'+mode)
        assert run(d,mode,tasks[0])['exit']==0
        req=load(d/'logs/turn-1.json')
        cfg['system_sha256']=sha(req['system'])
        assert req['system']==load(original/'lookup-web-1/logs/turn-1.json')['system']
        cfg[mode]=dict(tools=req['tools'],memory=mode=='C',budget=32000 if mode=='C' else False)
    save(batch/'configuration.json',cfg)
    save(out/'configuration.json',cfg)
    print(out.name)
else:
    out=bench/'results'/sys.argv[1]
    batch=bench/'logs'/out.name[3:]
    target=batch/'context-engineering'
    m=load(out/'manifest.json')
    lock=open(batch/'lock','a')
    fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
    assert digest(batch/'configuration.json')==digest(out/'configuration.json')
    spent=0
    for k in m['order']:
        d=batch/'live'/k
        if d.exists():
            row=load(d/'run.json')
            spent+=row['charged_or_reserved']
            continue
        check()
        mode,task,rep=k[0],k[2:-2],int(k[-1])
        row=run(d,mode,next(t for t in tasks if t['id']==task),30-spent)
        ev=[json.loads(x) for x in (d/'events.jsonl').read_text().splitlines()]
        charges={x['turn']:x['reserve'] for x in ev if 'reserve' in x}
        charges.update({x['response']:x['cost'] for x in ev if 'response' in x})
        row.update(task=task,rep=rep,mode=mode,charged_or_reserved=sum(charges.values()))
        save(d/'run.json',row)
        spent+=row['charged_or_reserved']
        print(k,round(spent,5),ev[-1],flush=True)
        check()
        if row['exit']:sys.exit(1)
