"""Compare exact-source native, TLC, and verified keep-finalization receipts."""
from hashlib import sha256
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

def require(condition, detail):
    if not condition:
        raise SystemExit(detail)

def digest(path, expected):
    require(sha256(path.read_bytes()).hexdigest() == expected, f"unexpected SHA-256: {path}")
    return path

def checked(args, work, status=0, env=None):
    ran = subprocess.run(args, cwd=work, env=env, text=True, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, check=False, timeout=60)
    require(ran.returncode == status, f"{args[0]} returned {ran.returncode}, expecting {status}\n{ran.stdout}")
    return ran.stdout

def main():
    jar = digest(Path(os.environ['TLA2TOOLS_JAR']).resolve(),
        '28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b')
    v = digest(Path(os.environ['VERUS_BIN']).resolve(),
        'e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8')
    digest(v.with_name('rust_verify'), 'b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900')
    env = dict(os.environ, RUSTUP_HOME=os.environ['VERUS_RUSTUP_HOME'], RUSTUP_TOOLCHAIN='1.100.1')
    body = b''.join((ROOT/"crates/harness/src/e2e.rs").read_bytes().splitlines(keepends=True)[70:87])
    require(sha256(body).hexdigest()=="68e57c7eb4f0f566a5d69821924b1301c1c5b97956c0e487e009ca841f079926",
            "Run::finish source drift")
    with tempfile.TemporaryDirectory(prefix="harness-keep-") as d:
        work = Path(d)
        for p in HERE.iterdir():
            if p.suffix in ('.cfg','.tla'):
                shutil.copyfile(p, work/p.name)
        require(checked(["rustc", "--version"], work).startswith("rustc 1.100.0 "), "wrong Rust")
        (work/"receipt.rs").write_bytes((HERE/"receipt-prefix").read_bytes()+body+(HERE/"receipt-suffix").read_bytes())
        checked(["rustc", "--edition=2024", "-Dwarnings", "receipt.rs", "-o", "native"], work)
        native = checked(["./native"], work)
        (work/"receipt.log").write_text(native)
        proof=(ROOT/"specs/verus/harness_e2e_keep/e2e_keep.rs").read_text()
        (work/"proof.rs").write_text(proof)
        positive = checked([v,"--compile","-o","proof","proof.rs"],work,env=env)
        require("1 verified, 0 errors" in positive, positive)
        emit = checked(["./proof"],work).splitlines()
        native_rows = [row for row in native.splitlines() if row.startswith("case,")]
        require(len(native_rows)==len(emit)==32 and native_rows==emit,"native/Verus receipts differ")
        for name, violation, states in [
            ("Normal", None, 38),("Enter","RetainNeedsReceipt",39),
            ("SignalError","RetainNeedsReceipt",35),("Reach","RetainDespiteChildFailureUnreachable",34),
        ]:
            args=["java","-Xmx192m","-jar",jar,"-workers","1","-metadir","states-"+name,
                  "-config",name+".cfg"]
            if violation is None: args+=["-dump","dump.txt"]
            out=checked(args+["E2eKeep.tla"],work,12 if violation else 0)
            require(f"{states} distinct states found" in out,out)
            if violation:
                require(f"Invariant {violation} is violated." in out,out)
            else:
                require("No error has been found" in out and "56 states generated" in out,out)
        print(checked([sys.executable, HERE/"compare_terminal.py"],work),end="")
        old="let retain = waited && signal_ok;"
        require(proof.count(old)==1,"mutation anchor changed")
        (work/"mutant.rs").write_text(proof.replace(old,"let retain = waited;"))
        result=checked([v,"mutant.rs"],work,1,env)
        require("postcondition not satisfied" in result and re.search(r"\b0 verified, 1 errors\b", result), result)
        print("32 exact Rust/Verus receipts, 18 TLC terminal receipts, four controls matched.")

if __name__=="__main__":
    main()
