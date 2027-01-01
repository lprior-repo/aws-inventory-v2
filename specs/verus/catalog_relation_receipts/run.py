"""Run bounded catalog relation receipts from an exact production source checkout."""
from collections import Counter
import hashlib
import itertools
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import json
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
VALIDATION = Path("crates/core/src/catalog/views/shape/validation.rs")
SOURCE = {
    Path("crates/core/src/catalog/views.rs"): "26642791e23086296bad0fa71259173c074f7e30e59b7002733272698f40f74b",
    Path("crates/core/src/catalog/views/shape.rs"): "b111afff03c1ac162951f9f620b6ca35e00f3dbe11021decf3305fdb2680fa36",
    VALIDATION: "42585fefcbcc4bd807c392c43d619e17ccc56585c86de110d2a75a3d6b2314f9",
    Path("crates/core/src/catalog/views/wire/validation.rs"): "f6d6ba6f022bf604b9bf1f7e827a816568e596c74b41a52a76e832fb48b60bf2",
    Path("crates/core/src/catalog/tests/validation.rs"): "0cb196eeb1081f9053cdb3e001ce71a67d38e2c37b1ed6079652a1815a9e88fc",
}
NATIVE = re.compile(r'^REL\|(list|map|other)\|([0-3])\|([0-3])\|([0-3])\|([0-7])\|([a-z]+)$', re.M)
TLC = re.compile(r'^<<"(list|map|other)", ([0-3]), ([0-3]), ([0-3]), ([0-7]), "([a-z]+)">>$', re.M)
KEYS = set(itertools.product(("list", "map", "other"), "0123", "0123", "0123", "01234567"))


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def check_sha(path, expected):
    require(hashlib.sha256(path.read_bytes()).hexdigest() == expected, f"unexpected SHA-256: {path}")


def tool_path(name):
    value = os.environ.get(name)
    require(value, f"set {name} to an absolute file path")
    path = Path(value)
    require(path.is_absolute() and path.is_file(), f"invalid {name}: {path}")
    return path


def run(args, cwd, wanted=0, env=None):
    p = subprocess.run(args, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                       encoding="utf-8", timeout=240, check=False)
    require(p.returncode == wanted, f"{args[0]} returned {p.returncode}, wanted {wanted}\n{p.stdout[-6000:]}")
    return p.stdout


def records(pattern, output):
    rows = pattern.findall(output)
    count = Counter(row[:5] for row in rows)
    require(set(count) == KEYS and set(count.values()) == {1}, f"expected each of 1536 tuples exactly once, got {len(rows)}")
    return set(rows)


def lock_ids(path, *, strict=False):
    packages = tomllib.loads(path.read_text())["package"]
    resolved = {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in packages if p.get("source")}
    require(not strict or all(source.startswith("registry+") and checksum for _, _, source, checksum in resolved),
            "unexpected nonregistry or unhashed crate in reduced lock")
    return resolved


def setup_native(work, env):
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]

    def encode(value):
        if isinstance(value, dict):
            return "{ " + ", ".join(f"{json.dumps(k)} = {encode(v)}" for k, v in value.items()) + " }"
        if isinstance(value, list):
            return "[" + ", ".join(map(encode, value)) + "]"
        return json.dumps(value, ensure_ascii=False)

    lines = ['[workspace]', 'members=["core"]', 'resolver="3"', '[workspace.package]']
    lines.extend(f"{json.dumps(k)} = {encode(v)}" for k, v in workspace["package"].items())
    lines.append("[workspace.dependencies]")
    for name in ("serde_json", "thiserror", "minicbor", "blake3", "sha2", "proptest"):
        require(name in workspace["dependencies"], f"cannot locate workspace dependency {name}")
        lines.append(f"{name} = {encode(workspace['dependencies'][name])}")
    lines.extend(['[workspace.lints.rust]', 'unsafe_code="forbid"'])
    (work / "Cargo.toml").write_text("\n".join(lines) + "\n")
    shutil.copytree(ROOT / "crates/core", work / "core")
    shutil.copyfile(ROOT / "Cargo.lock", work / "Cargo.lock")
    tests = work / "core/src/catalog/tests"
    shutil.copyfile(HERE / "fixture.rs", tests / "validation/relation_receipts.rs")
    with (tests / "validation.rs").open("a") as output:
        output.write("\nmod relation_receipts;\n")
    run(["cargo", "metadata", "--offline", "--format-version", "1"], work, env=env)
    selected = lock_ids(work / "Cargo.lock", strict=True)
    require(len(selected) == 51 and selected <= lock_ids(ROOT / "Cargo.lock"),
            "reduced dependencies differ from 51 audited owner lock tuples")
    return work / VALIDATION.relative_to("crates")


