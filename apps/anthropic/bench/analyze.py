"""Summarize a batch. Pass its directory and optionally a manual grades JSON."""
import json, re, sys
from pathlib import Path
from statistics import median

def load(path):
    return json.loads(path.read_text())

def measure(folder):
    row = load(folder/'run.json')
    logs = folder/'logs'
    assert not row['exit']
    files, stops, errors = [], [], []
    calls = cuts = raw = output = read = write = peak = 0
    usd = inr = 0.
    history = None
    for i in range(1,21):
        base = f'turn-{i}'
        req = load(logs/(base+'.json'))
        # Navigation hints are generated anew for each request, outside raw history.
        last = req['messages'][-1]
        if (isinstance(last['content'],list) and last['content'][-1].get('text','').startswith('Repository navigation hints (')):
            last['content'].pop()
            if len(req['messages']) == 1:
                last['content'] = last['content'][0]['text']
        if history is not None:
            assert history == req['messages']
        history = req['messages']
        res = load(logs/(base+'-response.json'))['response']
        stops.append(res['stop_reason'])
        u = res['usage']
        a,b = u['input_tokens'],u['output_tokens']
        c,d = u.get('cache_read_input_tokens') or 0,u.get('cache_creation_input_tokens') or 0
        h = (u.get('cache_creation') or {}).get('ephemeral_1h_input_tokens') or 0
        peak = max(peak,a+c+d)
        raw += a
        output += b
        read += c
        write += d
        usd += (.1*a+.5*b+.01*c+.125*(d-h)+.2*h)*(5 if a+c+d>100000 else 1)/1e6
        if inr is not None:
            inr = inr+u['cost'] if 'cost' in u else None
        blocks = [block for block in res['content'] if block['type']=='tool_use']
        if not blocks or res['stop_reason']!='tool_use':
            break
        results = load(logs/(base+'-results.json'))
        history.extend([dict(role='assistant',content=res['content']),dict(role='user',content=results)])
        for block,result in zip(blocks,results,strict=True):
            assert block['id']==result['tool_use_id']
            calls += 1
            if result['is_error']:
                errors.append(dict(turn=i,call=block['input'],error=result['content']))
                continue
            if block['name']=='read_file':
                files.append(str((folder.parent/'context-engineering'/block['input']['path']).resolve().relative_to((folder.parent/'context-engineering').resolve())))
            if (logs/'session.json').exists():
                cuts += bool(json.loads(result['content'])['metadata']['truncated'])
                continue
            cuts += bool(re.search(r'\n\[cut: \d+ more character \]$',result['content']))
    return dict(**row,turns=i,calls=calls,files=files,unique=len(set(files)),repeats=len(files)-len(set(files)),
        cuts=cuts,errors=errors,input_raw=raw,input_total=raw+read+write,output=output,cache_read=read,
        cache_write=write,peak=peak,usd=usd,inr=inr,stops=stops,max_tokens='max_tokens' in stops,
        turn_limit=bool(blocks and i==20),log=str(folder.name)+'/logs/'+base+'-response.json')

fields = 'turns calls unique repeats cuts input_raw cache_read cache_write input_total peak output seconds usd inr'.split()
if __name__=='__main__':
    batch = Path(sys.argv[1])
    grades = load(Path(sys.argv[2])) if len(sys.argv)>2 else {}
    rows = {}
    for path in sorted(batch.glob('*/run.json')):
        name = path.parent.name
        row = measure(path.parent)
        rows[name] = row | grades.get(name,{})
        print(name,*(round(row[k],5) if row[k]!=None else '-' for k in fields),len(row['errors']),row['stops'][-1])
    medians = {}
    for task in sorted(set(r['task'] for r in rows.values())):
        group = [r for r in rows.values() if r['task']==task]
        medians[task] = {k:median(r[k] for r in group) for k in fields if all(r[k]!=None for r in group)}
    (batch/'metrics.json').write_text(json.dumps(dict(runs=rows,medians=medians),indent=2)+'\n')
