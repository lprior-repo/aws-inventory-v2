#!/usr/bin/env python3
"""Bind FleetLease's actual Live predicate to the shared production Rust guard."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import re
import subprocess
import tempfile

SOURCE = "crates/engine/src/inventory/postgres/fleet"
MODEL = "specs/tla/fleet_lease"
JAR_SHA = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
RUST_VERIFY_SHA = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900"
BRIDGE = Path(__file__).resolve().with_name("FleetLiveBridge.tla")
BIN = {
    "fence": ("state.rs", r"matches\(current, expected\)\s*&&\s*"),
    "claim": ("coordinate.rs", r"if let Some\(current\) = &state.current\s*&&\s*"),
}
CALL = r"lease_is_live\(current\.lease_until_ms, state\.now\)"
VERUS_SHA = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8"


def checked(args, cwd=None, env=None):
    return subprocess.run(
        args, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, check=False, timeout=90, env=env,
    )


def source(repo, path):
    data = (repo / path).read_bytes()
    if len(data) > 262_144:
        raise ValueError(f"oversized proof input: {path}")
    print(hashlib.sha256(data).hexdigest(), path)
    return data.decode()


def require_call(text, prefix):
    if len(re.findall(prefix + CALL, text)) != 1:
        raise ValueError(f"expected shared live guard at {prefix!r}")


def native_src(fence, claim, max_t, max_until, check_boundaries):
    boundary = """
    for u in [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX] {
        for n in [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX] {
            assert_eq!(fence::lease_is_live(u, n), i128::from(u) - i128::from(n) > 0);
        }
    }""" if check_boundaries else ""
    return f"""#[path = {json.dumps(str(fence), ensure_ascii=False)}]
mod fence;
#[path = {json.dumps(str(claim), ensure_ascii=False)}]
mod claim;
fn main() {{
    {boundary}
    for until in 0..={max_until} {{
        for now in 0..={max_t} {{
            println!("{{until}} {{now}} {{}} {{}}",
                fence::lease_is_live(until, now), claim::lease_is_live(until, now));
        }}
    }}
}}
"""


def proof_src(path):
    return f"""#[path = {json.dumps(str(path), ensure_ascii=False)}]
