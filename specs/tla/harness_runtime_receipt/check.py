"""Verify finite command receipts from actual native subprocesses, TLC, and Verus."""

from hashlib import sha256
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODEL = "HarnessRuntimeReceipt"
CASES = {"ExitZero", "ExitNonzero", "TimeoutRelease", "SpawnIo", "WaitIo", "KillIo"}
NATIVE_CASES = CASES - {"WaitIo", "KillIo"}
RUNTIME = "crates/harness/src/postgres/runtime.rs"

FIXTURE = """[package]
name = "runtime-receipt"
version = "0.0.0"
edition = "2024"
[dependencies]
tokio = { version = "=1.54.1", features = ["rt", "macros", "process", "time"] }
[profile.dev]
debug = 0
incremental = false
"""


def require(test, description):
    if not test:
        raise SystemExit(description)


def file_with_digest(path, expected):
    require(sha256(path.read_bytes()).hexdigest() == expected, f"SHA-256 mismatch: {path}")
    return path


def run(args, cwd, env=None, status=0):
    completed = subprocess.run(args, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, check=False, timeout=90)
    require(completed.returncode == status, f"{args[0]} returned {completed.returncode}\n{completed.stdout}")
    return completed.stdout


def package_ids(lock):
    packages = tomllib.loads(lock.read_text())["package"]
    return {(p["name"], p["version"], p["source"], p.get("checksum")) for p in packages
            if "source" in p}


def rows(entries, cases):
    mapped = {entry[0]: entry[1:] for entry in entries}
    require(len(mapped) == len(entries) and mapped.keys() == cases, f"unexpected receipt set: {entries}")
    return mapped


def native_fixture(work):
    source = file_with_digest(ROOT / RUNTIME,
                             "61ae020aa17249de5d86d42191b3f9fdbf703c0bc50f32024d39eb8ec6d2ea2d")
    (work / "src").mkdir()
    shutil.copyfile(source, work / "src/runtime.rs")
    shutil.copyfile(HERE / "native.rs.in", work / "src/main.rs")
    (work / "Cargo.toml").write_text(FIXTURE)
    shutil.copyfile(ROOT / "Cargo.lock", work / "Cargo.lock")
    env = dict(os.environ, RUSTUP_TOOLCHAIN="1.100.0", CARGO_BUILD_JOBS="1", CARGO_INCREMENTAL="0")
    require(run(["rustc", "--version"], work, env).startswith("rustc 1.100.0 "), "wrong native Rust")
    run(["cargo", "metadata", "--offline", "--format-version", "1"], work, env)
    selected = package_ids(work / "Cargo.lock")
    require(selected and selected <= package_ids(ROOT / "Cargo.lock"), "fixture dependencies differ")
    result = run(["cargo", "run", "--offline", "--locked", "--quiet"], work, env)
    observed = rows([tuple(line.split("\t")) for line in result.splitlines() if "\t" in line], NATIVE_CASES)
    body = source.read_text()
    original = '''return Err(HarnessError::invalid(
                "container runtime exceeded its deadline",
            ));'''
    require(body.count(original) == 1, "native mutation anchor changed")
    (work / "src/runtime.rs").write_text(body.replace(original, "return Ok(());"))
    negative = run(["cargo", "run", "--offline", "--locked", "--quiet"], work, env, status=1)
    require("expected Deadline for TimeoutRelease, observed Ok" in negative, negative)
    print(f"{len(observed)} real native child result receipts, {len(selected)} exact locked dependencies; false timeout success rejected")
    return observed


def tlc_receipts(work, jar):
    for source in HERE.iterdir():
        if source.suffix in {".tla", ".cfg"}:
            shutil.copyfile(source, work / source.name)

    def check(config, result):
        return run(["java", "-Xmx192m", "-jar", jar, "-workers", "1", "-metadir",
                    "states-" + config, "-config", config + ".cfg", MODEL + ".tla"], work,
                   status=result)

    result = check(MODEL, 0)
    require("26 states generated, 20 distinct states found, 0 states left on queue" in result, result)
    entries = re.findall(r'<<"RUNTIME_RECEIPT", "(\w+)", "(\w+)", (TRUE|FALSE)>>', result)
    model = rows([tuple((name, outcome, reaped.lower())) for name, outcome, reaped in entries], CASES)
    negative = check(MODEL + "SkipReap", 12)
    require("Invariant DeadlineAfterReap is violated." in negative and "16 distinct states found" in negative,
            negative)
    return model


def verus_receipts(work, tool):
    source = ROOT / "specs/verus/harness_runtime_receipt/receipt.rs"
    env = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
    shutil.copyfile(source, work / "receipt.rs")
    result = run([tool, "--compile", "receipt.rs", "-o", "verus-receipts"], work, env)
    require("1 verified, 0 errors" in result, result)
    observed = run(["./verus-receipts"], work).splitlines()
    raw = source.read_text()
    original = "Cause::TimeoutRelease => Receipt { report: Report::Deadline, reaped: true },"
    require(raw.count(original) == 1, "Verus mutation anchor changed")
    (work / "mutant.rs").write_text(raw.replace(original, original.replace("true", "false")))
    negative = run([tool, "mutant.rs"], work, env, status=1)
    require("postcondition not satisfied" in negative and "0 verified, 1 errors" in negative, negative)
    return rows([tuple(line.split("\t")) for line in observed], CASES)


def main():
    jar = file_with_digest(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),
                          "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    verus = file_with_digest(Path(os.environ["VERUS_BIN"]).resolve(),
                            "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    file_with_digest(verus.with_name("rust_verify"),
                     "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    with tempfile.TemporaryDirectory(prefix="harness-runtime-receipts-") as directory:
        work = Path(directory)
        model = tlc_receipts(work, jar)
        proof = verus_receipts(work, verus)
        require(model == proof, f"TLC and Verus disagree: {model}, {proof}")
        native = native_fixture(work)
        require(all(model[name][:1] == receipt for name, receipt in native.items()),
                f"TLC and native result projections disagree: {model}, {native}")
        print("6 TLC/Verus receipts, 4 native result projections, three negative controls passed")


if __name__ == "__main__":
    main()
