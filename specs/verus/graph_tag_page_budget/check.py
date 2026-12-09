#!/usr/bin/env python3
"""Cross-check actual Rust stream receipts, a bounded TLC model, and Verus."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "crates/engine/src/inventory/projection/runner/tag_pages.rs"
CALLER = SOURCE.parents[1] / "runner.rs"
FILES = {
    SOURCE: "e80bf6cc023c5c80bb94fccbfc638f04cae1a1ff61e7be7ef9816298519a0c32",
    CALLER: "c125a2a0115d922bce1a1aa78b2a27da38b316e5f2b6f2e6cc7409e1bfa52f4b",
}
MUTATIONS = {
    "debit-first": ("CorrectTerminal", '            if done {\n                return Ok(None);\n            }\n            let remaining = remaining_pages(remaining)?;', '            let remaining = remaining_pages(remaining)?;\n            if done {\n                return Ok(None);\n            }'),
    "extra-fetch": ("CallLimit", "let remaining = remaining_pages(remaining)?;", "let remaining = remaining_pages(remaining).unwrap_or(0);"),
    "drop-last": ("EveryFetchedPageEmitted", "Ok::<_, EntryError>(Some((page.tags,", "Ok::<_, EntryError>(Some((if remaining == 0 { Vec::new() } else { page.tags },"),
}
TLC_RECEIPT = re.compile(r'^<<"TAG_RECEIPT", (\d+), (\d+), (\d+), (\d+), "(ok|bound)">>$', re.M)


def require(pred, reason):
    if not pred:
        raise SystemExit(reason)


def run(args, cwd, env=None, accept=(0,)):
    run_result = subprocess.run(
        args, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, timeout=180,
    )
    require(run_result.returncode in accept, f"{args[0]} failed ({run_result.returncode}):\n{run_result.stdout}")
    return run_result.stdout


def receipts(output):
    rows = output.splitlines()
    require(all(re.fullmatch(r"\d+,\d+,\d+,\d+,(?:ok|bound)", row) for row in rows), f"unexpected receipt: {output}")
    require(len(rows) == len(set(rows)), "duplicated receipt")
    return sorted(rows)


def lock_entries(path):
    return {
        (p["name"], p["version"], p.get("source"), p["checksum"])
        for p in tomllib.loads(path.read_text())["package"] if "checksum" in p
    }


def replace_once(text, old, new):
    require(text.count(old) == 1, f"expected one mutation site: {old}")
    return text.replace(old, new, 1)


def main():
    jar = Path(os.environ["TLC_JAR"]).resolve()
    verus = Path(os.environ["VERUS_BIN"]).resolve()
    for file, digest in FILES.items():
        require(hashlib.sha256(file.read_bytes()).hexdigest() == digest, f"re-review exact source: {file}")
    require(hashlib.sha256(jar.read_bytes()).hexdigest() ==
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b", "unexpected TLC jar")
    for binary, digest in (
        (verus, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8"),
        (verus.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900"),
    ):
        require(hashlib.sha256(binary.read_bytes()).hexdigest() == digest, f"unexpected verifier: {binary}")
    production_bound = re.findall(r"const MAX_REBUILD_PAGES: usize = ([\d_]+);", CALLER.read_text())
    require(production_bound == ["10_000"], "re-review production budget")
    source = SOURCE.read_text()
    with tempfile.TemporaryDirectory(prefix="projection-tag-proof-") as temp:
        work = Path(temp)
        shutil.copyfile(HERE / "TagPageBudget.tla", work / "TagPageBudget.tla")
        for config in ("positive", *MUTATIONS):
            shutil.copyfile(HERE / f"{config}.cfg", work / f"{config}.cfg")
            log = run(
                ["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                 "-metadir", str(work / f"tlc-{config}"), "-config", f"{config}.cfg",
                 "TagPageBudget.tla"], work, accept=(0,) if config == "positive" else (12,),
            )
            if config == "positive":
                require("68 states generated, 52 distinct states found, 0 states left on queue" in log, log)
                model = receipts("\n".join(",".join(row) for row in TLC_RECEIPT.findall(log)))
                require(len(model) == 16, "incomplete TLC receipt projection")
                print("TLC: 52 distinct states, 16 terminal receipts")
            else:
                require(f"Error: Invariant {MUTATIONS[config][0]} is violated." in log, log)
                print(f"TLC rejects {config}: {MUTATIONS[config][0]}")

        verifier_env = dict(os.environ)
        verifier_env.pop("RUSTUP_TOOLCHAIN", None)
        verifier_env["RUSTUP_HOME"] = os.environ["VERUS_RUSTUP_HOME"]
        decision = (HERE / "decision.rs").read_text()
        log = run([str(verus), "--compile", "-o", str(work / "decision"),
                   str(HERE / "decision.rs")], work, verifier_env)
        require(re.search(r"verification results:: [1-9]\d* verified, 0 errors", log), log)
        verified = receipts(run([str(work / "decision")], work))
        for fault, old, new in (
            ("debit-first", "if done {\n        Action::End", "if done && remaining > 0 {\n        Action::End"),
            ("extra-fetch", "Action::Bound\n    } else", "Action::Fetch(0)\n    } else"),
            ("wrong-debit", "Action::Fetch(remaining - 1)", "Action::Fetch(remaining)"),
        ):
            mutant = work / "mutant.rs"
            mutant.write_text(replace_once(decision, old, new))
            log = run([str(verus), str(mutant)], work, verifier_env, accept=(1,))
            require("postcondition not satisfied" in log, f"{fault}: {log}")
            print(f"Verus rejects {fault}: contract postcondition")
        require(len(verified) == 19, "incomplete Verus receipts")

        project = work / "native"
        src = project / "src"
        src.mkdir(parents=True)
        shutil.copyfile(HERE / "native.rs", src / "main.rs")
        (src / "tag_pages.rs").write_text(source)
        (project / "Cargo.toml").write_text(
            '[package]\nname = "tag-page-proof"\nversion = "0.1.0"\nedition = "2024"\n'
            '[dependencies]\nfutures-util = "=0.3.34"\n'
        )
        shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
        run(["cargo", "update", "--offline", "--workspace"], project)
        locked = lock_entries(project / "Cargo.lock")
        require(bool(locked) and locked <= lock_entries(ROOT / "Cargo.lock"), "dependency drift")
        print(f"Native: {len(locked)} exact lock identities")

        def native(budget, accept=(0,)):
            (src / "budget.rs").write_text(f"const MAX_REBUILD_PAGES: usize = {budget};\n")
            return run(["cargo", "run", "--quiet", "--offline", "--locked"], project, accept=accept)

        native_bounded = receipts("".join(native(n) for n in range(4)))
        native_exact = receipts(native(production_bound[0]))
        require(native_bounded == model, "native/TLC receipt difference")
        require(sorted(native_bounded + native_exact) == verified, "native/Verus receipt difference")
        require(native_exact == [
            "10000,10000,10000,10000,ok", "10000,10001,10000,10000,bound", "10000,9999,9999,9999,ok"
        ], "incorrect production-budget receipts")

        for fault, (_, old, new) in MUTATIONS.items():
            (src / "tag_pages.rs").write_text(replace_once(source, old, new))
            log = native(1, accept=(0, 101))
            if fault == "debit-first":
                require("1,1,1,1,bound" in log, log)
            elif fault == "extra-fetch":
                require("1,2,2,2,ok" in log, log)
            else:
                require("unexpected stream output: Ready(Some(Ok([])))" in log, log)
            print(f"Native rejects {fault}: expected receipt discrepancy")
        print("16 TLC/Verus/native receipts match; 3 production-budget Verus/native receipts match.")
        for line in native_exact:
            print(line)


if __name__ == "__main__":
    main()
