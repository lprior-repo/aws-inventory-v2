"""Compare fleet claim receipts from exact native Rust, TLC and compiled Verus."""
from collections import Counter
from hashlib import sha256
from itertools import product
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import os
import json
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODULE = "FleetClaimDecision"
SOURCE = ROOT / "crates/engine/src/inventory/postgres/fleet/coordinate.rs"
KEYS = set(product(range(4), *([range(2)] * 3), range(3), range(3)))
COUNTS = {1: 99, 2: 27, 3: 18, 4: 36, 5: 36, 6: 72}


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def run(cwd, command, expected=0, env=None):
    result = subprocess.run(command, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120, check=False)
    require(result.returncode == expected,
            f"{command[0]} exited {result.returncode}, expected {expected}\n{result.stdout}")
    return result.stdout


def replace_once(text, old, new):
    require(text.count(old) == 1, f"unexpected marker: {old!r}")
    return text.replace(old, new)


def production():
    source = SOURCE.read_text()
    start = source.index("fn decide(")
    end = source.index("\n}", source.index("\nfn deadline(", start)) + 3
    exact = source[start:end]
    digest = sha256(exact.encode()).hexdigest()
    require(digest == "0b4c473307f74671d46943184f1bfed8222da314429f4df8572ea4de1acee0a8",
            f"production claim source changed; re-review case relation: {digest}")
    print("Production Rust fragment SHA-256:", digest)
    return exact


def install(cwd, native, tla, proof):
    for file in ("oracle.rs", MODULE + ".cfg"):
        shutil.copyfile(HERE / file, cwd / file)
    (cwd / "lease_expiry.rs").write_bytes(pins.verified_bytes(SOURCE.with_name("lease_expiry.rs"), "3b0d91ae73d66186249111c46f650643a9fd4458ec2f0d35d9c02f92f29f8640"))
    path = json.dumps(str(cwd / "lease_expiry.rs"), ensure_ascii=False)
    oracle = (cwd / "oracle.rs").read_text()
    (cwd / "oracle.rs").write_text(
        f'#[path = {path}]\nmod lease_expiry;\nuse lease_expiry::lease_is_live;\n' + oracle)
    for name, text in (("exact.rs", native), (MODULE + ".tla", tla), ("claim_verus.rs", proof)):
        (cwd / name).write_text(text)


def rows(lines, repeats=False):
    receipts = {}
    for line in lines:
        row = tuple(map(int, line.split(",")))
        require(len(row) == 9, f"bad receipt: {row}")
        key, value = row[:6], row[6:]
        if key in receipts:
            require(repeats and receipts[key] == value, f"duplicate or ambiguous receipt: {row}")
        receipts[key] = value
    require(set(receipts) == KEYS, "the projected input domain is incomplete or has extra keys")
    return receipts


def tlc(cwd, expected=0):
    result = run(cwd, ["java", "-Xmx192m", "-cp", os.environ["TLA2TOOLS_JAR"], "tlc2.TLC",
                       "-workers", "1", "-deadlock", "-config", MODULE + ".cfg", MODULE], expected)
    if expected:
        require("Invariant Expected is violated" in result, result)
        return None
    require("576 states generated, 288 distinct states found" in result
            and "Model checking completed. No error has been found." in result, result)
    found = re.findall(r"(?m)^<<((?:\s*\d+,){8}\s*\d+)\s*>>\s*$", result)
    return rows(found, repeats=True)


def native(cwd):
    run(cwd, ["rustc", "--edition=2024", "--check-cfg=cfg(inventory_verus)", "--check-cfg=cfg(flux)", "-Dwarnings", "oracle.rs", "-o", "oracle"])
    return run(cwd, [str(cwd / "oracle")])


def verus(cwd, expected=0):
    args = [] if expected else ["--compile"]
    result = run(cwd, [os.environ["VERUS_BIN"], *args, "claim_verus.rs"], expected, env=pins.verus_env(os.environ["VERUS_BIN"]))
    if expected:
        require("postcondition not satisfied" in result and "0 verified, 1 errors" in result, result)
        return None
    require("1 verified, 0 errors" in result, result)
    return run(cwd, [str(cwd / "claim_verus")])


