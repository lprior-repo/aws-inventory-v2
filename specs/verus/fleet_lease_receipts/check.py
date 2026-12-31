"""Source-extracted fleet renewal/release Rust vs TLC and Verus receipt projection."""
from collections import Counter
from hashlib import sha256
from itertools import product
import os
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FLEET = ROOT / "crates/engine/src/inventory/postgres/fleet"
MODULE = "LeaseReceipts"
PINS = {
    "coordinate.rs": "252908f82f26d9a19ead41400124ac6e492444e3b632fedf95e3969f0d2e4662",
    "state.rs": "c8b25c22d044abfb0b78ee7078c484c279a94a9ffbcfb2ccbdc4503e730a8513",
    "types.rs": "eeedbb335afaf1c36b373488f31d744580ba5504a22bb7d0835c69844bb334bf",
}
KEYS = set(product(range(2), range(6), *([("false", "true")] * 4), (69999, 110001)))
COUNTS = {0: 370, 1: 2, 2: 8, 3: 4}
RECEIPT_SHA = "243fc41c43e9e387cd5c9bf624f17fb6217b3fb1ede96ac8e0bfe9ec07f2895b"
MUTANTS = {
    "ignore-contract": (
        "&& current.contract_hash == expected.contract_hash", "&& true",
        "if !present || !(a && o && e && c) {", "if !present || !(a && o && e) {",
    ),
    "release-needs-live": (
        "if !state::matches(&current, lease) {", "if !state::matches(&current, lease) || current.lease_until_ms <= state.now {",
        "if until == 0 { (1,0) } else { (2,0) }", "if until <= now { (0,until) } else { (2,0) }",
    ),
    "zero-rewrites": (
        "if current.lease_until_ms != 0 {", "{",
        "if until == 0 { (1,0) } else { (2,0) }", "(2,0)",
    ),
    "cached-deadline": (
        "lease_is_live(current.lease_until_ms, state.now)", "lease_is_live(expected.lease_until_ms, state.now)",
        "} else if until <= now {", "} else if _cached <= now {",
    ),
    "renew-shortens": (
        "renewed.lease_until_ms.max(deadline(state.now, lease_ms)?)", "deadline(state.now, lease_ms)?",
        "if proposed > until { proposed } else { until }", "proposed",
    ),
}


def require(condition, why):
    if not condition:
        raise RuntimeError(why)


def content(name):
    b = (FLEET / name).read_bytes()
    require(sha256(b).hexdigest() == PINS[name], f"re-review source drift: {name}")
    return b.decode()


def span(source, start, end):
    require(source.count(start) == 1 and source.count(end) == 1, (start, end))
    a, b = source.index(start), source.index(end)
    require(a < b, (start, end))
    return source[a:b]


def replace(source, old, new):
    require(source.count(old) == 1, f"mutation site drifted: {old}")
    return source.replace(old, new)


def production():
    co, st, ty = map(content, ("coordinate.rs", "state.rs", "types.rs"))
    release = span(co, "    pub async fn release_fleet(", "\n}\n\npub struct PgFleetRenewal")
    renew = span(co, "\nasync fn renew(", "\nfn decide(")
    require(co.count("\nfn deadline(") == 1 and ty.count("pub(super) fn interval(") == 1,
            "deadline or interval extractor drifted")
    deadline = co[co.index("\nfn deadline("):]
    interval = ty[ty.index("pub(super) fn interval("):]
    match = span(st, "pub(super) fn matches(", "pub(super) async fn require(")
    live = span(st, "fn live(", "pub(super) async fn write(")
    return f"impl PgStore {{\n{release}\n}}\n{renew}{deadline}\nmod types {{ use super::*;\n{interval}\n}}\nmod state {{ use super::*;\n{match}{live}" + """
        pub async fn lock(tx: &mut Transaction<'_>, _: &u8) -> Result<State, StoreError> {
            Ok(tx.pool.state.clone())
        }
        pub async fn require(tx: &mut Transaction<'_>, expected: &FleetLease) -> Result<State, StoreError> {
            live(lock(tx, expected.account()).await?, expected)
        }
        pub async fn write(tx: &mut Transaction<'_>, lease: &FleetLease) -> Result<(), StoreError> {
            tx.pending=Some(lease.clone());
            Ok(())
        }
    }
    """


def run(cwd, cmd, expected=0, env=None):
    result = subprocess.run(cmd, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            timeout=90, check=False)
    require(result.returncode == expected, f"{cmd[0]} exited {result.returncode}; expected {expected}\n{result.stdout}")
    return result.stdout