def main():
    for name, digest in SOURCE.items():
        check_sha(ROOT / name, digest)
    jar = tool_path("TLC_JAR")
    check_sha(jar, "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    verus = tool_path("VERUS_BIN")
    check_sha(verus, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    check_sha(verus.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    verus_home = os.environ.get("VERUS_RUSTUP_HOME")
    require(verus_home and Path(verus_home).is_absolute() and Path(verus_home).is_dir(), "set VERUS_RUSTUP_HOME to the isolated Rust 1.100.1 toolchain home")
    env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0")
    require(run(["rustc", "--version"], ROOT, env=env).startswith("rustc 1.100.0 "), "native Rust 1.100.0 required")
    venv = dict(os.environ, RUSTUP_HOME=verus_home, RUSTUP_TOOLCHAIN="1.100.1")
    with tempfile.TemporaryDirectory(prefix="catalog-relation-receipts-") as directory:
        work = Path(directory)
        for name in ("ShapeRelationReceipt.tla", "ShapeRelationReceipt.cfg", "earlypresence.cfg", "earlywire.cfg", "verify_relations.rs"):
            shutil.copyfile(HERE / name, work / name)
        for config, code in (("ShapeRelationReceipt", 0), ("earlypresence", 12), ("earlywire", 12)):
            out = run(["java", "-Xmx192m", "-cp", jar, "tlc2.TLC", "-workers", "1", "-metadir", f"states-{config}",
                       "-config", f"{config}.cfg", "ShapeRelationReceipt.tla"], work, wanted=code)
            if code == 0:
                require("6120 states generated, 4584 distinct states found, 0 states left on queue" in out
                        and "No error has been found" in out, "unexpected TLC state/search result")
                model = records(TLC, out)
            else:
                require("Invariant ExactReceipt is violated." in out, f"wrong TLC negative for {config}")

        env["CARGO_TARGET_DIR"] = str(work / "target")
        actual_source = setup_native(work, env)
        args = ["cargo", "test", "--locked", "--offline", "-p", "inventory-core", "--lib", "exact_shape_relation_receipts", "--", "--nocapture"]
        native = records(NATIVE, run(args, work, env=env))
        body = actual_source.read_text()
        marker = "    let element = reference(fields, CatalogKey::Element, count)?;"
        early = "    wire::validation::nested(fields, CatalogKey::ElementWire)?;\n"
        require(body.count(marker) == body.count(early) == 1, "native mutation site drift")
        actual_source.write_text(body.replace(early, "").replace(marker, early + marker))
        bad = run(args, work, wanted=101, env=env)
        require('assertion `left == right` failed' in bad
                and 'left: Err("invalid catalog field JsonName")' in bad
                and ('right: Err("invalid catalog reference or code")' in bad
                     or re.search(r'right: Err\("invalid catalog field (Element|MapKey|MapValue)"\)', bad)),
                "native early-wire negative failed for the wrong reason")

        verified = run([verus, "--compile", "verify_relations.rs"], work, env=venv)
        require("1 verified, 0 errors" in verified, "expected positive Verus obligations")
        projected = records(NATIVE, run([work / "verify_relations"], work, env=venv))
        src = (work / "verify_relations.rs").read_text()
        old = "    if bad_e { return 5; }\n"
        entry = "    if e == 2 { return 1; }"
        require(src.count(old) == src.count(entry) == 1, "Verus mutation site drift")
        (work / "early_wire_verus.rs").write_text(src.replace(old, "", 1).replace(entry, old + entry, 1))
        bad = run([verus, "early_wire_verus.rs"], work, wanted=1, env=venv)
        require("postcondition not satisfied" in bad and "0 verified, 1 errors" in bad,
                "wrong Verus negative")
        require(native == model == projected, "native, TLC and proved executable Verus projection differ")
        print("1536 bidirectional typed receipts; TLC 4584 distinct, 6120 generated; 51 locked crate identities.")
        print("Expected failures: TLC early-presence and early-wire, exact native and Verus early-wire.")


if __name__ == "__main__":
    main()
