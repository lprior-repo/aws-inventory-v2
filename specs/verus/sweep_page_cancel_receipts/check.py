"""Bounded per-page cancellation response bridge; no backend calls."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else HERE.parents[2]
def need(ok, message):
    if not ok:
        raise SystemExit(message)

def run(args, cwd, status=0, env=None):
    p = subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=60, env=env)
    output = p.stdout + p.stderr
    need(p.returncode == status, f"{args}: expected {status}, got {p.returncode}\n{output}")
    return output

def rows(out):
    records = re.findall(r"^<<(\d), (\d), (\d)>>$", out, re.M)
    return [tuple(map(int, record)) for record in records]

source = (ROOT / "crates/sweep/src/execution/page/settlement.rs").read_text()
arm = re.search(r"^        SweepError::Api\(inventory_engine::limiter::ApiError::Cancelled\) => \{.*?^        }$", source, re.S | re.M)
release = re.search(r"^async fn release\(.*?^}", source, re.S | re.M)
need(arm is not None and release is not None, "production classifier extraction drift")
projection = arm[0] + "\n" + release[0] + "\n"
need(hashlib.sha256(projection.encode()).hexdigest() == "867989f2252e64343f7f4ac0e519c3fb43188de54c7c70d21cb5372e1dc0e7bf", "production classifier projection drift")
template = (HERE / "native.rs.in").read_text()
native = template.replace("@RELEASE@", release[0]).replace("@CANCEL@", arm[0])
pinned = [
    (Path(os.environ["TLA2TOOLS_JAR"]).resolve(), "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"),
    (Path(os.environ["VERUS_BIN"]).resolve(), "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8"),
]
pinned.append((pinned[1][0].with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900"))
for path, digest in pinned:
    need(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"tool digest drift: {path}")
jar, verifier = [pair[0] for pair in pinned[:2]]
venv = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
with tempfile.TemporaryDirectory(prefix="page-cancel-receipt-") as tmp:
    wd = Path(tmp)
    for filename in ("PageCancelReceipt.tla", "Good.cfg", "DropHard.cfg", "RequeueStale.cfg", "proof.rs"):
        (wd / filename).write_bytes((HERE / filename).read_bytes())
    def measure_rust(body):
        (wd / "native.rs").write_text(body)
        run(["rustc", "--edition=2024", "native.rs", "-o", "native"], wd)
        return rows(run([wd / "native"], wd))
    observed = measure_rust(native)
    need(native.count("release(store, lease).await?;") == 1, "negative source drift")
    mutated = measure_rust(native.replace("release(store, lease).await?;", "let _ = release(store, lease).await;"))
    need(mutated == [(0,1,1),(1,1,0),(2,1,0),(3,1,0)] and observed != mutated, "native hard-error control missed")
    good = run(["java","-Xmx192m","-jar",jar,"-workers","1","-metadir","good","-config","Good.cfg","PageCancelReceipt.tla"], wd)
    expected = rows(good)
    need(len(expected) == len(set(expected)) == len(observed) == len(set(observed)) == 4
         and set(expected) == set(observed), "native and TLC differ")
    for cfg in ("DropHard", "RequeueStale"):
        negative = run(["java","-Xmx192m","-jar",jar,"-workers","1","-metadir",cfg,"-config",cfg+".cfg","PageCancelReceipt.tla"], wd, 12)
        need("Invariant Receipt is violated." in negative, negative)
    verified = run([verifier, "--compile", "-o", "proof", "proof.rs"], wd, env=venv)
    need("1 verified, 0 errors" in verified and rows(run([wd / "proof"], wd)) == observed, "compiled Verus differs")
    for before, after in (("_ => (reply, false)", "_ => (1, false)"), ("1 => (1, false)", "1 => (1, true)")):
        proof = (wd / "proof.rs").read_text()
        need(proof.count(before) == 1, "Verus control drift")
        (wd / "negative.rs").write_text(proof.replace(before, after))
        text = run([verifier, "negative.rs"], wd, 1, env=venv)
        need("postcondition not satisfied" in text, text)
    census = re.search(r"\d+ states generated, \d+ distinct states found", good)
    need(census is not None, "missing TLC state census")
    print(f"{census[0]}; four matching native/TLC/compiled Verus receipts {observed}; hard-error and stale-requeue controls rejected")
