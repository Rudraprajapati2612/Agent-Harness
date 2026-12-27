"""Static, self-contained SVGs using only completed measurements."""
from pathlib import Path
from statistics import mean
from xml.sax.saxutils import escape
from collections import Counter
import sys,json
out=Path(sys.argv[1])
chart=out/'charts'
chart.mkdir(exist_ok=True)
def load(p):return json.loads((out/p).read_text())
m=load('metrics.json')
s=m['overall']
colors=['#566687','#007b74','#af501e']
names=['V1','Retrieval','Full']
def label(x,y,text,sz=14,color='#213346',bold=400,anchor='start'):
    return f'<text x="{x}" y="{y}" fill="{color}" font-size="{sz}" font-weight="{bold}" text-anchor="{anchor}">{escape(str(text))}</text>'
def box(x,y,w,h,c):return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{c}" rx="2"/>'
def base(name,title,caption,height,body):
    svg=f'<svg xmlns="http://www.w3.org/2000/svg" width="840" height="{height}" viewBox="0 0 840 {height}" font-family="DejaVu Sans,sans-serif"><title>{escape(title)}</title>'
    svg+=box(0,0,840,height,'#f7f9fb')+label(24,36,title,22,bold=700)+label(24,63,caption,14)
    for i,n in enumerate(names):svg+=box(25+i*145,83,12,12,colors[i])+label(45+i*145,95,n)
    (chart/(name+'.svg')).write_text(svg+body+'</svg>\n')
def bars(name,title,cap,rows,fmt=',.0f',maximum=None):
    peak=maximum or max(1,max(value for v in rows.values() for value in v if value is not None))
    body=''
    for j,(group,vals) in enumerate(rows.items()):
        y=120+j*86
        body+=label(24,y+36,group,14,bold=600)
        for i,v in enumerate(vals):
            if v is None:continue
            w=v/peak*492
            body+=box(222,y+i*22,w,16,colors[i])+label(231+w,y+i*22+13,format(v,fmt),13)
    base(name,title,cap,130+86*len(rows),body)
def fields(**kw):return {k:[s[g][v] for g in 'ABC'] for k,v in kw.items()}
bars('accuracy','Strict accuracy','Correct answers as a percentage of valid trials',fields(Percent='accuracy'),'.2f',100)
bars('tokens','Provider token usage','Cumulative usage across all attempts',fields(Input='input',Output='output'))
bars('cost','Cost per correct answer','Gateway charges in INR including unsuccessful attempts',fields(INR='inrPerCorrect'),'.4f')
bars('latency','Task latency','Process wall time in seconds, nearest-rank tail percentiles',fields(Mean='meanSeconds',Median='medianSeconds',P95='p95'),'.2f')
bars('grades','Answer quality','Counts out of 24 attempts per configuration',fields(Correct='correct',Partial='partial',Wrong='wrong'),maximum=24)
bars('tasks','Strict successes by question','Three attempts per question and configuration',{t:[v[g]['correct'] for g in 'ABC'] for t,v in m['byTask'].items()},maximum=3)
bars('tools','Tool executions','Includes unsuccessful calls. Setup is excluded.',{n:[s[g]['toolCounts'].get(n,0) for g in 'ABC'] for n in ['list_files','read_file','search_files','search_content','update_notes','read_notes']})
failure=load('failures.json')
bars('failures','Primary failure categories','Partial and wrong answers only',{c:[sum(k[0]==g and r['cause']==c for k,r in failure.items()) for g in 'ABC'] for c in sorted({r['cause'] for r in failure.values()})})
context=load('context-analysis.json')
seq={g:[v['turns'] for k,v in context.items() if k[0]==g] for g in 'ABC'}
turns=max(len(v) for vs in seq.values() for v in vs)
bars('growth','Mean input tokens by request number','Only sessions reaching each request contribute. Counts shown in V1 / Retrieval / Full order.',
 {str(i+1)+'   ·   n = '+' / '.join(str(sum(len(v)>i for v in seq[g])) for g in 'ABC'):[mean(values) if (values:=[v[i]['providerInput'] for v in seq[g] if len(v)>i]) else None for g in 'ABC'] for i in range(turns)})
body=''
for i in range(6):
    y=370-i*48
    body+=box(80,y,710,1,'#dce4eb')+label(69,y+5,str(i*20)+'%',13,anchor='end')
mx=max(v['inr'] for v in s.values())*1.15
for i in range(6):
    body+=label(80+i*142,397,f'{i*mx/5:.1f}',13,anchor='middle')
body+=label(435,429,'Total gateway charge (INR)',14,anchor='middle')
for i,g in enumerate('ABC'):
    x=80+s[g]['inr']/mx*710;y=370-2.4*s[g]['accuracy']
    body+=f'<circle cx="{x}" cy="{y}" r="6" fill="{colors[i]}"/>'+label(x,y+[-13,26,-14][i],f"{names[i]}   {s[g]['accuracy']:.1f}%",13,colors[i],600,'middle')
base('tradeoff','Strict accuracy versus total spend','Each point represents the same eight questions repeated three times.',450,body)