def main():
    pins.native_pin()
    pins.check_jar(os.environ["TLA2TOOLS_JAR"])
    os.environ["VERUS_BIN"] = str(Path(os.environ["VERUS_BIN"]).resolve(strict=True))
    exact = production()
    model = (HERE / (MODULE + ".tla")).read_text()
    proof = (HERE / "claim_verus.rs").read_text()
    with TemporaryDirectory(prefix="fleet-claim-bridge-") as temp:
        cwd = Path(temp)
        install(cwd, exact, model, proof)
        expected = tlc(cwd)
        n = native(cwd)
        v = verus(cwd)
        require(n == v and rows(n.splitlines()) == expected, "Rust / Verus / TLA+ receipts do not match")
        require(Counter(row[0] for row in expected.values()) == COUNTS, "missing outcome coverage")
        print("288 exact receipt pairs in both directions; six outcomes:", sorted(COUNTS.items()))
        for key, value in {
            (2, 1, 1, 1, 2, 2): (6, 1_000_000, 1_000_000),
            (3, 1, 1, 1, 1, 1): (3, 1_000_000, 1_000_000),
            (2, 1, 1, 1, 1, 2): (4, 0, 0),
            (2, 1, 1, 1, 2, 1): (5, 0, 0),
        }.items():
            require(expected[key] == value, f"boundary outcome drifted: {key}")
        print("Native and Verus receipt SHA-256:", sha256(n.encode()).hexdigest())
        for label, changed, n_old, n_new, t_old, t_new, v_old, v_new in (
            ("equal deadline treated as live", 54,
             "lease_is_live(current.lease_until_ms, state.now)",
             "(lease_is_live(current.lease_until_ms, state.now) || current.lease_until_ms == state.now)",
             "Live(i) == i.phase = 3", r"Live(i) == i.phase \in {2, 3}",
             "if present && old_until > now {", "if present && old_until >= now {"),
            ("foreign owner busy outranks active mismatch", 9,
             "    if active\n",
             "    if state.current.as_ref().is_some_and(|row| lease_is_live(row.lease_until_ms, state.now) && &row.owner != owner) {\n        return Ok(None);\n    }\n    if active\n",
             "    IF i.active = 1", r"    IF Live(i) /\ i.sameOwner = 0 THEN Reject(2)" + "\n    ELSE IF i.active = 1",
             "    if active && !(present && same_hash) {",
             "    if present && old_until > now && !same_owner { return (2, 0, 0); }\n    if active && !(present && same_hash) {"),
            ("reject representable maximum deadline", 36,
             "now.checked_add(lease_ms)", "now.checked_add(lease_ms).filter(|&value| value < i64::MAX)",
             "Now(i) > MaxI64 - Lease", "Now(i) >= MaxI64 - Lease",
             "            Some(until) => (6, epoch, until),",
             "            Some(until) if until < i64::MAX => (6, epoch, until),\n            Some(_) => (5, 0, 0),"),
            ("reject representable maximum epoch", 36,
             "        .checked_add(1)", "        .checked_add(1).filter(|&value| value < i64::MAX)",
             "Prior(i) = MaxI64", "Prior(i) >= MaxI64 - 1",
             "        Some(epoch) => match now.checked_add(lease_ms)",
             "        Some(epoch) if epoch == i64::MAX => (4, 0, 0),\n        Some(epoch) => match now.checked_add(lease_ms)"),
        ):
            variant = cwd / f"mutation-{label.replace(' ', '-')}"
            variant.mkdir()
            install(variant, replace_once(exact,n_old,n_new), replace_once(model,t_old,t_new),
                    replace_once(proof,v_old,v_new))
            got = rows(native(variant).splitlines())
            diffs = [key for key in sorted(KEYS) if got[key] != expected[key]]
            require(len(diffs) == changed, f"unexpected native differences: {label}: {diffs}")
            tlc(variant, expected=12)
            verus(variant, expected=1)
            print(f"Caught {label}: {changed} native differences, TLC invariant, Verus postcondition")


if __name__ == "__main__":
    main()
