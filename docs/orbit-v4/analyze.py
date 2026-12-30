"""Recompute historical and V4 aggregates using the archived INR rates."""
import csv
import json
from pathlib import Path
from statistics import mean, median

here = Path(__file__).parent
def read(name):
    with (here / name).open() as file:
        return list(csv.DictReader(file))

def charge(t):
    return (t['input']*9.82016 + t['cacheRead']*.98202 +
            t['cacheWrite']*12.27520 + t['output']*49.10081)/1e6

def summarize(name, rows, errors):
    for row in rows:
        row['ordinary'] = row['input'] - row['read'] - row['write']
        print(name, *(round(row[k], 4) for k in row))
    averages = {k: mean(row[k] for row in rows) for k in rows[0]}
    times = [row['seconds'] for row in rows]
    averages.update(median=median(times), hit=averages['read']/averages['input'],
                    share=averages['thinking']/averages['output'], mape=mean(errors))
    print(name, {k: round(v, 5) for k,v in averages.items()})
    return averages

keys = 'seconds requests tools input read write output thinking charge cutoffs resets duplicateReads'.split()
print('arm', *keys, 'ordinary')
for arm in ['old','new']:
    rows = [{k:float(r[k]) for k in keys} for r in read('runs.csv') if r['run'].startswith(arm)]
    errors = [abs(int(r['size'])/int(r['input'])-1) for r in read('requests.csv') if r['name'].startswith(arm)]
    baseline = summarize(arm, rows, errors)
for arm in ['early','strict']:
    rows,errors = [],[]
    for path in sorted(here.glob(arm+'*.json')):
        data = json.loads(path.read_text())
        req = data['requests']
        t = data['totals']
        errors.extend(abs(r['selected']/r['actualInput']-1) for r in req)
        rows.append(dict(zip(keys,[data['ms']/1000,len(req),data['tools'],t['totalInput'],t['cacheRead'],
              t['cacheWrite'],t['output'],sum(r['thinkingTokens'] for r in req),charge(t),
              sum(r['stop']=='max_tokens' for r in req),data['resets'],data['stats']['duplicateReads']])))
    if rows:
        avg = summarize(arm, rows, errors)
        print('Delta vs new', {k:(round(v-baseline[k],4), round(100*(v/baseline[k]-1),2) if baseline[k] else None) for k,v in avg.items()})
