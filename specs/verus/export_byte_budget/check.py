"""Check the live export byte limit using native Rust, Verus, and Flux."""
from hashlib import sha256
import json
import os
import re
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "crates/inventory-read/src/export/byte_budget.rs"
PINS = {
    "flux": "35e45e83b4e640a3999798e13adc3955fe7fc8b699b2af7653d530442406808e",
    "flux-driver": "1de7e4dbab600ed733d94e754d4149b616e8d8e8602d9e80cedbdda6cdec31c6",
    "fixpoint": "80ed83c138d93fbefa46e0faab3dfa026cae04869b4113d1327771fb0359ade4",
    "z3": "80ee070b8ffc2fa964b0b879250b2110c47f84c1256a1f9ab76fc7cf95e46292",
}


def pin(path, expected):
    if sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"unexpected pinned file: {path}")


def run(args, work, env=None, expected=0):
    result = subprocess.run(args, cwd=work, env=env, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=90, check=False)
    if result.returncode != expected:
        raise RuntimeError(result.stdout)
    return result.stdout


def native(work):
    path = json.dumps(str(SOURCE), ensure_ascii=False)
    (work / "native.rs").write_text(f'#[path = {path}] mod byte_budget;\n' + '''
fn main() {
    let values = [0, 1, 2, 63, 64, 255, 256, 1023, 1024, 1025, 65_536,
                  usize::MAX / 2, usize::MAX - 1, usize::MAX];
    for used in values {
        for incoming in values {
            for limit in values {
                let mathematical = (used as u128 + incoming as u128).min(usize::MAX as u128);
                assert_eq!(byte_budget::chunk_fits(used, incoming, limit), mathematical <= limit as u128);
            }
        }
    }
}
''')
    run(["rustc", "--edition=2024", "--check-cfg=cfg(inventory_verus)", "--check-cfg=cfg(flux)",
         "-Dwarnings", "native.rs", "-o", "native"], work)
    run(["./native"], work)


def main():
    pins.native_pin()
    caller = SOURCE.with_name("writer.rs").read_text()
    if caller.count("!super::byte_budget::chunk_fits(self.bytes.len(), bytes.len(), self.limit)") != 1:
        raise ValueError("actual Writer call moved")
    verus_bin = Path(os.environ["VERUS_BIN"]).resolve()
    pin(verus_bin, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pin(verus_bin.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    venv = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
    sysroot = Path(os.environ["FLUX_SYSROOT"]).resolve()
    pin(sysroot / "sysroot.toml", "637d05aaaebece74bd20e684ed17d51f6e6aefef689af3c9e037f88489b623b4")
    for name, digest in PINS.items():
        pin(sysroot / "bin" / name, digest)
    fenv = dict(os.environ, FLUX_SYSROOT=str(sysroot),
               RUSTUP_HOME=os.environ["FLUX_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="nightly-2026-11-23")
    verus = [str(verus_bin), "--edition=2024", "--crate-type=lib", "--cfg", "inventory_verus"]
    flux = [str(sysroot / "bin/flux"), "--edition=2024", "--crate-type=lib", "-Adead_code"]
    original = pins.verified_bytes(SOURCE, "2b5d4adeeb08245f6a3584e1fc93d870fd6cbefdc4e180fe769ceea34dac589f").decode()
    with TemporaryDirectory(prefix="export-byte-budget-") as tmp:
        work = Path(tmp)
        native(work)
        v = run([*verus, str(SOURCE)], work, venv)
        f = run([*flux, str(SOURCE), "-o", "actual.rlib"], work, fenv)
        if "1 verified, 0 errors" not in v or "1 checked; 0 trusted; 0 ignored" not in f:
            raise RuntimeError(v + f)
        print("2744 native boundary cases; Verus and Flux verified the actual source")
        for name, old, new in (
            ("exact_fit", "saturating_add(incoming) <=", "saturating_add(incoming) <"),
            ("overflow", "saturating_add(incoming)", "wrapping_add(incoming)"),
        ):
            if original.count(old) != 1:
                raise ValueError(f"exact mutation site changed: {name}")
            mutant = work / f"{name}.rs"
            mutant.write_text(original.replace(old, new, 1))
            v = run([*verus, str(mutant)], work, venv, 1)
            f = run([*flux, str(mutant), "-o", "mutant.rlib"], work, fenv, 1)
            if ("postcondition not satisfied" not in v or not re.search(r"\b0 verified, 1 errors\b", v)
                    or "a postcondition cannot be proved" not in f):
                raise RuntimeError(v + f)
            print(f"{name}: both verifiers rejected the mutation")


if __name__ == "__main__":
    main()
