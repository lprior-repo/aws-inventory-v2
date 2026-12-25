"""Compare settled deadline/cancellation receipts at the source boundary."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

def require(ok, msg):
    if not ok:
        raise SystemExit(msg)

def pinned(path, expected):
    require(hashlib.sha256(path.read_bytes()).hexdigest()==expected, f"pin drift: {path}")
    return path

def run(args, cwd, expected=0, env=None):
    p=subprocess.run(args,cwd=cwd,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                     check=False,timeout=65,env=env)
    require(p.returncode==expected,f"{args[0]} returned {p.returncode}, expected {expected}\n{p.stdout}")
    return p.stdout

def receipts(s):
    return [tuple(map(int,m)) for m in re.findall(
        r'^<<\s*<<(\d), (\d)>>, (\d), (\d), <<(\d), (\d)>>\s*>>$',s,re.M)]

def main():
    pinned(ROOT/"crates/fleet/src/orchestration.rs","da912b9bafd676689ce61eee1dffc8a8f3effa77257738c17af723aebf113318")
    # Pin the exact Outcome enum block native_oracle slices from outcome.rs;
    # a whole-file pin would also freeze unrelated FleetTotals edits.
    outcome_src=(ROOT/"crates/fleet-core/src/outcome.rs").read_text()
    require(outcome_src.count("pub enum Outcome {\n    Complete,\n    Partial,\n    Failed,\n    Cancelled,\n    TimedOut,\n    Busy,\n    ContractMismatch,\n}")==1,"outcome enum drift")
    jar=pinned(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),"28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    v=pinned(Path(os.environ["VERUS_BIN"]).resolve(),"e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pinned(v.with_name("rust_verify"),"b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    env=dict(os.environ,RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],RUSTUP_TOOLCHAIN="1.100.1")
    with tempfile.TemporaryDirectory(prefix="fleet-receipt-") as name:
        d=Path(name)
        for p in HERE.iterdir():
            if p.suffix in (".tla",".cfg"):
                shutil.copyfile(p,d/p.name)
        require(run(["rustc","--version"],d).startswith("rustc 1.100.0 "), "wrong Rust")
        run(["rustc","--edition=2024","-Dwarnings",HERE/"native_oracle.rs","-o","generator"],d)
        (d/"native.rs").write_text(run(["./generator",ROOT],d))
        run(["rustc","--edition=2024","-Dwarnings","native.rs","-o","native"],d)
        native=run(["./native"],d)
        proof=(ROOT/"specs/verus/fleet_deadline_receipts/settlement.rs").read_text()
        (d/"settlement.rs").write_text(proof)
        verified=run([v,"--compile","-o","settlement","settlement.rs"],d,env=env)
        require("1 verified, 0 errors" in verified,verified)
        require(native==run(["./settlement"],d),"native/Verus receipts differ")
        old="if k == 3 { (expected,k) }"
        require(proof.count(old)==1,"Verus control drift")
        (d/"mutant.rs").write_text(proof.replace(old,"if k == 3 { (expected,code) }"))
        rejected=run([v,"mutant.rs"],d,1,env=env)
        require("postcondition not satisfied" in rejected and "0 verified, 1 errors" in rejected,rejected)
        for cfg,status in (("FleetAccountSettlement",0),("DropAmbiguity",12)):
            log=run(["java","-Xmx192m","-jar",jar,"-workers","1","-metadir","states-"+cfg,
                "-config",cfg+".cfg","FleetAccountSettlement.tla"],d,status)
            if status:
                require("Invariant AmbiguityPreserved is violated." in log,log)
            else:
                actual=receipts(native)
                expected=receipts(log)
                require(len(actual)==len(set(actual))==len(expected)==len(set(expected))==116
                     and set(actual)==set(expected) and "348 states generated, 232 distinct states found" in log,
                     "native/TLC receipt or coverage mismatch")
        print("116 exact native/TLC/Verus receipts; 232 distinct states; both ambiguity-loss controls rejected.")

if __name__=="__main__":
    main()
