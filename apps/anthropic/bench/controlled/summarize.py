from collect import *
from statistics import mean,median
import csv,random
from collections import Counter
groups='ABC'
labels=['V1','Retrieval','Full']
ids=[t['id'] for t in tasks]
rows=load(batch/'observations.json')
grades=load(out/'review.json')
reasons={'trace-read':'Retrieval failure','cut-lock':'Insufficient evidence retrieval','architecture-workspaces':'Output token exhaustion'}
failures={};ret={};ctx={};cost={};small={}
for k,r in rows.items():
    key=r['blind']
    if k[0]=='A':
        a=historical[k[2:]]
        r.update(grade=a['success'],claims=a['invented'],review='Historical grade')
        cause=reasons.get(r['task'])
    else:
        assert key in grades,(key,r['task'])
        g=grades[key]
        r.update(grade=g['grade'],claims=g.get('claims',[]),review=g.get('review','All required facts covered'))
        cause=g.get('cause')
    if r['grade']!='correct':
        assert cause
        failures[k]=dict(grade=r['grade'],cause=cause,stop=r['stop'],missing=r['retrieval']['missing'],review=r['review'],claims=r['claims'])
    dest=out/'trajectories'/dict(A='historical',B='retrieval',C='full')[k[0]]
    dest.mkdir(parents=True,exist_ok=True)
    save(dest/(k[2:]+'.json'),r)
    ret[k]=r['retrieval']
    ctx[k]=dict(turns=[z['context'] for z in r['turns']],memory=r['memory'])
    cost[k]=dict(inr=r['inr'],requests=[z['inr'] for z in r['turns']])
    small[k]={p:v for p,v in r.items() if p not in ['retrieval','memory','tools','answer','prompt','turns']}
save(out/'task-results.json',small)
save(out/'failures.json',failures)
save(out/'retrieval-analysis.json',ret)
save(out/'context-analysis.json',ctx)
save(out/'cost-analysis.json',dict(source='AICredits usage.cost INR',runs=cost,live=sum(r['inr'] for r in rows.values() if r['mode']!='A')))
def pct(x,q):return sorted(x)[math.ceil(len(x)*q)-1]
def subset(m,t=None):return sorted([r for r in rows.values() if r['mode']==m and (not t or r['task']==t)],key=lambda r:r['rep'])
def ratio(a,b):return a/b if b else None
def stats(rs):
    n=len(rs)
    live=rs[0]['mode']!='A'
    grades=Counter(r['grade'] for r in rs)
    c,p,w=map(grades.__getitem__,['correct','partial','wrong'])
    v=c+p+w
    turns=[z for r in rs for z in r['turns']]
    def total(k):return sum(r[k] for r in rs)
    def avg(k):return mean(r[k] for r in rs if r[k]!=None) if any(r[k]!=None for r in rs) else None
    def values(k):return [r[k] for r in rs]
    def stops(s):return values('stop').count(s)
    tools=Counter(z['name'] for r in rs for z in r['tools'])
    def retrieval(k):
        vals=[r['retrieval'][k] for r in rs if r['retrieval'][k]!=None]
        return mean(vals) if vals else None
    def sumCtx(k):return sum(z['context'][k] or 0 for z in turns)
    assert len(rs) in (3,24)
    return dict(accuracy=100*c/v,weighted=100*(c+.5*p)/v,correct=c,partial=p,wrong=w,partialPct=100*p/v,wrongPct=100*w/v,
      infrastructure=n-v,endToEnd=100*c/n,input=total('input'),output=total('output'),tokens=total('tokens'),tokensPerCorrect=ratio(total('tokens'),c),
      meanTokens=avg('tokens'),medianTokens=median(values('tokens')),maxTokens=max(values('tokens')),meanInput=total('input')/len(turns),
      uncached=total('uncached'),cacheRead=total('cacheRead'),cacheWrite=total('cacheWrite'),inr=total('inr'),inrPerCorrect=ratio(total('inr'),c),
      meanINR=avg('inr'),medianINR=median(values('inr')),maxINR=max(values('inr')),perAssistedINR=ratio(sum(r['inr'] for r in rs if r['calls']),sum(r['calls']>0 for r in rs)),
      seconds=total('seconds'),secondsPerCorrect=ratio(total('seconds'),c),meanSeconds=avg('seconds'),medianSeconds=median(values('seconds')),
      p90=pct(values('seconds'),.9),p95=pct(values('seconds'),.95),requests=len(turns),calls=total('calls'),meanCalls=avg('calls'),peak=max(values('peak')),
      endTurn=stops('end_turn'),truncations=stops('max_tokens'),turnLimits=stops('turn_limit'),budgetStops=stops('context_budget'),
      toolErrors=total('toolErrors'),invalid=total('invalid') if live else None,empty=total('empty'),providerErrors=stops('api_error'),timeouts=stops('timeout'),
      repeatedFailures=sum(r['retrieval']['repeatedFailures'] for r in rs),repeatedRanges=sum(r['retrieval']['repeatedRanges'] for r in rs),
      repeatedLists=sum(r['retrieval']['repeatedLists'] for r in rs),repeatedSearches=sum(r['retrieval']['repeatedSearches'] for r in rs),
      meanFirstToolMs=avg('firstToolMs'),meanModelMs=total('modelMs')/len(turns),meanIndexMs=avg('indexMs'),meanPrepMs=avg('prepMs'),
      meanToolTotalMs=avg('toolMs'),meanFinalMs=avg('finalMs'),modelSeconds=total('modelMs')/1000,finalSeconds=total('finalMs')/1000,
      precision=retrieval('precision'),recall=retrieval('recall'),candidateRecall6=retrieval('candidateRecall6'),
      meanCallsBeforeEvidence=retrieval('callsBeforeEvidence'),meanFirstEvidenceMs=retrieval('approxFirstEvidenceMs'),
      allMarkers=sum(not r['retrieval']['missing'] for r in rs),pruned=sumCtx('pruned') if live else None,compacted=sumCtx('compacted') if live else None,
      maxEstimated=max(z['context']['prepared'] for z in turns),meanAbsoluteError=mean(abs(z['context']['error']) for z in turns),
      meanBias=mean(z['context']['error'] for z in turns),hintEst=sumCtx('hint') if live else None,schemaEst=sumCtx('schemas'),notesEst=sumCtx('notes') if live else None,
      incompleteAnswers=sum(r['grade']=='partial' for r in rs),meanTTFT=None,notesCreated=sum(len(r['memory']['notes']) for r in rs) if live else None,toolCounts=tools)
