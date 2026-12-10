"""Compare the real join_all, bounded TLC terminal, and Verus receipt results."""
from pathlib import Path
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

def require(ok, msg):
    if not ok:
        raise SystemExit(msg)

def pinned(path, expected):
    require(hashlib.sha256(path.read_bytes()).hexdigest() == expected, f"pin drift: {path}")
    return path

def run(cmd, wd, status=0, env=None):
    p = subprocess.run(cmd, cwd=wd, env=env, text=True, stdout=subprocess.PIPE,
                       stderr=subprocess.STDOUT, timeout=90, check=False)
    require(p.returncode == status, f"{cmd}: expected exit {status} got {p.returncode}\n{p.stdout}")
    return p.stdout

def rows(output):
    return [tuple(int(x) for x in r) for r in re.findall(
        r"^<<(\d), (\d), (\d), (\d), (\d), (\d)>>$", output, re.M)]

def lock_ids(path):
    return {(x["name"],x["version"],x.get("source"),x["checksum"])
            for x in tomllib.loads(path.read_text())["package"] if "checksum" in x}

def main():
    source = ROOT/"crates/fleet/src/service/monitor.rs"
    p = re.search(r"^pub\(super\) async fn join_all\(.*?^}",source.read_text(),re.M|re.S)
    require(p is not None, "missing join_all")
    body = p[0].replace("pub(super) ", "", 1)
    require(hashlib.sha256((p[0]+"\n").encode()).hexdigest() ==
            "502c814f4d725a775d1ee8ad8a3ecb66c54837b70b712526b94ebb6a62926bfb",
            "source body drift")
    jar = pinned(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),
                 "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    v = pinned(Path(os.environ["VERUS_BIN"]).resolve(),
               "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pinned(v.with_name("rust_verify"),
           "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    venv = dict(os.environ,RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],RUSTUP_TOOLCHAIN="1.100.1")
    with tempfile.TemporaryDirectory(prefix="fleet-monitor-join-") as temp:
        wd = Path(temp)
        (wd/"src").mkdir()
        shutil.copyfile(HERE/"native.Cargo.toml",wd/"Cargo.toml")
        shutil.copyfile(HERE/"native.rs",wd/"src/main.rs")
        shutil.copyfile(ROOT/"Cargo.lock",wd/"Cargo.lock")
        (wd/"src/production.rs").write_text(body+"\n")
        for f in ("MonitorJoin.tla","Good.cfg","Early.cfg"):
            shutil.copyfile(HERE/f,wd/f)
        require(run(["rustc","--version"],wd).startswith("rustc 1.100.0 "), "native Rust pin mismatch")
        nenv = dict(os.environ,CARGO_INCREMENTAL="0",CARGO_BUILD_JOBS="1",CARGO_PROFILE_DEV_DEBUG="0",
                    CARGO_TARGET_DIR=str(wd/"target"))
        run(["cargo","metadata","--offline","--format-version","1"],wd,env=nenv)
        scoped = lock_ids(wd/"Cargo.lock")
        require(len(scoped)==2 and scoped <= lock_ids(ROOT/"Cargo.lock"),"dependency drift")
        native = run(["cargo","run","--offline","--locked","--quiet"],wd,env=nenv)
        old = "result = Err(error);"
        require(body.count(old)==1,"native negative drift")
        # Keep the original mutable variable used so the control compiles cleanly.
        (wd/"src/production.rs").write_text(body.replace(old,old+"\n            return result;")+"\n")
        negative = run(["cargo","run","--offline","--locked","--quiet"],wd,env=nenv)
        require((3,1,2,0,1,1) in rows(negative) and (3,1,2,0,2,3) in rows(native),
                "native early-return control missed")
        proof = (ROOT/"specs/verus/fleet_monitor_join_receipts/join.rs").read_text()
        (wd/"join.rs").write_text(proof)
        verified = run([v,"--compile","-o","join","join.rs"],wd,env=venv)
        require("1 verified, 0 errors" in verified,verified)
        executed = run([wd/"join"],wd)
        require(rows(executed) == rows(native),"native and compiled Verus differ")
        change = "if len >= 1 && a != 0 { result = a; }"
        require(proof.count(change)==1,"Verus control drift")
        (wd/"mutant.rs").write_text(proof.replace(change,"if len >= 1 && a != 0 { return (a, 1); }"))
        rejected = run([v,"mutant.rs"],wd,1,env=venv)
        require("postcondition not satisfied" in rejected,rejected)
        tlc = run(["java","-Xmx192m","-jar",jar,"-workers","1","-metadir","good",
                   "-config","Good.cfg","MonitorJoin.tla"],wd)
        observed, expected = rows(native), rows(tlc)
        require(len(observed)==len(set(observed))==len(expected)==len(set(expected))==85
                and set(observed)==set(expected),"terminal results differ")
        rejected = run(["java","-Xmx192m","-jar",jar,"-workers","1","-metadir","early",
                       "-config","Early.cfg","MonitorJoin.tla"],wd,12)
        require("Invariant DrainAll is violated." in rejected,rejected)
        state = re.search(r"\d+ states generated, \d+ distinct states found",tlc)
        require(state is not None,"missing state census")
        print(f"85 exact native Tokio/TLC/Verus receipts; {state[0]}; first-error-return controls rejected.")

if __name__ == "__main__":
    main()
