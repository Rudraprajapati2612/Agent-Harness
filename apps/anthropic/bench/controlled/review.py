"""Attach adjudications by anonymous ID, never by arm. Usage: ... results/id '<json object>' """
import sys,json
from pathlib import Path
p=Path(sys.argv[1])/'review.json'
g=json.loads(p.read_text())
for name,data in json.loads(sys.argv[2]).items():
    assert name not in g
    g[name]=data or {'grade':'correct'}
p.write_text(json.dumps(g,indent=2)+'\n')
