"""Compare fleet claim receipts from exact native Rust, TLC and compiled Verus."""
from collections import Counter
from hashlib import sha256
from itertools import product
from pathlib import Path
import os
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODULE = "FleetClaimDecision"
SOURCE = ROOT / "crates/engine/src/inventory/postgres/fleet/coordinate.rs"
KEYS = set(product(range(4), *([range(2)] * 5)))
COUNTS = {1: 44, 2: 12, 3: 8, 4: 24, 5: 20, 6: 20}


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def run(cwd, command, expected=0):
    result = subprocess.run(command, cwd=cwd, text=True, stdout=subprocess.PIPE,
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
    require(digest == "a621d5fab5518c861bacc643cbe4b1eab313b11e9f6015cc5583b27990e7cb90",
            f"production claim source changed; re-review case relation: {digest}")
    print("Production Rust fragment SHA-256:", digest)
    return exact


def install(cwd, native, tla, proof):
    for file in ("oracle.rs", MODULE + ".cfg"):
        shutil.copyfile(HERE / file, cwd / file)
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
    require("256 states generated, 128 distinct states found" in result
            and "Model checking completed. No error has been found." in result, result)
    found = re.findall(r"(?m)^<<((?:\s*\d+,){8}\s*\d+)\s*>>\s*$", result)
    return rows(found, repeats=True)


def native(cwd):
    run(cwd, ["rustc", "--edition=2024", "-Dwarnings", "oracle.rs", "-o", "oracle"])
    return run(cwd, [str(cwd / "oracle")])


def verus(cwd, expected=0):
    args = [] if expected else ["--compile"]
    result = run(cwd, [os.environ["VERUS_BIN"], *args, "claim_verus.rs"], expected)
    if expected:
        require("postcondition not satisfied" in result and "0 verified, 1 errors" in result, result)
        return None
    require("1 verified, 0 errors" in result, result)
    return run(cwd, [str(cwd / "claim_verus")])


def main():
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
        print("128 exact receipt pairs in both directions; six outcomes:", sorted(COUNTS.items()))
        print("Native and Verus receipt SHA-256:", sha256(n.encode()).hexdigest())
        for label, changed, n_old, n_new, t_old, t_new, v_old, v_new in (
            ("equal deadline treated as live", 24,
             "current.lease_until_ms > state.now", "current.lease_until_ms >= state.now",
             "Live(i) == i.phase = 3", r"Live(i) == i.phase \in {2, 3}",
             "if present && old_until > now {", "if present && old_until >= now {"),
            ("foreign owner busy outranks active mismatch", 4,
             "    if active\n",
             "    if state.current.as_ref().is_some_and(|row| row.lease_until_ms > state.now && &row.owner != owner) {\n        return Ok(None);\n    }\n    if active\n",
             "    IF i.active = 1", r"    IF Live(i) /\ i.sameOwner = 0 THEN Reject(2)" + "\n    ELSE IF i.active = 1",
             "    if active && !(present && same_hash) {",
             "    if present && old_until > now && !same_owner { return (2, 0, 0); }\n    if active && !(present && same_hash) {"),
        ):
            variant = cwd / f"mutation-{changed}"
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
