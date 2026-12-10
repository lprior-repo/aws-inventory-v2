import hashlib, os, re, shutil, subprocess, tempfile
from pathlib import Path

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
SOURCE=ROOT/"crates/sweep/src/execution/page/child/context_budget.rs"

def require(ok, msg):
    if not ok:
        raise SystemExit(msg)

def pin(path, sha):
    require(hashlib.sha256(path.read_bytes()).hexdigest()==sha, f"drift: {path}")
    return path

def run(cmd,w,env=None,want=0):
    p=subprocess.run(cmd,cwd=w,env=env,capture_output=True,text=True,timeout=65)
    require(p.returncode==want,f"{cmd} exit {p.returncode}\n{p.stdout}\n{p.stderr}")
    return p.stdout+p.stderr

def change(src,a,b):
    require(src.count(a)==1,f"mutation drift: {a}")
    return src.replace(a,b,1)

def rows(output):
    lines=output.splitlines()
    require(len(lines)==36 and len(set(lines))==36 and all(re.fullmatch(r"\d+,\d+,\d+,\d+,\d+,\d+",r) for r in lines),"invalid receipts")
    return set(lines)

def main():
    src=pin(SOURCE,"475330e543bac23c2de56a193076c4c41359bb35770eabd10206fb473aa9a6a7").read_text()
    jar=pin(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),"28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    v=pin(Path(os.environ["VERUS_BIN"]).resolve(),"e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pin(v.with_name("rust_verify"),"b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    env=dict(os.environ,RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],RUSTUP_TOOLCHAIN="1.100.1")
    with tempfile.TemporaryDirectory(prefix="sweep-child-budget-") as d:
        w=Path(d)
        require(run(["rustc","--version"],w).startswith("rustc 1.100.0 "),"unexpected native Rust")
        for f in ("ChildBudgetReceipt.tla","positive.cfg","strict.cfg"):
            shutil.copyfile(HERE/f,w/f)
        java=["java","-Xmx192m","-cp",str(jar),"tlc2.TLC","-workers","1"]
        out=run(java+["-metadir","normal","-config","positive.cfg","ChildBudgetReceipt"],w)
        model={",".join(r) for r in re.findall(r'<<"child-budget",\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)>>',out)}
        require(len(model)==36 and "108 distinct states found" in out,out)
        out=run(java+["-metadir","strict","-config","strict.cfg","ChildBudgetReceipt"],w,want=12)
        require("Invariant Exact is violated" in out,out)
        charge=src[src.index("    pub(crate) fn charge("):src.index("    pub(crate) fn skip_request(")]
        cap=re.search(r"^pub\(crate\) const MAX_PAGE_CONTEXT_BYTES: usize = .*;$",src,re.M)
        require(cap is not None,"production constant missing")
        (w/"cap.rs").write_text(cap.group()+"\n")
        native=(HERE/"native.rs").read_text()
        for mutant in (False,True):
            body=change(charge,"*total <= MAX_PAGE_CONTEXT_BYTES","*total < MAX_PAGE_CONTEXT_BYTES") if mutant else charge
            (w/"native.rs").write_text(change(native,'include!("charge.rs");',body))
            run(["rustc","--edition=2024","-o","native","native.rs"],w)
            actual=rows(run([str(w/"native")],w))
            if mutant:
                require(actual!=model and "3,0,0,0,0,1" in actual,"strict-cap native control missed")
            else:
                require(actual==model,"native/TLC discrepancy")
        code=(HERE/"verifier.rs").read_text()
        (w/"verifier.rs").write_text(code)
        out=run([str(v),"--compile","-o","verified","verifier.rs"],w,env)
        require(re.search(r"verification results:: [1-9]\d* verified, 0 errors",out),out)
        require(rows(run([str(w/"verified")],w))==model,"compiled Verus/TLC discrepancy")
        (w/"mutant.rs").write_text(change(code,"if bytes <= CAP - used","if bytes < CAP - used"))
        out=run([str(v),"mutant.rs"],w,env,want=1)
        require("postcondition not satisfied" in out,out)
        print("36 two-charge native/TLC/compiled-Verus receipts agree; TLC 108 distinct.")
        print("Strict-cap mutation rejected across the three checks.")

if __name__=="__main__":
    main()
