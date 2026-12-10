#!/usr/bin/env python3
"""Bind rebuild resource fetch/project receipts across Rust, TLC and Verus."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "crates/engine/src/inventory/projection/runner/rebuild.rs"
CALLER = SOURCE.parent.with_suffix(".rs")
SOURCE_SHA = "434f36f6ff9b214520770000dacac4756bd24abe2dee34f8b99d6854bad2c3f4"
CALLER_SHA = "c125a2a0115d922bce1a1aa78b2a27da38b316e5f2b6f2e6cc7409e1bfa52f4b"
FAULTS = ("skip-probe", "project-probe", "swallow-error")
TLC = re.compile(r'^<<"REBUILD_PROBE", (\d+), (\d+), (\d+), (\d+), (\d+), (\d+), (\d+)>>$', re.M)


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def pinned(path, digest):
    require(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"drift: {path}")


def run(args, cwd, wanted=0, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=100)
    require(result.returncode == wanted, f"{args[0]} wanted {wanted}, exit {result.returncode}:\n{result.stdout}")
    return result.stdout


def rows(text, expected=None):
    parts = text.splitlines()
    require(all(re.fullmatch(r"\d+(?:,\d+){7}", row) for row in parts), text)
    rows = set(parts)
    require(len(rows) == len(parts), f"duplicate receipts: {text}")
    require(expected is None or len(rows) == expected, f"expected {expected} receipts: {text}")
    return rows


def lock_entries(path):
    return {(p["name"],p["version"],p["source"],p["checksum"])
            for p in tomllib.loads(path.read_text())["package"] if "checksum" in p}


def replace_once(text, a, b):
    require(text.count(a) == 1, f"mutation site drift: {a}")
    return text.replace(a,b,1)


def main():
    pinned(SOURCE,SOURCE_SHA)
    pinned(CALLER,CALLER_SHA)
    jar = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    verus = Path(os.environ["VERUS_BIN"]).resolve()
    pinned(jar,"28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    pinned(verus,"e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pinned(verus.with_name("rust_verify"),"b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    ext=SOURCE.read_text().split("async fn rebuild_resources",1)[1].split("\nasync fn project_resources",1)[0]
    exact="async fn rebuild_resources"+ext
    require(re.findall(r"const MAX_REBUILD_PAGES: usize = ([\d_]+);", CALLER.read_text()) == ["10_000"],"budget drift")
    verifier_env=dict(os.environ,RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],RUSTUP_TOOLCHAIN="1.100.1")
    native_env=dict(os.environ,CARGO_INCREMENTAL="0",CARGO_BUILD_JOBS="1",CARGO_PROFILE_DEV_DEBUG="0")
    with tempfile.TemporaryDirectory(prefix="rebuild-probe-") as place:
        wd=Path(place)
        shutil.copyfile(HERE/"RebuildProbeReceipt.tla",wd/"RebuildProbeReceipt.tla")
        for cfg in ("good",*FAULTS):
            shutil.copyfile(HERE/f"{cfg}.cfg",wd/f"{cfg}.cfg")
            log=run(["java","-Xmx192m","-cp",str(jar),"tlc2.TLC","-workers","1","-metadir","states-"+cfg,
                     "-config",cfg+".cfg","RebuildProbeReceipt.tla"],wd,0 if cfg=="good" else 12)
            if cfg=="good":
                count=re.search(r"(\d+) states generated, (\d+) distinct states found, 0 states left on queue",log)
                require(count and "No error has been found" in log,log)
                model=rows("\n".join("2,"+",".join(row) for row in TLC.findall(log)),11)
                print("TLC:",count.group(0))
            else:
                require("Invariant ExactDecision is violated." in log,log)
                print("TLC rejected",cfg)
        project=wd/"native"
        src=project/"src"
        src.mkdir(parents=True)
        (project/"Cargo.toml").write_text('[package]\nname="rebuild-probe-fixture"\nversion="0.1.0"\nedition="2024"\n[dependencies]\nfutures-util="=0.3.34"\n')
        shutil.copyfile(ROOT/"Cargo.lock",project/"Cargo.lock")
        shutil.copyfile(HERE/"native.rs",src/"main.rs")
        run(["cargo","update","--offline","--workspace"],project,env=native_env)
        deps=lock_entries(project/"Cargo.lock")
        require(deps and deps <= lock_entries(ROOT/"Cargo.lock"),"native lock drift")
        require(run(["rustc","--version"],project,env=native_env).startswith("rustc 1.100.0 "),"native version drift")
        print("Native lock identities:",len(deps))
        def native(budget,body):
            (src/"budget.rs").write_text(f"const MAX_REBUILD_PAGES: usize = {budget};\n")
            (src/"exact.rs").write_text(body)
            return rows(run(["cargo","run","--quiet","--offline","--locked"],project,env=native_env))
        bounded=native(2,exact)
        production=native(10_000,exact)
        require(bounded==model,"native/TLC receipt mismatch")
        require(len(production)==7,"production receipt count")
        mutant=replace_once(exact,"Ok(snapshot.resources(after, 1).await?.is_empty())","let _ = (snapshot, after); Ok(true)")
        native_bad=native(2,mutant)
        require(model-native_bad == {r for r in model if r.startswith("2,2,")} and len(native_bad-model)==3,
                "skip-probe must disagree on the three bounded probe cases only")
        print("Native rejects skip-probe: three receipt mismatches")
        v=run([str(verus),"--compile","-o",str(wd/"observed"),str(HERE/"decision.rs")],wd,env=verifier_env)
        require(re.search(r"verification results:: [1-9]\d* verified, 0 errors",v),v)
        require(rows(run([str(wd/"observed")],wd),18)==bounded|production,"native/Verus receipt mismatch")
        bad=replace_once((HERE/"decision.rs").read_text(),"(calls,1,attempts,rows,kind)","(calls,1,attempts,rows,if kind == 2 {0} else {kind})")
        (wd/"bad.rs").write_text(bad)
        v=run([str(verus),str(wd/"bad.rs")],wd,1,verifier_env)
        require("postcondition not satisfied" in v,v)
        print("Verus rejects swallow-error: exact receipt postcondition")
        for row in sorted(production):
            print(row)
        print("11 exact Rust/TLC/Verus receipts; seven production-budget Rust/Verus receipts")


if __name__=="__main__":
    main()
