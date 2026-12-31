"""Run with Python 3; the production source tree is optional argument 1."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else HERE.parents[2]

def require(ok, message):
    if not ok:
        raise SystemExit(message)

def pin(path, sha):
    require(hashlib.sha256(path.read_bytes()).hexdigest() == sha, f"drift: {path}")
    return path

def run(args, cwd, *, want=0, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, timeout=65)
    text = result.stdout + result.stderr
    require(result.returncode == want, f"{args}: exit {result.returncode}\n{text}")
    return text

def changed(source, old, new):
    require(source.count(old) == 1, f"unexpected mutation location: {old}")
    return source.replace(old, new, 1)

def rows(text):
    lines = text.splitlines()
    require(len(lines) == len(set(lines)) == 9, text)
    return set(lines)

source = pin(ROOT / "crates/harness/src/head_to_head.rs",
             "5311efac24cc9d55790e5e40840aa54793ddf4f1d1eeb9672c0114d1f5c95397").read_text()
pin(ROOT / "crates/harness/src/lib.rs",
    "c1f85fbea087b2af0e8d88eaddc3440cfc9acf17a9303d21e7f86e33746d4c16")
jar = pin(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),
          "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
verus = pin(Path(os.environ["VERUS_BIN"]).resolve(),
            "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
pin(verus.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
env = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
with tempfile.TemporaryDirectory(prefix="harness-finish-") as directory:
    cwd = Path(directory)
    require(run(["rustc", "--version"], cwd).startswith("rustc 1.100.0 "), "unexpected rustc")
    for name in ("FinishReceipt.tla", "normal.cfg", "dropped.cfg", "native.rs", "verifier.rs"):
        shutil.copyfile(HERE / name, cwd / name)
    java = ["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1"]
    positive = run(java + ["-metadir", "normal", "-config", "normal.cfg", "FinishReceipt"], cwd)
    require("27 states generated, 18 distinct states found" in positive, positive)
    tuples = re.findall(r'<<\s*"finish-receipt",\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)"\s*>>', positive)
    model = {"|".join(row) for row in tuples}
    require(len(tuples) == len(model) == 9, positive)
    negative = run(java + ["-metadir", "dropped", "-config", "dropped.cfg", "FinishReceipt"], cwd, want=12)
    require("Invariant Exact is violated" in negative, negative)
    body = source[source.index("fn finish_result<T>"):source.index("\nfn schedule<T>")]
    (cwd / "finish_result.rs").write_text(body)
    run(["rustc", "--edition=2024", "-Dwarnings", "native.rs", "-o", "native"], cwd)
    require(rows(run([str(cwd / "native")], cwd)) == model, "native/TLC discrepancy")
    mutant = changed(body, '''(Err(error), Err(cleanup)) => Err(HarnessError::invalid(format!(
            "{error}; cleanup failed: {cleanup}",
        ))),''', "(Err(error), Err(_)) => Err(error),")
    (cwd / "finish_result.rs").write_text(mutant)
    run(["rustc", "--edition=2024", "-Dwarnings", "native.rs", "-o", "native"], cwd)
    mutated = rows(run([str(cwd / "native")], cwd))
    require(len(mutated - model) == 4 and "io|io|io|operation" in mutated, mutated)
    output = run([str(verus), "--compile", "-o", "verified", "verifier.rs"], cwd, env=env)
    require(re.search(r"verification results:: [1-9]\d* verified, 0 errors", output), output)
    require(rows(run([str(cwd / "verified")], cwd)) == model, "compiled Verus/TLC discrepancy")
    (cwd / "mutant.rs").write_text(changed((HERE / "verifier.rs").read_text(), "(1, 3)\n", "(result, 1)\n"))
    failed = run([str(verus), "mutant.rs"], cwd, want=1, env=env)
    require("postcondition not satisfied" in failed and re.search(r"\b\d+ verified, 1 errors\b", failed), failed)
    print("9 exact result-kind/display receipts: native, TLC (27 states / 18 distinct), compiled Verus.")
    print("Dropped cleanup error rejected by all three independent checks.")
