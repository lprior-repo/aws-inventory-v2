"""Check the same deletion projection in TLC, native Rust, and Verus."""
import argparse
import hashlib
import os
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import shutil
import subprocess
import tempfile

BASE = Path(__file__).resolve().parent
RUNNER = Path("crates/engine/src/inventory/projection/runner.rs")
RUNNER_SHA256 = "c125a2a0115d922bce1a1aa78b2a27da38b316e5f2b6f2e6cc7409e1bfa52f4b"
TLC_SHA256 = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"


def run(args, cwd, *, code=0, expected="", timeout=60, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True, timeout=timeout)
    if result.returncode != code or expected not in result.stdout:
        raise SystemExit(
            f"{args}: exit {result.returncode}, expected {code} and {expected!r}\n"
            f"{result.stdout}\n{result.stderr}"
        )
    return result.stdout


def check_tlc(jar, java, scratch):
    rounds = {
        "good": (0, "28 states generated, 17 distinct states found, 0 states left on queue."),
        "early-finish": (12, "Invariant MissingDeleteNeedsFinish is violated."),
        "early-ack": (12, "Invariant AckNeedsDeleteReceipt is violated."),
        "wrong-tombstone": (12, "Invariant TombstoneBypassesSnapshot is violated."),
        "reach-uncertain": (12, "Invariant NoUncertainDeleteReach is violated."),
        "reach-missing": (12, "Invariant NoMissingAckReach is violated."),
        "reach-tombstone": (12, "Invariant NoTombstoneAckReach is violated."),
    }

    if hashlib.sha256(jar.read_bytes()).hexdigest() != TLC_SHA256:
        raise SystemExit("unexpected TLC jar hash")
    for cfg, (status, expected) in rounds.items():
        run([java, "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
             "-metadir", str(scratch / cfg), "-config", cfg + ".cfg", "ProjectionDelete"],
            scratch, code=status, expected=expected, timeout=30)
        print(f"{cfg}: {status}: {expected}", flush=True)


def check(repo, jar, verus, rustc, java):
    pins.native_pin(rustc)
    env = pins.verus_env(verus)
    source = (repo / RUNNER).read_bytes()
    actual = hashlib.sha256(source).hexdigest()
    if actual != RUNNER_SHA256:
        raise SystemExit(f"{RUNNER}: SHA-256 {actual}; expected {RUNNER_SHA256}. Review source drift before rebinding.")
    start = source.index(b"async fn deliver_entry<")
    end = source.index(b"async fn deliver_incident_edges<", start)
    with tempfile.TemporaryDirectory(prefix="projection-delete-check-") as temporary:
        scratch = Path(temporary)
        shutil.copyfile(pins.__file__, scratch / "pinned_inputs.py")
        for name in ["native.rs", "adapter_verus.rs", "negative.py", "ProjectionDelete.tla"]:
            shutil.copyfile(BASE / name, scratch / name)
        for cfg in BASE.glob("*.cfg"):
            shutil.copyfile(cfg, scratch / cfg.name)
        (scratch / "extracted.inc").write_bytes(source[start:end])
        check_tlc(jar, java, scratch)
        run([rustc, "--edition=2024", "-Dwarnings", "native.rs", "-o", "native"], scratch)
        print(run([str(scratch / "native")], scratch, expected="72 scripted combinations passed"), end="", flush=True)
        print(run([str(verus), "adapter_verus.rs"], scratch, env=env, expected="4 verified, 0 errors"), end="", flush=True)
        print(run([sys.executable, "negative.py", str(verus), rustc], scratch,
                  expected="Verus tombstone-opens: inductive postcondition rejected"), end="", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default=".", type=Path)
    parser.add_argument("--tlc", default=os.getenv("TLC_JAR"), type=Path)
    parser.add_argument("--verus", default=os.getenv("VERUS"), type=Path)
    parser.add_argument("--rustc", default=os.getenv("RUSTC", "rustc"))
    parser.add_argument("--java", default=os.getenv("JAVA", "java"))
    args = parser.parse_args()
    if args.tlc is None or args.verus is None:
        parser.error("set TLC_JAR and VERUS or supply --tlc and --verus")
    rustc = args.rustc if "/" not in args.rustc else str(Path(args.rustc).resolve())
    java = args.java if "/" not in args.java else str(Path(args.java).resolve())
    check(args.repo.resolve(), args.tlc.resolve(), args.verus.resolve(), rustc, java)


if __name__ == "__main__":
    main()