mod lease_expiry;
fn main() {{}}
"""


def result(output, expect, description):
    print(f"{description}: exit={output.returncode}")
    lines = [line for line in output.stdout.splitlines()
             if re.search(r"states? found|verification results|Invariant .* violated|postcondition", line)]
    for line in lines:
        print(line)
    if not expect(output):
        raise RuntimeError(output.stdout)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--jar", type=Path, required=True)
    parser.add_argument("--verus", required=True)
    opts = parser.parse_args()
    jar = opts.jar.resolve()
    if hashlib.sha256(jar.read_bytes()).hexdigest() != JAR_SHA:
        raise ValueError("unexpected TLC 1.8.0 archive")
    verifier = Path(opts.verus).resolve()
    if hashlib.sha256(verifier.read_bytes()).hexdigest() != VERUS_SHA:
        raise ValueError("unexpected pinned Verus binary")
    if hashlib.sha256(verifier.with_name("rust_verify").read_bytes()).hexdigest() != RUST_VERIFY_SHA:
        raise ValueError("unexpected pinned rust_verify binary")
    verifier_env = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],
                        RUSTUP_TOOLCHAIN="1.100.1")
    version = checked([str(verifier), "--version"], env=verifier_env)
    if (version.returncode != 0 or "Version: 0.2026.12.06.d8ac11a" not in version.stdout
            or "1.100.1-x86_64-unknown-linux-gnu" not in version.stdout):
        raise ValueError("unexpected Verus/toolchain version")
    original_model = source(opts.repo, f"{MODEL}/FleetLease.tla")
    config = source(opts.repo, f"{MODEL}/FleetLease.cfg")
    constants = config[config.index("CONSTANTS\n"):config.index("INIT Init\n")]
    max_t = int(re.search(r"\bMaxT\s*=\s*(\d+)\b", constants)[1])
    max_until = max_t + int(re.search(r"\bL\s*=\s*(\d+)\b", constants)[1])
    workload_size = (max_t + 1) * (max_until + 1)
    if not 1 <= workload_size <= 4_096:
        raise ValueError("finite bound exceeds bridge limit")
    for file, anchor in BIN.values():
        require_call(source(opts.repo, f"{SOURCE}/{file}"), anchor)
    source_path = (opts.repo / SOURCE / "lease_expiry.rs").resolve()
    body = source(opts.repo, f"{SOURCE}/lease_expiry.rs")
    if body.count("    deadline > now\n") != 1:
        raise ValueError("exact negative-control site changed")
    print(f"bound: now=0..{max_t}, dbUntil=0..{max_until}, {workload_size} input pairs")
    cases = (("source", None), ("fence-equal-mutant", "fence"), ("claim-equal-mutant", "claim"))
    rustc = os.environ.get("RUSTC", "rustc")
    pins.native_pin(rustc)
    with tempfile.TemporaryDirectory(prefix="fleet-live-bridge-") as directory:
        root = Path(directory)
        for case, mutant in cases:
            case_dir = root / case
            case_dir.mkdir()
            (case_dir / BRIDGE.name).write_bytes(BRIDGE.read_bytes())
            (case_dir / "FleetLease.tla").write_text(original_model)
            changed_path = case_dir / "lease_expiry_mutant.rs"
            if mutant:
                changed_path.write_text(body.replace("    deadline > now\n", "    deadline >= now\n", 1))
            fence = changed_path if mutant == "fence" else source_path
            claim = changed_path if mutant == "claim" else source_path
            (case_dir / "native.rs").write_text(native_src(fence, claim, max_t, max_until, not mutant))
            build = checked([rustc, "--edition=2024", "--check-cfg=cfg(inventory_verus)", "--check-cfg=cfg(flux)",
                             "-Dwarnings", "native.rs", "-o", "native"], case_dir)
            if build.returncode:
                raise RuntimeError(build.stdout)
            native = checked(["./native"], case_dir)
            if native.returncode:
                raise RuntimeError(native.stdout)
            rows = [line.split() for line in native.stdout.splitlines()]
            expected = {(u, n) for u in range(max_until + 1) for n in range(max_t + 1)}
            if (len(rows) != workload_size
                    or any(len(row) != 4 or set(row[2:]) - {"true", "false"} for row in rows)
                    or {(int(u), int(n)) for u, n, _, _ in rows} != expected):
                raise ValueError("Rust truth table did not enumerate the model axes")
            sets = {
                name: "{" + ",".join(f"<<{row[0]},{row[1]}>>" for row in rows
                                    if row[idx] == "true") + "}"
                for idx, name in ((2, "FenceLivePairs"), (3, "ClaimLivePairs"))
            }
            (case_dir / "FleetLiveBridgeData.tla").write_text(
                "---- MODULE FleetLiveBridgeData ----\n" + "".join(
                    f"{name} == {pairs}\n" for name, pairs in sets.items()
                ) + "====\n"
            )
            (case_dir / "Bridge.cfg").write_text(
                constants + "INIT BridgeInit\nNEXT BridgeNext\nINVARIANTS FenceGuardParity ClaimGuardParity\n"
            )
            expected_invariant = {"fence": "FenceGuardParity", "claim": "ClaimGuardParity"}.get(mutant)
            tlc = checked(["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                           "-config", "Bridge.cfg", BRIDGE.stem], case_dir)
            def tlc_expected(r):
                if expected_invariant:
                    now = re.search(r"^/\\ now = (\d+)$", r.stdout, re.M)
                    until = re.search(r"^/\\ dbUntil = (\d+)$", r.stdout, re.M)
                    return (r.returncode == 12
                            and f"Invariant {expected_invariant} is violated by the initial state:" in r.stdout
                            and now and until and now[1] == until[1])
                return r.returncode == 0 and f"{workload_size} distinct states found" in r.stdout
            result(tlc, tlc_expected, f"{case} TLC")
            (case_dir / "proof.rs").write_text(proof_src(changed_path if mutant else source_path))
            verus = checked([str(verifier), "--edition=2024", "--cfg", "inventory_verus",
                             "proof.rs"], case_dir, verifier_env)
            result(verus, lambda r: (
                r.returncode == 1 and "postcondition not satisfied" in r.stdout
                and "0 verified, 1 errors" in r.stdout if mutant
                else r.returncode == 0 and "1 verified, 0 errors" in r.stdout
            ), f"{case} Verus")


if __name__ == "__main__":
    main()
