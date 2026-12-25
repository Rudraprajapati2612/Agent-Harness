"""Run from any directory with python3 path/to/run.py --run after cost approval."""
import datetime, hashlib, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

bench = Path(__file__).resolve().parent
app = bench.parent
root = app.parents[1]
tasks = json.loads((bench / 'tasks.json').read_text())

def save(path, data):
    path.write_text(json.dumps(data, indent=2) + '\n')

def git(*args):
    return subprocess.check_output(['git', *args], cwd=root).decode().strip()

def prepare():
    (bench/'logs').mkdir(exist_ok=True)
    now = datetime.datetime.now().astimezone()
    batch = Path(tempfile.mkdtemp(prefix=now.strftime('%Y%m%d-%H%M%S-'), dir=bench/'logs'))
    project = batch/'context-engineering'
    baseline = json.loads((bench/'manifest.json').read_text())
    frozen = bench/'logs/20261223-130242-400h9waj/context-engineering'
    if hashlib.sha256((bench/'tasks.json').read_bytes()).hexdigest() != baseline['tasks_sha256']:
        raise ValueError('Task set differs from the baseline')
    for name, digest in baseline['files'].items():
        src = frozen/name
        if src.is_symlink() or not src.resolve().is_relative_to(frozen.resolve()):
            raise ValueError('Unexpected snapshot path')
        dest = project/name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src,dest)
        if hashlib.sha256(dest.read_bytes()).hexdigest() != digest:
            raise ValueError(f'Baseline mismatch in {name}')
    shutil.copytree(app/'src', batch/'src')
    runner = {str(p.relative_to(batch)):hashlib.sha256(p.read_bytes()).hexdigest()
              for p in sorted((batch/'src').rglob('*.ts'))}
    save(batch/'manifest.json',dict(commit=git('rev-parse','HEAD'),date=now.isoformat(),
        bun=subprocess.check_output(['bun','--version']).decode().strip(),files=baseline['files'],
        project_commit=baseline['commit'], runner=runner, mode='retrieval',
        tasks_sha256=baseline['tasks_sha256']))
    return batch

def run(batch, task, rep, preload=None):
    folder = batch/f"{task['id']}-{rep}"
    folder.mkdir()
    command = ['bun','--env-file='+str(app/'.env')]
    if preload:
        command += ['--preload',str(preload)]
    command += [str(batch/'src/agent/agent.ts'),str(batch/'context-engineering'),task['task']]
    start = time.monotonic()
    env = dict(os.environ, AGENT_BENCH='1', AGENT_WEB='0')
    result = subprocess.run(command,cwd=folder,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    save(folder/'run.json',dict(task=task['id'],rep=rep,seconds=time.monotonic()-start,exit=result.returncode))
    print(folder.name, result.returncode, flush=True)
    return result.returncode

if __name__ == '__main__':
    if sys.argv[1:] not in (["--prepare"], ["--run"]):
        sys.exit("Use --prepare to snapshot only or --run for 24 paid trials.")
    os.umask(0o077)
    batch = prepare()
    print(batch,flush=True)
    if sys.argv[1:] == ['--prepare']:
        sys.exit()
    for rep in range(1,4):
        for task in tasks:
            if run(batch,task,rep):
                sys.exit('Failed trial. Inspect its sanitized logs before continuing.')
