from collect import *
from xml.etree import ElementTree
from collections import Counter
from statistics import mean,median
import csv
assert __debug__
assert digest(bench/'BASELINE.md')==manifest['rubric']
assert digest(batch/'entry.ts')==manifest['adapter']
assert cfg==load(batch/'configuration.json')
assert digest(bench.parents[2]/'bun.lock')==manifest['lock']
assert len(set(manifest['order']))==48
assert {f"{m}-{t['id']}-{i}" for m in 'BC' for t in tasks for i in (1,2,3)}==set(manifest['order'])
for t in tasks:
    assert not any(t['task'] in p.read_text(errors='ignore') for p in target.rglob('*') if p.is_file())
assert not any(p.name.startswith('.env') or p.name in ['bench','.git','logs'] for p in target.rglob('*'))
metrics=load(out/'metrics.json')['overall']
rows=load(batch/'observations.json')
assert len(rows)==72
assert len(list((out/'trajectories').glob('*/*.json')))==72
cache=Counter()
spent=0; sessions=set(); response_ids=set(); ledger=[]
for k in manifest['order']:
    folder=batch/'live'/k
    run=load(folder/'run.json')
    sess=load(folder/'logs/session.json')
    state=sess['state']
    assert not run['exit'] and state['sessionId'] not in sessions
    sessions.add(state['sessionId'])
    assert state['messages'][0]==dict(role='user',content=rows[k]['prompt'])
    events=[json.loads(x) for x in (folder/'events.jsonl').read_text().splitlines()]
    assert events[-1]['finished']==sess['reason']
    assert all(p in events[0]['indexed'] for p in sources[run['task']])
    assert state['stops']==[r['stop'] for r in rows[k]['turns']]
    assert len(state['budgets'])==(len(state['stops']) if k[0]=='C' else 0)
    assert all(b['availableInput']==26880 for b in state['budgets'])
    assert all(not b['pruned'] and not b['compacted'] for b in state['budgets']), 'Review evidence retention before publishing'
    if k[0]=='B':assert not state['memory']['observations'] and not state['memory']['notes']
    for i,z in enumerate(rows[k]['turns'],1):
        req=load(folder/f'logs/turn-{i}.json')
        res=load(folder/f'logs/turn-{i}-response.json')['response']
        assert res['id'] not in response_ids
        response_ids.add(res['id'])
        u=res['usage']
        assert math.isclose(u['cost'],u['cost_details']['prompt_cost_inr']+u['cost_details']['completion_cost_inr'])
        assert z['input']==u['input_tokens']+u['cache_creation_input_tokens']+u['cache_read_input_tokens']
        assert req['messages'][-1]['content'][-1]['text'].startswith('Repository navigation hints')
        assert all(b.get('thinking','')=='' for b in res['content'])
        a=events[2*i-1];b=events[2*i]
        assert a['turn']==b['response']==i and b['cost']==u['cost']<=a['reserve']<=30-spent
        ledger.append(dict(trial=k,turn=i,prior=spent,reserved=a['reserve'],upper=a['upper'],actual=b['cost'],inputINR=u['cost_details']['prompt_cost_inr'],outputINR=u['cost_details']['completion_cost_inr']))
        spent+=b['cost']
    assert math.isclose(rows[k]['inr'],run['charged_or_reserved'])
    assert rows[k]['tokens']==state['tokens']['totalInput']+state['tokens']['output']
    assert state['tokens']['peakInput']==rows[k]['peak']
for mode in 'ABC':
    r=[v for v in rows.values() if v['mode']==mode]
    assert len(r)==24
    for field in ['input','output','tokens','calls','requests','seconds','inr']:
        assert math.isclose(sum(v[field] for v in r),metrics[mode][field])
for p in (out/'charts').glob('*.svg'): ElementTree.parse(p)
assert len(list((out/'charts').glob('*.svg')))==10
assert math.isclose(spent,load(out/'cost-analysis.json')['live'])
save(out/'ledger.json',ledger)
print(len(sessions),'distinct sessions',len(response_ids),'distinct responses',spent,'INR')
for p in out.rglob('*'):
    if p.suffix=='.json':load(p)
    if p.is_file():
        assert not re.search(r'/home/|sk-(?:ant-|or-|proj-)|Bearer [a-zA-Z0-9_-]{15,}|"(?:signature|thinking)"\s*:',p.read_text()),p
# Validate the specific rates reported in METHODS and check matched first sends.
for k,v in rows.items():
    rates=(10.7206288,53.603144) if k[0]=='A' else (10.7358765,53.6793827)
    for z in v['turns']:
        assert abs(z['inr']-(z['input']*rates[0]+z['output']*rates[1])/1e6)<1e-7
    if k[0]=='B':
        other=rows['C'+k[1:]]
        assert other['turns'][0]['input']-v['turns'][0]['input']==315
        def first(name):return load(batch/'live'/name/'logs/turn-1.json')
        b,c=first(k),first('C'+k[1:])
        assert c.pop('tools')[:4]==b.pop('tools') and c==b
    if k[0]!='A':
        assert not v['retrieval']['missing'], k
        for z in v['turns']:
            if z['stop']=='max_tokens':
                assert z['output']==4096
print('Matched first requests, evidence markers and rates verified')
