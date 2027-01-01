"""Run pinned Flux on the production fleet lease predicate and its equality mutant."""
from hashlib import sha256
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import subprocess
from tempfile import TemporaryDirectory

SOURCE = Path(__file__).resolve().parents[3] / (
    "crates/engine/src/inventory/postgres/fleet/lease_expiry.rs"
)
MANIFEST_SHA = "637d05aaaebece74bd20e684ed17d51f6e6aefef689af3c9e037f88489b623b4"
PINS = {
    "flux": "35e45e83b4e640a3999798e13adc3955fe7fc8b699b2af7653d530442406808e",
    "flux-driver": "1de7e4dbab600ed733d94e754d4149b616e8d8e8602d9e80cedbdda6cdec31c6",
    "fixpoint": "80ed83c138d93fbefa46e0faab3dfa026cae04869b4113d1327771fb0359ade4",
    "z3": "80ee070b8ffc2fa964b0b879250b2110c47f84c1256a1f9ab76fc7cf95e46292",
}


def run(args, env, cwd=None):
    result = subprocess.run(args, env=env, cwd=cwd, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=90, check=False)
    print(result.stdout, end="")
    return result


def main():
    sysroot = Path(os.environ["FLUX_SYSROOT"]).resolve()
    if sha256((sysroot / "sysroot.toml").read_bytes()).hexdigest() != MANIFEST_SHA:
        raise ValueError("unexpected pinned Flux sysroot manifest")
    for tool, digest in PINS.items():
        binary = sysroot / "bin" / tool
        if sha256(binary.read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected pinned Flux tool: {tool}")
    env = dict(os.environ, FLUX_SYSROOT=str(sysroot),
               RUSTUP_HOME=os.environ["FLUX_RUSTUP_HOME"],
               RUSTUP_TOOLCHAIN="nightly-2026-11-23")
    flux = str(sysroot / "bin/flux")
    version = run([flux, "--version"], env)
    if version.returncode != 0 or "flux 6f28665 (2026-12-05)" not in version.stdout:
        raise ValueError("unexpected Flux version")
    content = pins.verified_bytes(SOURCE, "3b0d91ae73d66186249111c46f650643a9fd4458ec2f0d35d9c02f92f29f8640").decode()
    marker = "    deadline > now\n"
    if content.count(marker) != 1:
        raise ValueError("exact Flux negative-control site changed")
    print(sha256(SOURCE.read_bytes()).hexdigest(), SOURCE.name)
    with TemporaryDirectory(prefix="fleet-flux-live-") as tmp:
        work = Path(tmp)
        args = [flux, "--edition=2024", "--crate-type=lib", "-Adead_code"]
        result = run([*args, str(SOURCE), "-o", str(work / "actual.rlib")], env, work)
        if result.returncode != 0 or "1 checked; 0 trusted; 0 ignored" not in result.stdout:
            raise RuntimeError("Flux did not check the actual function")
        mutant = work / "lease_expiry_mutant.rs"
        mutant.write_text(content.replace(marker, "    deadline >= now\n", 1))
        result = run([*args, str(mutant), "-o", str(work / "mutant.rlib")], env, work)
        if (result.returncode != 1 or "refinement type error" not in result.stdout
                or "a postcondition cannot be proved" not in result.stdout
                or "deadline >= now" not in result.stdout):
            raise RuntimeError("Flux did not reject the mutated production postcondition")


if __name__ == "__main__":
    main()
