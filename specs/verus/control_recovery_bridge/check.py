"""Check the exact production controller recovery predicate and its TLC receipts."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "crates/control/src/store/recovery.rs"
CALLER = SOURCE.with_name("lease.rs")
PINS = {
    "TLA2TOOLS_JAR": "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
    "VERUS_BIN": "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
}


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def run(args, cwd, expected=0, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120, check=False)
    require(result.returncode == expected, f"{args[0]} exited {result.returncode}:\n{result.stdout}")
    return result.stdout


def decode(output, pattern):
    rows = [tuple(row) for row in re.findall(pattern, output, re.M)]
    require(len(rows) == len(set(row[:3] for row in rows)) == 200,
            f"Expected 200 unique recovery inputs; found {len(rows)} rows")
    return {row[:3]: row[3:] for row in rows}


def driver(path):
    return f"#[path = {json.dumps(str(path), ensure_ascii=False)}]\nmod recovery;\n"


def native(cwd, path, boundary=False):
    source = cwd / "native.rs"
    axes = '''for cancelled in [false, true] {
        for attempt in [i16::MIN, -1, 0, 1, 254, 255, 256, i16::MAX] {
            for budget in [0, 1, 2, 254, 255] {
                let actual = outcome(recovery::classify_recovery(cancelled, attempt, budget));
                let expected = match (cancelled, i32::from(attempt) - i32::from(budget) >= 0) {
                    (true, _) => "cancelled",
                    (false, true) => "failed",
                    (false, false) => "queued",
                };
                assert_eq!(actual, expected);
            }
        }
    }'''
    source.write_text(driver(path) + '''
fn outcome(value: recovery::RecoveryDecision) -> &'static str {
    match value {
        recovery::RecoveryDecision::Cancelled => "cancelled",
        recovery::RecoveryDecision::Exhausted => "failed",
        recovery::RecoveryDecision::Requeue => "queued",
    }
}
fn main() {
''' + (axes if boundary else "") + '''
    for cancelled in [false, true] {
        for attempt in 1..=10 {
            for budget in 1..=10 {
                let decision = recovery::classify_recovery(cancelled, attempt, budget);
                let (event, code) = recovery::recovery_receipt(&decision);
                let state = outcome(decision);
                println!("{},{attempt},{budget},{state},{event},{code}", if cancelled {"TRUE"} else {"FALSE"});
            }
        }
    }
}
''')
    run(["rustc", "--edition=2024", "--check-cfg=cfg(inventory_verus)",
         "--check-cfg=cfg(flux)", "-Dwarnings", str(source), "-o", "native"], cwd)
    return decode(run([str(cwd / "native")], cwd),
                  r"^(TRUE|FALSE),(\d+),(\d+),(\w+),(\w+),(\w+)$")


def verify(cwd, path, succeeds, proof, flux):
    source = cwd / "prove.rs"
    source.write_text(driver(path) + "fn main() {}\n")
    verus, venv = proof
    result = run([verus, "--edition=2024", "--cfg", "inventory_verus", str(source)],
                 cwd, 0 if succeeds else 1, venv)
    require("1 verified, 0 errors" in result if succeeds
            else "postcondition not satisfied" in result and "0 verified, 1 errors" in result, result)
    executable, fenv = flux
    result = run([executable, "--edition=2024", "-Adead_code", str(source), "-o", "flux-proof"],
                 cwd, 0 if succeeds else 1, fenv)
    require(re.search(r"\b[1-9]\d* checked; 0 trusted; 0 ignored", result) if succeeds
            else "refinement type error" in result and "a postcondition cannot be proved" in result, result)


def main():
    pins.native_pin()
    caller = CALLER.read_text()
    require(caller.count("classify_recovery(cancelled, attempt, self.options.spec().max_attempts)") == 1,
            "production recovery call moved")
    require(caller.count("recovery_receipt(&decision)") == 1, "production receipt call moved")
    required = {name: str(Path(os.environ[name]).resolve()) for name in PINS}
    for name, digest in PINS.items():
        require(hashlib.sha256(Path(required[name]).read_bytes()).hexdigest() == digest,
                f"unexpected {name}")
    require(hashlib.sha256(Path(required["VERUS_BIN"]).with_name("rust_verify").read_bytes()).hexdigest() ==
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900", "unexpected rust_verify")
    venv = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
    sysroot = Path(os.environ["FLUX_SYSROOT"]).resolve()
    require(hashlib.sha256((sysroot / "sysroot.toml").read_bytes()).hexdigest() ==
            "637d05aaaebece74bd20e684ed17d51f6e6aefef689af3c9e037f88489b623b4", "unexpected Flux sysroot")
    flux_pins = {
        "flux": "35e45e83b4e640a3999798e13adc3955fe7fc8b699b2af7653d530442406808e",
        "flux-driver": "1de7e4dbab600ed733d94e754d4149b616e8d8e8602d9e80cedbdda6cdec31c6",
        "fixpoint": "80ed83c138d93fbefa46e0faab3dfa026cae04869b4113d1327771fb0359ade4",
        "z3": "80ee070b8ffc2fa964b0b879250b2110c47f84c1256a1f9ab76fc7cf95e46292",
    }
    for name, digest in flux_pins.items():
        require(hashlib.sha256((sysroot / "bin" / name).read_bytes()).hexdigest() == digest,
                f"unexpected pinned Flux tool: {name}")
    fenv = dict(os.environ, FLUX_SYSROOT=str(sysroot),
               RUSTUP_HOME=os.environ["FLUX_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="nightly-2026-11-23")
    proof, flux = (required["VERUS_BIN"], venv), (str(sysroot / "bin/flux"), fenv)
    original = pins.verified_bytes(SOURCE, "22f6075d100f9cbf087949e1c7cb7a011bc73d87d8b3a7f28282cd54a13f8bcc").decode()
    with tempfile.TemporaryDirectory(prefix="control-recovery-") as tmp:
        cwd = Path(tmp)
        shutil.copy(ROOT / "specs/tla/control_job_lifecycle/ControlJobLifecycle.tla", cwd)
        shutil.copy(HERE / "RecoveryBridge.tla", cwd)
        (cwd / "RecoveryBridge.cfg").write_text("INIT Init\nNEXT Next\nCHECK_DEADLOCK FALSE\n")
        tlc = run(["java", "-Xmx192m", "-cp", required["TLA2TOOLS_JAR"], "tlc2.TLC",
                   "-workers", "1", "-config", "RecoveryBridge.cfg", "RecoveryBridge.tla"], cwd)
        require("Model checking completed. No error has been found." in tlc
                and "2 states generated, 2 distinct states found, 0 states left on queue." in tlc, tlc)
        expected = decode(tlc, r'^<<\s*"recovery",\s*(TRUE|FALSE),\s*(\d+),\s*(\d+),\s*"(\w+)",\s*"(\w+)",\s*"(\w+)"\s*>>$')
        require(native(cwd, SOURCE, boundary=True) == expected, "Rust and TLC recovery tables differ")
        verify(cwd, SOURCE, True, proof, flux)
        print("200 exact Rust/TLC receipts; 80 native boundary checks; Verus and Flux passed")
        controls = (
            ("strict boundary", "else if attempt >= budget as i16 {",
             "else if attempt > budget as i16 {", ("FALSE", "2", "2")),
            ("equality only", "else if attempt >= budget as i16 {",
             "else if attempt == budget as i16 {", ("FALSE", "2", "1")),
            ("exhaustion beats cancellation", "    if cancelled {",
             "    if cancelled && attempt < budget as i16 {", ("TRUE", "2", "2")),
        )
        for i, (name, old, new, witness) in enumerate(controls):
            require(original.count(old) == 1, f"Cannot apply control: {name}")
            mutant = cwd / f"mutant_{i}.rs"
            mutant.write_text(original.replace(old, new, 1))
            actual = native(cwd, mutant)
            require(actual.keys() == expected.keys() and actual[witness] != expected[witness],
                    f"Missed mismatch for {name} at {witness}")
            verify(cwd, mutant, False, proof, flux)
            print(f"Rejected {name}: {witness} (native/TLC, Verus, Flux)")


if __name__ == "__main__":
    main()
