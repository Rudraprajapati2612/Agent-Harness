"""Extra matched-workload diagnostics for the report."""
from collect import *
from statistics import mean
rows=load(batch/'observations.json')
stats={}
for m in 'ABC':
    rs=[v for v in rows.values() if v['mode']==m]
    turns=[z for v in rs for z in v['turns']]
    counts=collections.Counter(z['name'] for v in rs for z in v['tools'])
    avg=lambda k:mean(r[k] for r in rs)
    def reduce_ctx(k):return sum(z['context'][k] or 0 for z in turns)
    stats[m]=dict(indexed=len(rs[0]['retrieval']['indexed']) if m!='A' else None,
        schema=turns[0]['context']['schemas'],system=turns[0]['context']['system'],map=turns[0]['context']['map'],
        initialInput=mean(v['turns'][0]['input'] for v in rs),
        repeatedToolResultEst=reduce_ctx('toolResults'),hintEst=reduce_ctx('hint') if m!='A' else None,
        rawPrepared=reduce_ctx('rawPrepared'),prepared=reduce_ctx('prepared'),removed=reduce_ctx('removed'),
        catalogEstimateINR=(sum(v['input'] for v in rs)*9.75988776+sum(v['output'] for v in rs)*48.7994388)/1e6,
        observations=sum(v['memory']['observations'] for v in rs),updates=counts['update_notes'],reads=counts['read_notes'],
        injectedNotes=reduce_ctx('injectedNotes'),numWithEvidence=sum(v['retrieval']['callsBeforeEvidence']!=None for v in rs),
        otherOpened=sum(len(v['retrieval']['otherOpened']) for v in rs), capped=[k for k,v in rows.items() if k[0]==m and v['stop']=='max_tokens'],
        totalModelShare=sum(v['modelMs'] for v in rs)/sum(v['seconds']*1000 for v in rs),
        finalModelShare=sum(v['finalMs'] for v in rs)/sum(v['modelMs'] for v in rs),
        inputPerMillion=1e6*sum(load((original/k[2:] if m=='A' else batch/'live'/k)/'logs/turn-1-response.json')['response']['usage']['cost_details']['prompt_cost_inr'] for k in rows if k[0]==m)/sum(v['turns'][0]['input'] for v in rs))
    print(m,stats[m])
    for k,v in rows.items():
        if k[0]!=m:continue
        if 'cut-lock' in k:print(k,[z['args'] for z in v['tools']])
        if 'workspace' in k:print(k,v['calls'],v['requests'],v['peak'],len(v['retrieval']['otherOpened']),v['retrieval']['missing'].keys(),v['finalChars'])
save(out/'diagnostics.json',stats)