metrics={m:stats(subset(m)) for m in groups}
byTask={t:{} for t in ids}
for t in ids:
    for m in groups:
        rs=subset(m,t);s=stats(rs)
        byTask[t][m]=s|dict(grades=[r['grade'] for r in rs],consistency=['Consistently unsuccessful','Unstable','Mostly successful','Consistently successful'][s['correct']])
def change(a,b,p):
    if a==None or b==None:return None
    if p in ['accuracy','weighted','endToEnd','partialPct','wrongPct']:return b-a
    return 100*(b/a-1) if a else None
def table(s):
    for p in s['A']:
        if p in ('grades','consistency','toolCounts'):continue
        a,b,c=[s[m][p] for m in groups]
        yield [p,a,b,c,change(a,b,p),change(a,c,p),change(b,c,p)]
with open(out/'comparison.csv','w') as f:
    w=csv.writer(f)
    w.writerow(['task','metric',*labels,'B vs A','C vs A','C vs B'])
    for t,s in [('overall',metrics),*byTask.items()]:
        for line in table(s):w.writerow([t,*line])
rng=random.Random(manifest['seed'])
boot={}
for x,y in ['AB','AC','BC']:
    samples={p:[] for p in ['accuracy','tokens','seconds','inr','calls','tokensPerCorrect','inrPerCorrect']}
    for _ in range(10000):
        ts=rng.choices(ids,k=8)
        def sums(m):
            d={p:sum(byTask[t][m][p] for t in ts) for p in ['correct','tokens','seconds','inr','calls']}
            return d|dict(accuracy=100*d['correct']/24,tokensPerCorrect=ratio(d['tokens'],d['correct']),inrPerCorrect=ratio(d['inr'],d['correct']))
        a,b=sums(x),sums(y)
        for p,values in samples.items():
            delta=change(a[p],b[p],p)
            if delta!=None:values.append(delta)
    boot[x+y]={p:dict(low=pct(v,.025),high=pct(v,.975),defined=len(v)) for p,v in samples.items()}
save(out/'metrics.json',dict(overall=metrics,byTask=byTask,bootstrap=boot))
for m,s in metrics.items():print(m,s)
