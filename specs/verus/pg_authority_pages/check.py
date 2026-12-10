#!/usr/bin/env python3
"""Check bounded D12 receipts on native PostgreSQL, TLC and compiled Verus."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
REPO = Path(os.environ.get("AUTHORITY_RECEIPT_REPO", HERE.parents[2])).resolve()
ENGINE = REPO / "crates/engine"
JAR = os.environ["TLA2TOOLS_JAR"]
VERUS = Path(os.environ["VERUS_BIN"]).resolve()
VERUS_ENV = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")

def require(ok, diagnosis):
    if not ok:
        raise RuntimeError(diagnosis)

def run(cmd, cwd, expected=0, env=None, seconds=175):
    result = subprocess.run(cmd, cwd=cwd, env=env, timeout=seconds, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    require(result.returncode == expected,
            f"unexpected exit {result.returncode}, expected {expected}\n{result.stdout[-4000:]}")
    return result.stdout

def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()

def lock_ids(path):
    return {(x["name"], x["version"], x.get("source"), x["checksum"])
            for x in tomllib.loads(path.read_text())["package"] if "checksum" in x}

def mkdir(path):
    path.mkdir(parents=True, exist_ok=True)
    return path

def setup(root):
    for record in (HERE / "source.sha256").read_text().splitlines():
        expected, file = record.split()
        require(digest(REPO / file) == expected, f"source drift: {file}")
    require(run(["rustc", "--version"], root).startswith("rustc 1.100.0 "), "native Rust 1.100.0 required")
    (mkdir(root / "crates") / "core").symlink_to(REPO / "crates/core", target_is_directory=True)
    text = (REPO / "Cargo.toml").read_text().partition("[package]")[0]
    text = re.sub(r"^members = .*$", 'members = ["crates/core"]', text, flags=re.M)
    (root / "Cargo.toml").write_text(text + """
