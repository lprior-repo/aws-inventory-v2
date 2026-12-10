from pathlib import Path
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else HERE.parents[2]
if len(sys.argv)>2:
    raise SystemExit('usage: check.py [REPOSITORY]')
PINS = {
    'TLC_JAR': '28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b',
    'VERUS_BIN': 'e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8',
}

def check_file(path, digest):
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise SystemExit(f'digest mismatch: {path.name}')

def pin(var):
    path = Path(os.environ[var]).resolve(strict=True)
    check_file(path, PINS[var])
    return path

def run(args, expected=0, env=None, stdout_only=False):
    run = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, check=False, env=env, timeout=150)
    if run.returncode!=expected:
        raise SystemExit(f'{args[0]} returned {run.returncode}; expected {expected}:\n{run.stdout}\n{run.stderr}')
    return run.stdout if stdout_only else run.stdout+run.stderr

def req(ok, message):
    if not ok:
        raise SystemExit(message)

def lock(path):
    return {(p['name'],p['version'],p['source'],p['checksum']) for p in tomllib.loads(path.read_text())['package'] if 'checksum' in p}

def receipts(text):
    pat = r'^<<"RECEIPT", <<([0-9](?:, [0-9]){5})>>, "([a-z]+)", "([ORF]*)">>$'
    return sorted(a.replace(', ','')+'|'+b+'|'+c for a,b,c in re.findall(pat,text,re.M))

def model(jar, name, failure=None):
    result=run(['java','-Xmx192m','-cp',jar,'tlc2.TLC','-workers','1','-config',name+'.cfg','LivePageReceipt.tla'], 12 if failure else 0)
    if failure:
        req(f'Error: Invariant {failure} is violated.' in result, f'Wrong TLC rejection for {name}:\n{result}')
        print(f'{name}: expected {failure} violation')
    else:
        req('1495 states generated, 1495 distinct states found, 0 states left on queue.' in result, 'Unexpected TLC coverage')
        print('TLC: 1495 generated and distinct states')
    return result

def main():
    jar, verus = pin('TLC_JAR'), pin('VERUS_BIN')
    check_file(verus.with_name('rust_verify'), 'b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900')
    venv = {**os.environ, 'RUSTUP_HOME':os.environ['VERUS_RUSTUP_HOME'], 'RUSTUP_TOOLCHAIN':'1.100.1'}
    native_env = {**os.environ, 'RUSTUP_TOOLCHAIN':'1.100.0', 'CARGO_BUILD_JOBS':'1', 'CARGO_INCREMENTAL':'0', 'CARGO_PROFILE_DEV_DEBUG':'0'}
    native_env.pop('CARGO_TARGET_DIR',None)
    with tempfile.TemporaryDirectory(prefix='inventory-live-page-') as work:
        os.chdir(work)
        for pat in ('Cargo*','*.tla','*.cfg','receipt_verus.rs'):
            for p in HERE.glob(pat):
                shutil.copy2(p, '.')
        Path('src').mkdir()
        shutil.copy2(HERE/'adapter.rs','src/main.rs')
        used = lock(Path('Cargo.lock'))
        req(len(used)==15 and used<=lock(ROOT/'Cargo.lock'), 'Reduced dependencies differ from repo lock.')
        print(run([sys.executable,HERE/'extract.py',ROOT,'src/exact.rs']),end='')
        result=model(jar,'LivePageReceipt')
        tla=receipts(result)
        req(len(tla)==640 and len(set(tla))==640, 'TLC output is not complete and unique.')
        native = sorted(run(['cargo','run','--locked','--offline','--quiet'],env=native_env,stdout_only=True).splitlines())
        req(native == tla, 'Exact-source native output differs from TLC.')
        result=run([verus,'--compile','-o','proof','receipt_verus.rs'],env=venv)
        req('1 verified, 0 errors' in result, f'Unexpected Verus result: {result}')
        replay=sorted(run(['./proof']).splitlines())
        req(replay==tla, 'Verified executable adapter differs from native/TLC receipts.')
        print('Matched all 640 unique native, TLC and Verus receipts; 15 exact locked registry packages.')
        for name,inv in [
            ('early','ReceiptRequiresSuccessfulFinish'),
            ('reach','NoSuccessfulReceipt'),('timeout','NoFinishTimeout'),
            ('pending','NoInFlightCancel'),('biased','NoBiasedCancel')]:
            model(jar,'LivePageReceipt_'+name,inv)
        run([sys.executable,HERE/'extract.py',ROOT,'src/exact.rs','--early'])
        early=sorted(run(['cargo','run','--locked','--offline','--quiet'],env=native_env,stdout_only=True).splitlines())
        changes=[(old,new) for old,new in zip(tla,early) if old!=new]
        req(len(early)==640 and len(changes)==5 and all(new.endswith('|page|OR') for _,new in changes),
            'Early-receipt native mutant was not rejected on the five finish cases.')
        proof=Path('receipt_verus.rs').read_text()
        req(proof.count('0=>(0,3)')==1, 'Verus mutation anchor changed.')
        Path('mutant.rs').write_text(proof.replace('0=>(0,3)','0=>(0,2)'))
        err=run([verus,'mutant.rs'],expected=1,env=venv)
        req('postcondition not satisfied' in err and '1 errors' in err, f'Unexpected Verus negative result:\n{err}')
        print('Rejected early-receipt controls in native, TLC and Verus.')

if __name__=='__main__':
    main()
