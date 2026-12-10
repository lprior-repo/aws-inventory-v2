import hashlib
import itertools
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "crates/sweep/src/execution/draining.rs"
EXACT = "3f102dd7063c5c84ba4523c6a61bc10a14fc2b1a7604872c7b91249f1459aa16"
ROWS = set(itertools.product(range(3), range(2), (0, 7)))
JAR_SHA = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
VERUS_SHA = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8"
VERIFY_SHA = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900"


def require(condition, info):
    if not condition:
        raise SystemExit(info)


def verify_file(path, digest):
    require(path.is_file(), f"missing {path}")
    require(hashlib.file_digest(path.open("rb"), "sha256").hexdigest() == digest,
            f"SHA-256 mismatch: {path}")


def run(path, args, *, control=None, env=None):
    receipt = subprocess.run(args, cwd=path, env=env, text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             timeout=60, check=False)
    if control is None:
        require(receipt.returncode == 0, receipt.stdout)
    else:
        require(receipt.returncode != 0 and control in receipt.stdout, receipt.stdout)
    return receipt.stdout


def parse(raw):
    keys = {}
    for line in raw:
        fields = tuple(map(int, line))
        require(len(fields) == 5, f"bad receipt {fields}")
        require(fields[:3] not in keys, f"duplicate receipt {fields}")
        keys[fields[:3]] = fields[3:]
    require(set(keys) == ROWS, f"receipt coverage: {set(keys) ^ ROWS}")
    return keys


def replace_guard(path):
    content = path.read_text()
    guard = "if !"
    require(content.count(guard) == 1, f"ambiguous guard: {path.name}")
    path.write_text(content.replace(guard, "if false && !"))


def check():
    jar = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    verus = Path(os.environ["VERUS_BIN"]).resolve()
    verify_file(jar, JAR_SHA)
    verify_file(verus, VERUS_SHA)
    verify_file(verus.with_name("rust_verify"), VERIFY_SHA)
    verus_env = os.environ.copy()
    verus_env["RUSTUP_HOME"] = str(Path(os.environ["VERUS_RUSTUP_HOME"]).resolve())
    verus_env.pop("RUSTUP_TOOLCHAIN", None)
    exact = re.search(rb"(?m)^fn record_pending\(\n[\s\S]+?^}\n", SOURCE.read_bytes())
    require(exact is not None and hashlib.sha256(exact[0]).hexdigest() == EXACT,
            "production record_pending changed; review the mapping before updating pins")
    with tempfile.TemporaryDirectory(prefix="sweep-pending-report-") as tmp:
        path = Path(tmp)
        for name in ("SweepPendingReport.tla", "Positive.cfg", "ForgivePending.cfg",
                     "native.rs", "bridge.rs"):
            shutil.copyfile(HERE / name, path / name)
        extracted = path / "record_pending.rs"
        extracted.write_bytes(exact[0])
        rustc = ["rustc", "--edition", "2024", "-D", "warnings", "native.rs", "-o", "native"]
        require(run(path, ["rustc", "--version"]).startswith("rustc 1.100.0 "),
                "native Rust 1.100.0 is required")
        run(path, rustc)
        native = parse(line.split() for line in run(path, ["./native"]).splitlines())
        tlc = ["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1", "-config"]
        output = run(path, tlc + ["Positive.cfg", "SweepPendingReport.tla"])
        topology = ("36 states generated, 24 distinct states found", "No error has been found")
        require(all(text in output for text in topology), output)
        receipts = re.findall(
            r'^<<"SWEEP_PENDING", <<(\d+), (\d+), (\d+)>>, <<(\d+), (\d+)>>>>$',
            output, re.M)
        modeled = parse(receipts)
        build = [str(verus), "--compile", "bridge.rs", "-o", "checked"]
        proof = run(path, build, env=verus_env)
        require("2 verified, 0 errors" in proof, proof)
        checked = parse(line.split() for line in run(path, ["./checked"]).splitlines())
        require(native == modeled == checked, "Rust, TLC and Verus receipts differ")
        run(path, tlc + ["ForgivePending.cfg", "SweepPendingReport.tla"],
            control="Invariant Reportability is violated")
        replace_guard(extracted)
        run(path, rustc)
        changed = parse(line.split() for line in run(path, ["./native"]).splitlines())
        diffs = {key for key in ROWS if changed[key] != native[key]}
        require(diffs == {key for key in ROWS if key[0] != 0 and key[1] == 0},
                f"wrong native mutation deltas: {diffs}")
        replace_guard(path / "bridge.rs")
        run(path, build, control="postcondition not satisfied", env=verus_env)
        print("12 exact native, TLC and compiled Verus receipts match; 36 generated / 24 distinct.")
        print("ForgivePending rejected by TLC, four Rust receipt deltas and the Verus postcondition.")


if __name__ == "__main__":
    check()