[package]
name = "authority-receipt-lab"
version = "0.1.0"
edition = "2024"
[dependencies]
inventory-core.workspace = true
sha2.workspace = true
sqlx.workspace = true
tokio.workspace = true
thiserror.workspace = true
futures-util = "0.3.34"
""")
    shutil.copyfile(REPO / "Cargo.lock", root / "Cargo.lock")
    static = {"main.rs":"src/main.rs", "inventory.rs":"src/inventory.rs",
              "work.rs":"src/inventory/work.rs", "postgres.rs":"src/inventory/postgres.rs", "completion.rs":"src/inventory/postgres/completion.rs"}
    for src, dest in static.items():
        new = root / dest
        mkdir(new.parent)
        shutil.copyfile(HERE / src, new)
    exact = ["src/inventory/work/transitions.rs",
             "src/inventory/postgres/completion/authorities.rs",
             "src/inventory/postgres/completion/success.rs"]
    for file in exact:
        mkdir((root / file).parent)
        shutil.copyfile(ENGINE / file, root / file)
    d = ENGINE / "src/inventory/postgres"
    shared = (d / "schema/shared.rs").read_text()
    tables = ["resources", "sweeps", "resource_scopes", "scope_outcomes", "scope_members", "work_queue"]
    ddl = ["CREATE SCHEMA inventory"]
    for table in tables:
        ddl.append(re.search(r'"(CREATE TABLE inventory\.'+table+r'\(.*)"', shared).group(1))
    (root / "src/ddl.sql").write_text(";\n".join(ddl)+";\n")
    deletion = (d / "completion/deletion.rs").read_text()
    roots = [re.search(r"^const "+name+r": &str = .*;$", deletion, re.M).group(0)
             for name in ("ROOTS", "ROOTS_SMALL")]
    (root / "src/roots.rs").write_text("\n".join(roots)+"\n")

def parse_pg(log):
    out = []
    for line in log.splitlines():
        if not line.startswith("matrix-"):
            continue
        match = re.fullmatch(
            r"matrix-(\d+)\|rank=\[1000, 1001\]\|marker=(\d+),resource_misses=(\d+),"
            r"member_misses=(\d+),roots=(true|false),roots_small=(true|false),complete=(true|false),prefix=(true|false)", line)
        require(match is not None, f"unexpected PostgreSQL receipt: {line}")
        out.append(tuple(("false", "true").index(x) if x in ("false", "true") else int(x)
                         for x in match.groups()))
    return out

def verify(root):
    setup(root)
    rust_env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0")
    rust_env["CARGO_TARGET_DIR"] = str(Path(os.environ.get("AUTHORITY_RECEIPT_TARGET_DIR", root / "target")).resolve())
    cargo = ["cargo", "build", "--locked", "--offline"]
    run(["cargo", "metadata", "--offline", "--format-version", "1"], root, env=rust_env)
    selected = lock_ids(root / "Cargo.lock")
    require(bool(selected) and selected <= lock_ids(REPO / "Cargo.lock"), "fixture dependency drift")
    run(cargo, root, env=rust_env, seconds=235)
    binpath = str(Path(rust_env["CARGO_TARGET_DIR"]) / "debug/authority-receipt-lab")
    pg_cmd = ["bash", str(HERE / "fixture.sh"), binpath]
    native = run(pg_cmd, root, seconds=55)
    require("postgres|180007|on|on|true" in native and "server stopped" in native, "PostgreSQL provenance or cleanup failed")
    print("\n".join(line for line in native.splitlines() if line.startswith(("both-complete|", "unrelated-partial|"))))
    source = root / "src/inventory/postgres/completion/authorities.rs"
    exact = source.read_text()
    complete = "inventory_complete_authorities.complete AND EXCLUDED.complete"
    prefix = "inventory_complete_authorities.prefix AND EXCLUDED.prefix"
    require(exact.count(complete) == exact.count(prefix) == 1, "native mutation site drift")
    try:
        source.write_text(exact.replace(complete,"EXCLUDED.complete").replace(prefix,"EXCLUDED.prefix"))
        run(cargo, root, env=rust_env)
        negative = run(pg_cmd, root, expected=101, seconds=55)
        require("assertion `left == right` failed: matrix-14" in negative
                and "left: (0, 2, 2, true, true, true, true)" in negative
                and "server stopped" in negative, "native overwrite failed for the wrong reason")
    finally:
        source.write_text(exact)

    require(digest(JAR)=="28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b","TLC digest mismatch")
    require(digest(VERUS)=="e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8","Verus digest mismatch")
    require(digest(VERUS.with_name("rust_verify"))=="b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900","rust_verify digest mismatch")
    for f in ("PageAuthority.tla", "PageAuthority.cfg", "PageAuthority_mut.cfg", "authority.rs"):
        shutil.copyfile(HERE / f, root / f)
    tlc = ["java","-Xmx192m","-cp",JAR,"tlc2.TLC","-workers","1"]
    t = run(tlc + ["-metadir","positive","-config","PageAuthority.cfg","PageAuthority"], root)
    fault = run(tlc + ["-metadir","negative","-config","PageAuthority_mut.cfg","PageAuthority"], root, expected=12)
    require("192 states generated, 160 distinct states found, 0 states left on queue" in t
            and "Invariant Exact is violated" in fault, "unexpected TLC receipt or mutant")
    checked = run([str(VERUS), "--compile", "authority.rs", "-o", "receipt"], root, env=VERUS_ENV)
    require("1 verified, 0 errors" in checked, "unexpected Verus proof")
    verus = [tuple(map(int,x.split(","))) for x in run([str(root / "receipt")], root).splitlines()]
    a = (root / "authority.rs").read_text()
    require(a.count("let complete=if a && b")==1,"Verus mutation site drift")
    (root / "authority_mut.rs").write_text(a.replace("let complete=if a && b", "let complete=if b"))
    mutant = run([str(VERUS),"authority_mut.rs"], root, expected=1, env=VERUS_ENV)
    require("postcondition not satisfied" in mutant and "0 verified, 1 errors" in mutant,"wrong Verus mutant")
    model = [tuple(map(int,re.findall(r"\d+",line))) for line in t.splitlines() if line.startswith("<<")]
    runtime = parse_pg(native)
    require(len(runtime)==len(model)==len(verus)==32 and set(runtime)==set(model)==set(verus)
            and len(set(runtime))==32, "native, TLC and compiled Verus receipts differ")
    print(f"{len(selected)} exact locked identities; 32 native/TLC/Verus receipts, 160 distinct states, three overwrite controls")

if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="pg-authority-receipts-") as d:
        verify(Path(d))
