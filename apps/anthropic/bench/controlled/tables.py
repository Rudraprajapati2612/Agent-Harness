"""Render the numeric appendix from measurements."""
from pathlib import Path
import sys,json,csv,statistics
from collections import Counter
out=Path(sys.argv[1])
def load(n):return json.loads((out/(n+'.json')).read_text())
m=load('metrics')
s=m['overall'];t=m['byTask']
runs=load('task-results')
ret=load('retrieval-analysis')
ctx=load('context-analysis')
def fmt(n,places=2):
    if n==None or n=='':return '—'
    n=float(n)
    if n.is_integer():return f'{n:,.0f}'
    return f'{n:,.{places}f}'
def table(header,rows):
    def line(values):return '| '+' | '.join(map(str,values))+' |\n'
    return line(header)+line(['---']+['---:']*(len(header)-1))+''.join(line(row) for row in rows)+'\n'
def diff(v,p):
    if not v:return '—'
    return f'{float(v):+.2f}'+(' pp' if p in ['accuracy','weighted','partialPct','wrongPct','endToEnd'] else '%')
def comp(selected=None):
    rows=[]
    for scope,p,a,b,c,x,y,z in list(csv.reader((out/'comparison.csv').open()))[1:]:
        if scope!='overall' or selected and p not in selected:continue
        rows.append([p,*[fmt(v,4 if 'inr' in p.lower() else 2) for v in (a,b,c)],*[diff(v,p) for v in [x,y,z]]])
    return table(['Metric','V1','Retrieval','Full','B vs A','C vs A','C vs B'],rows)
def bytask():
    rows=[]
    for task,d in t.items():
        grade=lambda g:' '.join(x[0].upper() for x in d[g]['grades'])
        def delta(p):return ' / '.join(f"{100*(d[x][p]/d[y][p]-1):+.1f}" for x,y in ['BA','CA','CB'])
        rows.append([task,*map(grade,'ABC'),*[delta(p) for p in ['tokens','inr','seconds']]])
    return table(['Task','A','B','C','Tokens Δ%','INR Δ%','Time Δ%'],rows)
def ci():
    rows=[]
    for p in m['bootstrap']['AB']:
        def interval(v):return f"{v['low']:+.1f} to {v['high']:+.1f}"
        rows.append([p,*[interval(b[p]) for b in m['bootstrap'].values()]])
    return table(['Paired metric','B vs A','C vs A','C vs B'],rows)
def groups(g,task=None):return [k for k,r in runs.items() if k[0]==g and (not task or task==r['task'])]
def retrieval():
    rows=[]
    for task,d in t.items():
        ks=groups('B',task)
        assert len({tuple(ret[k]['candidates'][0]) for k in ks+groups('C',task)})==1
        def triple(p):return ' / '.join(fmt(d[g][p]) for g in 'ABC')
        rows.append([task,fmt(d['B']['candidateRecall6']),triple('precision'),triple('recall'),triple('allMarkers'),triple('calls')])
    return table(['Question','Top 6','Precision','Recall','All passages (of 3)','Calls'],rows)
def details():
    rows=[]
    for task,d in t.items():
        for g,x in d.items():
            ks=groups(g,task)
            rng=lambda p:' – '.join(fmt(z,4) for z in [min(runs[k][p] for k in ks),max(runs[k][p] for k in ks)])
            rows.append([task,g,x['consistency'],rng('tokens'),rng('inr'),rng('seconds'),x['calls'],x['truncations']])
    return table(['Task','Arm','Consistency','Tokens','INR','Seconds','Calls','Caps'],rows)
def failed():
    return table(['Trial','Grade','Cause','Observation'],[[k,x['grade'],x['cause'],x['review']] for k,x in load('failures').items()])
def chartlinks():
    return '\n'.join(f'![{p.stem}](charts/{p.name})\n' for p in sorted((out/'charts').glob('*.svg')))
if __name__=='__main__':
    (out/'DATA.md').write_text(f"""# Measured results

A is archived V1, B is retrieval and C is full. The denominator is 24 per arm. Blank or dashed comparisons have missing values or zero reference denominators. Times are seconds unless labelled Ms. INR is gateway spend. Rate changes are percentage points. Other changes are relative percentages. Ratios for retrieval are fractions and their changes are relative.

{comp()}
## Repetitions

C, P and W denote correct, partial and wrong. Each delta cell lists B vs A, C vs A and C vs B in order. Time, tokens and charges are summed over repetitions.

{bytask()}
Ranges below show observed minima and maxima within a question. Calls and output caps are totals.

{details()}
## File retrieval

Values in a triplet follow A / B / C. Top 6 is initial canonical file recall for both live arms.

{retrieval()}
## Paired bootstrap

{ci()}
## Misses

{failed()}
## Figures

{chartlinks()}""")
