from pathlib import Path
import os, re, hashlib, subprocess, tomllib
root=Path.cwd()
def require(x,msg):
    if not x:raise RuntimeError(msg)
def run(command,cwd=root,exitcode=0,env=None):
    p=subprocess.run(command,cwd=cwd,env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=40)
    require(p.returncode==exitcode,f"{command}: {p.returncode}\n{p.stderr}\n{p.stdout}")
    return p.stdout+"\n"+p.stderr
def rows(s,tlc):
    match=re.findall(r"(?m)^<<(\d+, \d+, \d+, \d+, \d+, \d+)>>$",s) if tlc else re.findall(r"(?m)^(\d+,\d+,\d+,\d+,\d+,\d+)$",s)
    return [tuple(map(int,x.split(","))) for x in match]
def packages(path):
    return {(p['name'],p['version'],p['source'],p['checksum']) for p in tomllib.loads(path.read_text())['package'] if 'checksum' in p}
a=packages(root/'native/Cargo.lock')
require(len(a)>0 and a<=packages(root/'repo/Cargo.lock'),'lock identity drift')
print(len(a),'exact root lock identities')
jar=root/'tla2tools.jar'
require(hashlib.sha256(jar.read_bytes()).hexdigest()=="28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",'TLC mismatch')
run(['python3','extract.py','repo','native/src'])
normal=None
for fault,witness in [('good',None),('start',(1,1,1,2,1,1)),('order',(21,12,0,2,0,1)),('collapse',(11,1,0,2,0,1))]:
    source=root/'native/src'/('execution/scheduler.rs' if fault=='start' else 'extract.rs')
    old=source.read_text()
    try:
        if fault=='start':
            key='Ok(_) if state.first_error.is_some() => break,'
            value='Ok(_) if false => break,'
        elif fault in {'order','collapse'}:
            key='std::mem::take(&mut *self.leases()).into_values().collect()'
            op='v.sort_by_key(|a| a.0);' if fault=='order' else 'v.dedup();'
            value=f'let mut v:Vec<_>={key}; {op} v'
        else:
            key=value=''
        if key:
            require(old.count(key)==1,'mutant target drift')
            source.write_text(old.replace(key,value))
        n=rows(run(['cargo','run','--quiet','--offline','--locked'],root/'native'),False)
        tlog=run(['java','-Xmx192m','-cp',str(jar),'tlc2.TLC','-workers','1','-deadlock','-metadir','verify-'+fault,'-config','order-'+fault+'.cfg','SweepClaimOrder'],exitcode=12 if witness else 0)
        t=rows(tlog,True)
        require(len(set(n))==len(n)==6,'invalid native domain')
        if witness:
            require('Invariant Receipt is violated' in tlog and witness in t and witness in set(n)-normal,
                    'mutation failed to produce corresponding witness')
            print(fault,'matched counterexample',witness)
        else:
            require('30 states generated, 24 distinct states found' in tlog,'unexpected TLC bound')
            normal=set(n)
            require(normal==set(t) and {row[0] for row in normal}=={1,2,11,12,21,22},'native/TLC mismatch')
            print('all six native/TLC receipts match',sorted(normal))
    finally:
        source.write_text(old)

verus=Path(os.environ["VERUS_BIN"]).resolve()
for path,digest in [
    (verus,"e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8"),
    (verus.with_name("rust_verify"),"b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900"),
]:
    require(hashlib.sha256(path.read_bytes()).hexdigest()==digest,"unexpected Verus binary")
env=os.environ.copy()
env.pop("RUSTUP_TOOLCHAIN",None)
env["RUSTUP_HOME"]=os.environ["VERUS_RUSTUP_HOME"]
proof=root/"claim_verus.rs"
binary=root/"claim-verus"
require("1 verified, 0 errors" in run([str(verus),"--compile","-o",str(binary),str(proof)],env=env),"Verus proof count")
require(set(rows(run([str(binary)]),False))==normal,"Verus/native/TLC mismatch")
print("Verus projection proves and matches all six receipts")
for label,key,value in [
    ("start","let started = 0u8;","let started = attached;"),
    ("order","local_ledger = 10 * local_ledger + next;","local_ledger = if local_ledger > next { 10 * next + local_ledger } else { 10 * local_ledger + next };"),
    ("collapse","local_ledger = 10 * local_ledger + next;","if next != local_ledger { local_ledger = 10 * local_ledger + next; }"),
]:
    src=proof.read_text()
    require(src.count(key)==1,"drift in Verus fault target")
    mutant=root/(label+"_verus.rs")
    mutant.write_text(src.replace(key,value))
    log=run([str(verus),str(mutant)],exitcode=1,env=env)
    require("postcondition not satisfied" in log and "0 verified, 1 errors" in log,log)
    print(label,"Verus postcondition failed as expected")
