import ast
import csv
import hashlib
import itertools
import os
import re
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

repo = Path(os.environ['INVENTORY_SOURCE_ROOT'])
base = repo / 'crates/engine/src/inventory/postgres'
mark = (base / 'completion/success.rs').read_bytes()
if hashlib.sha256(mark).hexdigest() != 'b6f61a46eda1f8cdeed81f5821c2858d942edd649698eb545998866e7e8b9c48':
    raise SystemExit('unexpected MARK source hash')
sql = re.search(rb'const MARK: &str = "([^"]+)";',mark)[1].decode()
decl = pins.verified_bytes(base / "schema/shared.rs", "433e6690877f255185dc19825b74901a840163358b2bd170ea9d1ef0dbece52b").decode()
wanted = ('sweeps','work_queue','scope_outcomes')
ddl = [re.search(r'"(CREATE TABLE inventory\.'+name+r'\([^"\n]+)"',decl)[1] for name in wanted]
work = {'absent':0,'unclaimed':1,'current':2,'mismatch':3}
outcomes = {'missing':0,'complete':1,'failed':2,'unobserved':3}
results = [('missing',0)] + list(itertools.product(list(outcomes)[1:],(-5,0,8)))
pair_flags = [(0,2),(1,3),(2,4)]
grid = list(itertools.product(work,work,results,results,('missing','failed'),('missing','complete'),pair_flags))
if len(grid) != 19200:
    raise SystemExit('unexpected input size')
with Path('cases.csv').open('w') as host, Path('full.sql').open('w') as db:
    print('CREATE SCHEMA inventory',*ddl,'SET search_path=inventory;',sep=';\n',file=db)
    print('BEGIN;',file=db)
    def copy(table, cols, rows):
        print(f"COPY {table}({cols}) FROM stdin WITH (FORMAT csv);",file=db)
        w=csv.writer(db,lineterminator='\n')
        w.writerows(rows)
        print('\\.',file=db)
    copy('sweeps','sweep_id,account,started_at,completed,ended_at',((i,'fixture',0,c,t) for i,(*_,(c,t)) in enumerate(grid)))
    wr,ors = [],[]
    for i,(a,b,c,d,e,f,(done,ended)) in enumerate(grid):
        print(i,work[a],work[b],outcomes[c[0]],outcomes[d[0]],c[1],d[1],done,ended,sep=',',file=host)
        for k,tag in enumerate((a,b),1):
            if tag != 'absent':
                gen,auth={'unclaimed':(0,0),'current':(1,1),'mismatch':(2,1)}[tag]
                wr.append((i,fr'\x0{k}',r'\x',2,gen,auth,0))
        for k,(key,stamp) in enumerate((c,d,(e,8),(f,8)),1):
            if key != 'missing':
                ors.append((str(i)+'x' if k==4 else i, fr'\x0{1 if k==4 else k}',key,stamp))
    copy('work_queue','sweep_id,scope_key,bindings,state,generation,authority_generation,lease_until',wr)
    copy('scope_outcomes','sweep_id,scope_key,outcome,observed_at',ors)
    print('COMMIT; ANALYZE;',file=db)
    print('PREPARE receipt(text,bigint) AS '+sql+';',file=db)
    print('BEGIN;',file=db)
    for i in range(len(grid)):
        print(f"EXECUTE receipt('{i}',7);",file=db)
    print('COMMIT; COPY (SELECT sweep_id,completed,ended_at FROM sweeps ORDER BY sweep_id::int) TO STDOUT WITH (FORMAT CSV);',file=db)
index = {(a,b,*c,*d,e,f,*p): i for i,(a,b,c,d,e,f,p) in enumerate(grid)}
receipts = {}
for m in re.finditer(r'<<\s*("RECEIPT",.*?)>>',Path('receipts.log').read_text(),re.S):
    t=ast.literal_eval('('+m[1]+')')
    k=tuple(t[1:-2])
    if k not in index or index[k] in receipts: raise SystemExit(f'duplicate/extra TLC receipt: {k}')
    receipts[index[k]]=t[-2:]
if receipts.keys() != set(range(len(grid))): raise SystemExit(f'missing TLC projections ({len(receipts)})')
Path('tlc.csv').write_text(''.join(f'{i},{r[0]},{r[1]}\n' for i,r in sorted(receipts.items())))