def receipts(lines):
    rows = {}
    for line in lines:
        action, phase, a, o, e, c, cached, code, until = line.lower().replace(" ", "").split(",")
        key = (int(action), int(phase), a, o, e, c, int(cached))
        require(key not in rows, f"duplicate: {line}")
        rows[key] = (int(code), int(until))
    require(rows.keys() == KEYS, "missing, duplicated or extra key")
    return rows


def tlc(cwd, jar, config):
    log = run(cwd, ["java", "-Xmx192m", "-cp", jar, "tlc2.TLC", "-workers", "1", "-deadlock",
                    "-config", f"{config}.cfg", MODULE], 0 if config == "good" else 12)
    if config != "good":
        require("Error: Invariant Parity is violated." in log, log)
        return
    require("768 states generated, 768 distinct states found, 0 states left on queue." in log, log)
    return receipts(re.findall(r"^<<([\d ,TRUEFALS]+)>>$", log, re.M))


def native(cwd, src):
    (cwd / "exact.rs").write_text(src)
    run(cwd, ["rustc", "--edition", "2024", "--check-cfg=cfg(inventory_verus)", "--check-cfg=cfg(flux)",
              "-Dwarnings", "native.rs", "-o", "native"])
    return run(cwd, [str(cwd / "native")])


def verify(cwd, executable, src, variant=False):
    (cwd / "lease_verus.rs").write_text(src)
    if variant:
        log = run(cwd, [executable, "lease_verus.rs"], 1, env=pins.verus_env(executable))
        require("postcondition not satisfied" in log and "0 verified, 1 errors" in log, log)
        return
    log = run(cwd, [executable, "--compile", "lease_verus.rs"], env=pins.verus_env(executable))
    require("1 verified, 0 errors" in log, log)
    return run(cwd, [str(cwd / "lease_verus")])


def main():
    pins.native_pin()
    pins.check_jar(os.environ["TLA2TOOLS_JAR"])
    rust = production()
    verus = (HERE / "lease_verus.rs").read_text()
    jar, verifier = (str(Path(os.environ[name]).resolve()) for name in ("TLA2TOOLS_JAR", "VERUS_BIN"))
    require(sha256(Path(jar).read_bytes()).hexdigest() ==
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b", "unexpected TLC jar")
    with TemporaryDirectory(prefix="fleet-lease-receipts-") as tmp:
        cwd = Path(tmp)
        for name in ("native.rs", MODULE + ".tla", "good.cfg", *(fault + ".cfg" for fault in MUTANTS)):
            shutil.copyfile(HERE / name, cwd / name)
        entry = cwd / "native.rs"
        (cwd / "lease_expiry.rs").write_bytes(pins.verified_bytes(FLEET / "lease_expiry.rs", "3b0d91ae73d66186249111c46f650643a9fd4458ec2f0d35d9c02f92f29f8640"))
        path = json.dumps(str(cwd / "lease_expiry.rs"), ensure_ascii=False)
        entry.write_text(
            f'#[path = {path}]\nmod lease_expiry;\nuse lease_expiry::lease_is_live;\n' + entry.read_text())
        n = native(cwd, rust)
        expect = tlc(cwd, jar, "good")
        v = verify(cwd, verifier, verus)
        require(n == v and receipts(n.splitlines()) == expect, "Rust/TLA+/Verus receipt mismatch")
        require(Counter(code for code, _ in expect.values()) == COUNTS, "missing outcome coverage")
        require(sha256(n.encode()).hexdigest() == RECEIPT_SHA, "exact receipt bytes changed")
        print("384 exact Rust/TLC/Verus receipts; 768 distinct TLC states; SHA-256", RECEIPT_SHA)
        for fault, (a, b, c, d) in MUTANTS.items():
            wrong = receipts(native(cwd, replace(rust, a, b)).splitlines())
            changed = sum(wrong[key] != expect[key] for key in KEYS)
            require(changed == dict(zip(MUTANTS, (14, 6, 2, 5, 2), strict=True))[fault],
                    f"unexpected native mutation footprint: {fault}: {changed}")
            tlc(cwd, jar, fault)
            verify(cwd, verifier, replace(verus, c, d), variant=True)
            print(f"{fault}: {changed} wrong native receipts; TLC invariant and Verus postcondition reject")


if __name__ == "__main__":
    main()
