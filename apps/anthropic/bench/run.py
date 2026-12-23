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
    hashes = {}
    for name in git('ls-files','--cached','--others','--exclude-standard','-z').split('\0'):
        if not name or name.startswith('apps/anthropic/bench/'):
            continue
        src = root/name
        if src.is_symlink() or src.name.startswith('.env'):
            raise ValueError('Unexpected symlink or environment file')
        if not src.exists():
            continue
        dest = project/name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src,dest)
        hashes[name] = hashlib.sha256(dest.read_bytes()).hexdigest()
    save(batch/'manifest.json',dict(commit=git('rev-parse','HEAD'),date=now.isoformat(),
        bun=subprocess.check_output(['bun','--version']).decode().strip(),files=hashes,
        tasks_sha256=hashlib.sha256((bench/'tasks.json').read_bytes()).hexdigest()))
    shutil.copytree(project/'apps/anthropic/src', batch/'src')
    # Instrument only the disposable runner. Fail if the original call sites change.
    entry = batch/'src/agent.ts'
    source = entry.read_text()
    for original, replacement in [
        ('const res = await client.messages.create(req);', '''
  const start = performance.now();
  const res = await client.messages.create(req).then(response => {
    record(turn, "response", { latency_ms: performance.now()-start, response });
    return response;
  }, error => {
    record(turn, "error", { latency_ms: performance.now()-start,
      name: error.name, status: error.status, code: error.code, message: error.message });
    throw error;
  });'''),
        ('// Send all tool results', 'record(turn, "results", results);\n  // Send all tool results'),
        ('JSON.stringify(req, null, 2)', 'serialize(req)')]:
        assert source.count(original)==1
        source = source.replace(original,replacement)
    entry.write_text(source + '''
import { writeFileSync } from "node:fs";
function serialize(value: unknown) {
  let json = JSON.stringify(value, null, 2);
  for (const key of [process.env.AICREDITS_API_KEY, process.env.ANTHROPIC_AUTH_TOKEN, process.env.ANTHROPIC_API_KEY]) {
    if (key) json = json.replaceAll(key, "[redacted]").replaceAll(JSON.stringify(key).slice(1,-1), "[redacted]");
  }
  return json;
}
function record(turn: number, kind: string, value: unknown) {
  writeFileSync(`logs/turn-${turn}-${kind}.json`, serialize(value), {flag:"wx"});
}
''')
    return batch

def run(batch, task, rep, preload=None):
    folder = batch/f"{task['id']}-{rep}"
    folder.mkdir()
    command = ['bun','--env-file='+str(app/'.env')]
    if preload:
        command += ['--preload',str(preload)]
    command += [str(batch/'src/agent.ts'),str(batch/'context-engineering'),task['task']]
    start = time.monotonic()
    result = subprocess.run(command,cwd=folder,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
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
