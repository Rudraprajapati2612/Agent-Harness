"""Extract observable events from archived and current runs. Never export response internals."""
import sys, json, math, os, collections, re, hashlib
from pathlib import Path
from evidence import sources,supporting
from blind import blind,answer,check
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from v2 import original,bench,verify,digest,tasks
from analyze import load
from run import save
out=bench/'results'/Path(sys.argv[1]).name
batch=bench/'logs'/out.name[3:]
target=batch/'context-engineering'
manifest=load(out/'manifest.json')
cfg=load(out/'configuration.json')
historical=load(bench/'metrics.json')['runs']
verify(original/'context-engineering')
verify(target)
assert all(digest(bench/p)==h for p,h in manifest['historical'].items())
assert all(digest(batch/p)==h for p,h in manifest['runner'].items())
def dump(x):return json.dumps(x,separators=(',',':'),ensure_ascii=False)
def size(x):return len(dump(x).encode())
def estimate(x):return math.ceil(size(x)/3)
def units(x):return len(x.encode('utf-16-le'))//2
def read(p):return (target/p).read_text()
def lines(p,start,end):
    b=read(p).encode('utf-16-le')
    return [b[:i*2].decode('utf-16-le','ignore').count('\n')+1 for i in (start,max(start,end-1))]
def safe(s):return re.sub('/home/[^/ ]+/[^\n"]+/context-engineering/', '',s)
def facts(t):
    return {p:[dict(marker=m,line=read(p)[:read(p).index(m)].count('\n')+1) for m in ms] for p,ms in sources[t].items()}
