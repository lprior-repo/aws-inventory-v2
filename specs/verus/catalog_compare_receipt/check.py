"""Bind the actual lock-owned Compare action to native real-file and Verus receipts."""
from pathlib import Path
import hashlib
import os
import re
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODEL = ROOT / "specs/tla/catalog_file_publication/CatalogFilePublication.tla"
PUBLISH = ROOT / "crates/catalog-tool/src/smithy/fields/publish.rs"
FIELDS = PUBLISH.parent.parent / "fields.rs"
NAMES = {"Missing": 0, "Initial": 1, "A": 2, "B": 3,
         "Changed": 0, "Unchanged": 1, "Written": 2}


def check(ok, message):
    if not ok:
        raise SystemExit(message)


def pin(path, digest):
    check(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"source/tool drift: {path}")
    return path


def run(command, work, expected=0, env=None):
    ret = subprocess.run(command, cwd=work, env=env, capture_output=True, text=True, timeout=100)
    full = ret.stdout + ret.stderr
    check(ret.returncode == expected, f"expected exit {expected}, got {ret.returncode}: {command}\n{full}")
    return full


def replace_once(source, original, patched):
    check(source.count(original) == 1, "mutation marker drift")
    return source.replace(original, patched)


def native_table(output):
    rows = set(re.findall(r"(?m)^RECEIPT ([23] [0-3] [0-3] [0-2])$", output))
    check(len(rows) == 32, "wrong native/Verus table cardinality")
    return rows


def main():
    pin(PUBLISH, "e4cf28b5e88bc6a06975d869f6bc6188cca2bc4757118cce248cee839c9d3a4d")
    pin(FIELDS, "136fafedbbe7656ee6f496f4425ca3742840dc7150fffb8d5968ad942ea965fc")
    pin(MODEL, "c3b883c3b8be34aad0efac583b97eb132fff136d380a6289ef7c6a5da2afe631")
    jar = pin(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),
              "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    verus = pin(Path(os.environ["VERUS_BIN"]).resolve(),
                "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    pin(verus.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    venv = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
    source = PUBLISH.read_text()
    field = FIELDS.read_text()
    snap_start = field.index("#[derive(Debug)]\nenum Snapshot")
    snap_end = field.index("\nstruct PreparedRegistry", snap_start)
    limit_start = field.index("fn registry_too_large(")
    limit_end = field.index("\nfn prepare_registry(", limit_start)
    with tempfile.TemporaryDirectory(prefix="comparison-receipt-") as d:
        work = Path(d)
        for n in ("CompareReceipt.tla", "CompareReceipt.cfg", "native.rs", "compare_verus.rs"):
            shutil.copy(HERE / n, work)
        shutil.copy(MODEL, work)
        shutil.copy(PUBLISH, work / "publisher.rs")
        (work / "field_helpers.rs").write_text(field[snap_start:snap_end] + field[limit_start:limit_end])
        command = ["java", "-Xmx192m", "-cp", jar, "tlc2.TLC", "-workers", "1",
                   "-config", "CompareReceipt.cfg", "CompareReceipt"]
        ret = run(command, work)
        check("No error has been found" in ret, "TLC positive did not complete")
        model = {" ".join(str(NAMES[x]) for x in row)
                 for row in re.findall(r'<<"RECEIPT", "(A|B)", "(Missing|Initial|A|B)", "(Missing|Initial|A|B)", "(Changed|Unchanged|Written)">>', ret)}
        check(len(model) == 32, f"wrong TLC cardinality {len(model)}")
        check(run(["rustc", "--version"], work).startswith("rustc 1.100.0 "), "native Rust pin mismatch")
        run(["rustc", "--edition=2024", "native.rs", "-o", "native"], work)
        (work / "files").mkdir()
        native = native_table(run([work / "native", work / "files"], work))
        verify = [verus, "--compile", "-o", "proved", "compare_verus.rs"]
        check("1 verified, 0 errors" in run(verify, work, env=venv), "Verus positive missing")
        proved = native_table(run([work / "proved"], work))
        check(native == model == proved, "Rust, TLA and compiled Verus receipt sets differ")

        early = """    let result = compare_snapshot(path, original, limit)
        .and_then(|()| publish_locked(path, &temporary, &mut file, original, bytes));"""
        faulty = """    let result = if original == Some(bytes) {
        Ok(Publication::Unchanged)
    } else {
        compare_snapshot(path, original, limit)
            .and_then(|()| publish_locked(path, &temporary, &mut file, original, bytes))
    };"""
        (work / "publisher.rs").write_text(replace_once(source, early, faulty))
        run(["rustc", "--edition=2024", "native.rs", "-o", "bad-native"], work)
        (work / "bad-files").mkdir()
        evidence = run([work / "bad-native", work / "bad-files"], work, 1)
        check('bad publication outcome Ok(())' in evidence, "native mutation rejected for wrong reason")

        (work / MODEL.name).write_text(replace_once(
            MODEL.read_text(),
            'IF snapshot[w] # destination /\\ ~AllowStaleRename THEN "Changed"\n           ELSE IF snapshot[w] = w THEN "Unchanged" ELSE "Written"',
            'IF snapshot[w] = w THEN "Unchanged"\n           ELSE IF snapshot[w] # destination /\\ ~AllowStaleRename THEN "Changed" ELSE "Written"'))
        failed = run([*command, "-metadir", "mutant-states"], work, 12)
        check("Invariant UnchangedOnlyAfterMatchingSnapshot is violated" in failed, "wrong TLC mutation failure")

        v = work / "compare_verus.rs"
        v.write_text(replace_once(v.read_text(),
            'if snapshot != destination { 0 }\n    else if snapshot == writer { 1 }',
            'if snapshot == writer { 1 }\n    else if snapshot != destination { 0 }'))
        failed = run([verus, v], work, 1, env=venv)
        check("postcondition not satisfied" in failed and "0 verified, 1 errors" in failed, "wrong Verus mutation failure")
        print("32 exact real-file Rust/TLC/compiled Verus comparison receipts; stale-before-no-op negative rejected in all three.")
        for line in ret.splitlines():
            if "distinct states found, 0 states left" in line:
                print(line)


if __name__ == "__main__":
    main()
