#!/usr/bin/env python3
"""Bind FleetLease's actual Live predicate to both current Rust guard expressions."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile

SOURCE = "crates/engine/src/inventory/postgres/fleet"
MODEL = "specs/tla/fleet_lease"
JAR_SHA = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
BRIDGE = Path(__file__).resolve().with_name("FleetLiveBridge.tla")
BIN = {
    "fence": ("state.rs", r"matches\(current, expected\)\s*&&\s*"),
    "claim": ("coordinate.rs", r"if let Some\(current\) = &state.current\s*&&\s*"),
}
EXPR = r"(current\.lease_until_ms\s*>\s*state\.now)"


def checked(args, cwd=None):
    return subprocess.run(
        args, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, check=False, timeout=90,
    )


def source(repo, path):
    data = (repo / path).read_bytes()
    if len(data) > 262_144:
        raise ValueError(f"oversized proof input: {path}")
    print(hashlib.sha256(data).hexdigest(), path)
    return data.decode()


def guard_from(text, prefix):
    hits = re.findall(prefix + EXPR + r"(?!\w)", text)
    if len(hits) != 1:
        raise ValueError(f"expected single exact strict guard at {prefix!r}")
    return hits[0]


def native_src(guards, max_t, max_until):
    return f"""struct Current {{ lease_until_ms: i64 }}
struct State {{ now: i64 }}
fn main() {{
    for until in 0..={max_until} {{
        for now in 0..={max_t} {{
            let current = Current {{ lease_until_ms: until }};
            let state = State {{ now }};
            println!("{{until}} {{now}} {{}} {{}}", {guards["fence"]}, {guards["claim"]});
        }}
    }}
}}
"""


def proof_src(guards):
    out = """use vstd::prelude::*;
verus! {
struct Current { lease_until_ms: i64 }
struct State { now: i64 }
"""
    for label, guard in guards.items():
        out += f"""fn {label}_guard(current: Current, state: State) -> (answer: bool)
    ensures answer == (current.lease_until_ms as int - state.now as int > 0),
{{
    {guard}
}}
"""
    return out + "fn main() {}\n}\n"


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
    version = checked([str(Path(opts.verus).resolve()), "--version"])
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
    guards = {
        lab: guard_from(source(opts.repo, f"{SOURCE}/{file}"), anchor)
        for lab, (file, anchor) in BIN.items()
    }
    print(f"bound: now=0..{max_t}, dbUntil=0..{max_until}, {workload_size} input pairs")
    cases = (("source", None), ("fence-equal-mutant", "fence"), ("claim-equal-mutant", "claim"))
    rustc = os.environ.get("RUSTC", "rustc")
    with tempfile.TemporaryDirectory(prefix="fleet-live-bridge-") as directory:
        root = Path(directory)
        for case, mutant in cases:
            case_dir = root / case
            case_dir.mkdir()
            (case_dir / BRIDGE.name).write_bytes(BRIDGE.read_bytes())
            (case_dir / "FleetLease.tla").write_text(original_model)
            compiled = dict(guards)
            if mutant:
                compiled[mutant] = compiled[mutant].replace(">", ">=", 1)
            (case_dir / "native.rs").write_text(native_src(compiled, max_t, max_until))
            build = checked([rustc, "--edition=2024", "native.rs", "-o", "native"], case_dir)
            if build.returncode:
                raise RuntimeError(build.stdout)
            native = checked(["./native"], case_dir)
            if native.returncode:
                raise RuntimeError(native.stdout)
            rows = [line.split() for line in native.stdout.splitlines()]
            expected = {(u, n) for u in range(max_until + 1) for n in range(max_t + 1)}
            if len(rows) != workload_size or {(int(u), int(n)) for u, n, _, _ in rows} != expected:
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
            (case_dir / "proof.rs").write_text(proof_src(compiled))
            verus = checked([str(Path(opts.verus).resolve()), "proof.rs"], case_dir)
            result(verus, lambda r: (
                r.returncode == 1 and "postcondition not satisfied" in r.stdout
                and "2 verified, 1 errors" in r.stdout if mutant
                else r.returncode == 0 and "3 verified, 0 errors" in r.stdout
            ), f"{case} Verus")


if __name__ == "__main__":
    main()