save(out/'evidence.json',{t['id']:dict(requirements=t['expected'],sources=facts(t['id'])) for t in tasks})
def collect(k):
    mode,task,rep=k[0],k[2:-2],int(k[-1])
    live=mode!='A'
    d=batch/'live'/k if live else original/k[2:]
    run=load(d/'run.json')
    logs=d/'logs'
    prompt=next(t['task'] for t in tasks if t['id']==task)
    session=load(logs/'session.json') if live else {}
    state=session.get('state',{})
    events=[json.loads(l) for l in (d/'events.jsonl').read_text().splitlines()] if live else []
    starts=[e for e in events if 'reserve' in e]
    ends=[e for e in events if 'response' in e]
    indexed=events[0]['indexed'] if live else None
    executions={e['id']:e for e in state.get('executions',[])}
    reqs=[]; calls=[]; ctx=[]; opened=[]; retrieved=set(); markers=collections.defaultdict(set)
    first=None; evidence_time=None; complete=None; seen=set(); rep_reads=0
    canonical=set(sources[task]); final=''
    for i in range(1,1+len(list(logs.glob('turn-*-response.json')))):
        base=logs/f'turn-{i}'
        req=load(base.with_suffix('.json'))
        rr=load(Path(str(base)+'-response.json')); res=rr['response']; u=res['usage']
        assert req['model']==cfg['model'] and req['max_tokens']==4096 and res['model']=='claude-haiku-5-5'
        assert set(req)=={'model','max_tokens','messages','system','tools'}
        assert hashlib.sha256(req['system'].encode()).hexdigest()==cfg['system_sha256']
        msgs=req['messages']
        first_text=msgs[0]['content']
        assert (first_text if isinstance(first_text,str) else first_text[0]['text'])==prompt
        hint=msgs[-1]['content'][-1]['text'] if live else ''
        h=json.loads(hint.split('\n',1)[1]) if live else {}
        context={a:req[a] for a in ['system','tools','messages']}
        n=estimate(context);raw=n
        history=state['messages'][:2*i-1] if live else msgs
        b=state['budgets'][i-1] if mode=='C' else {}
        if live:
            assert req['tools']==cfg[mode]['tools'] and state['memoryEnabled']==(mode=='C')
            assert not re.search('"cache_control":',dump(req))
            assert b.get('estimatedInput',n)==n and (mode=='C' or not state['budgets'])
            if len(history)>1:
                tail={**history[-1],'content':history[-1]['content']+[msgs[-1]['content'][-1]]}
                raw=estimate({**context,'messages':history[:-1]+[tail]})
            assert raw>=n
        blocks=[z for m in msgs if isinstance(m['content'],list) for z in m['content'] if z['type']=='tool_result']
        inp=u['input_tokens']+(u.get('cache_creation_input_tokens') or 0)+(u.get('cache_read_input_tokens') or 0)
        candidates=[x['path'] for x in h.get('candidates',[])]
        ctx.append(dict(turn=i,prepared=n,rawPrepared=raw,removed=raw-n,reductionPct=100*(raw-n)/raw,
          transcript=estimate(history),toolResults=sum(map(estimate,blocks)),system=estimate(req['system']),schemas=estimate(req['tools']),
          map=estimate(h['repository']) if h else None,hint=estimate(hint) if hint else None,
          notes=estimate(h['session']) if 'session' in h else 0,injectedNotes=len(h.get('session',{}).get('notes',[])),
          providerInput=inp,error=n-inp,growth=n-ctx[-1]['prepared'] if ctx else None,
          utilization=n/26880 if b else None,pruned=b.get('pruned',0),compacted=b.get('compacted',0),
          placeholders=sum('"omitted":true' in z['content'] for z in blocks),prepMs=starts[i-1]['prepMs'] if live else None))
        reqs.append(dict(turn=i,stop=res['stop_reason'],input=inp,uncached=u['input_tokens'],cacheRead=u.get('cache_read_input_tokens'),
          cacheWrite=u.get('cache_creation_input_tokens'),output=u['output_tokens'],inr=u['cost'],ms=rr['latency_ms'],
          candidates=candidates if live else None,relevantCandidates=[p for p in candidates if supporting(task,p)] if live else None,context=ctx[-1]))
        final=answer(res)
        results=Path(str(base)+'-results.json')
        if not results.exists():continue
        elapsed=ends[i-1]['elapsedMs'] if live else None
        for call,result in zip([z for z in res['content'] if z['type']=='tool_use'],load(results),strict=True):
            uid=call['id'];name=call['name'];args=call['input'];ok=not result['is_error']
            assert uid==result['tool_use_id']
            duration=executions[uid]['durationMs'] if live else None
            if live:elapsed+=duration
            content=executions[uid]['content'] if live else result['content']
            passages=[]
            if ok and name in ['read_files','read_file']:
                p=os.path.normpath(args['path']); start=args.get('offset',0)
                text=content if live else re.sub(r'\n\[cut: \d+ more character \]$','',content)
                end=start+units(text)
                assert read(p).encode('utf-16-le')[start*2:end*2]==text.encode('utf-16-le')
                rep_reads+=int((p,start,end) in seen);seen.add((p,start,end))
                opened.append(p);passages.append((p,start,end,text))
            if ok and name=='search_content':
                for hit in json.loads(content):
                    start=max(0,hit['offset']-80);text=hit['excerpt']
                    passages.append((hit['path'],start,start+units(text),text))
            ranges=[]
            for p,start,end,text in passages:
                retrieved.add(p)
                found=[m for m in sources[task].get(p,[]) if m in text]
                markers[p].update(found)
                if found and first is None:first=len(calls);evidence_time=elapsed
                ranges.append(dict(path=p,start=start,endExclusive=end,lines=lines(p,start,end),markers=found))
            if complete is None and all(set(ms)<=markers[p] for p,ms in sources[task].items()):
                complete=dict(turn=i,call=len(calls)+1)
            calls.append(dict(turn=i,name=name,args=args,id=uid,ms=duration,resultBytes=len(result['content'].encode()),ok=ok,
                invalid=not ok and 'Invalid arguments' in content,ranges=ranges,
                paths=executions[uid]['metadata'].get('sources',[]) if live and name=='search_files' else []))
    stop=session.get('reason',reqs[-1]['stop'] if reqs else 'api_error')
    if stop in ('api_error','context_budget','turn_limit'):final=''
    if live:
        assert sum(z['input'] for z in reqs)==state['tokens']['totalInput']
        assert sum(z['output'] for z in reqs)==state['tokens']['output']
        assert len(calls)==len(executions)
    memory=state.get('memory',{})
    notes=memory.get('notes',[])
    refs=[uid for note in notes for uid in note['evidence']]
    counts=collections.Counter(z['name'] for z in calls)
    relevant=sorted(p for p in retrieved if supporting(task,p))
    def duplicates(names,failed=False):
        seq=[(z['name'],dump(z['args'])) for z in calls if z['name'] in names and (not failed or not z['ok'])]
        return len(seq)-len(set(seq))
    ret=dict(completeAt=complete,extraCallsAfterCompleteTurn=sum(z['turn']>complete['turn'] for z in calls) if complete else None,indexed=indexed,opened=opened,relevantOpened=sorted(set(opened)&set(relevant)),otherOpened=sorted(set(opened)-set(relevant)),
        retrieved=sorted(retrieved),relevant=relevant,precision=len(relevant)/len(retrieved) if retrieved else None,
        recall=len(canonical&retrieved)/len(canonical),candidateRecall6=len(canonical&set(reqs[0]['candidates']))/len(canonical) if live and reqs else None,
        candidates=[r['candidates'] for r in reqs],callsBeforeEvidence=first,approxFirstEvidenceMs=evidence_time,
        missing={p:sorted(set(ms)-markers[p]) for p,ms in sources[task].items() if set(ms)-markers[p]},
        repeatedRanges=rep_reads,repeatedSearches=duplicates(['search_files','search_content']),repeatedLists=duplicates(['list_files']),
        repeatedFailures=duplicates(counts,True),tools=counts)
    mem=dict(observations=len(memory.get('observations',[])),notes=notes,evidenceIDs=refs,valid=sum(uid in executions and not executions[uid]['isError'] for uid in refs),
        duplicateNotes=len(notes)-len(set(n['text'] for n in notes)),explicitFinalReferences=sum(uid in final for uid in refs),updates=counts['update_notes'],reads=counts['read_notes'])
    total=lambda f:sum(r[f] or 0 for r in reqs)
    row=dict(task=task,rep=rep,mode=mode,blind=blind(k),seconds=run['seconds'],stop=stop,requests=len(reqs),calls=len(calls),
        input=total('input'),output=total('output'),tokens=total('input')+total('output'),peak=max((r['input'] for r in reqs),default=None),
        cacheRead=total('cacheRead'),cacheWrite=total('cacheWrite'),uncached=total('uncached'),inr=total('inr'),toolErrors=sum(not z['ok'] for z in calls),
        invalid=sum(z['invalid'] for z in calls) if live else None,modelMs=total('ms'),finalMs=reqs[-1]['ms'] if final else None,
        firstToolMs=ends[0]['elapsedMs'] if live and calls else None,indexMs=events[0]['indexMs'] if live else None,
        prepMs=sum(events[-1]['prepared']) if live else None,toolMs=sum(z['ms'] for z in calls) if live else None,ttft=None,
        finalTranscriptEst=estimate(state['messages'] if live else history+[dict(role='assistant',content=res['content'])]),finalChars=len(final),empty=not final.strip(),flags=check(task,final),answer=final,prompt=prompt,turns=reqs,tools=calls,retrieval=ret,memory=mem)
    if not live:
        a=historical[k[2:]]
        assert row['calls']==a['calls'] and row['input']==a['input_total'] and row['output']==a['output'] and math.isclose(row['inr'],a['inr'])
    return row
if __name__=='__main__':
    rows={}
    for k in ['A-'+k for k in historical]+manifest['order']:
        if k[0]!='A' and not (batch/'live'/k/'run.json').exists():continue
        rows[k]=collect(k)
    save(batch/'observations.json',rows)
    print(len(rows))
