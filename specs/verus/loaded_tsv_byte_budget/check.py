#!/usr/bin/env python3
"""Check the exact source guard against the TLA+ bounded decision table and Verus."""
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
MODEL = ROOT / "specs/tla/ui_loaded_tsv"
WORKFLOWS = ROOT / "crates/cmdb-ui/src/workflows.rs"
JAR_SHA256 = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
TRACE = re.compile(r'<<"TSV_BYTE_GUARD",\s*(\d+),\s*(\d+),\s*(\d+),\s*(TRUE|FALSE)>>')
CONFIGS = ("ByteGuardTrace.cfg", "ByteGuardExactFillTrace.cfg")
SOURCE_BODY_SHA256 = "07c8c2e1ac88334cde594437f8ab46a4465158d99c8c9cce072601ac49fe8baa"

def read(path):
    data = path.read_bytes()
    if len(data) > 262_144:
        raise ValueError(f"oversized proof input: {path.name}")
    return data.decode()

def fingerprint(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def invoke(command, cwd, timeout=90):
    return subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, timeout=timeout, check=False)

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def extract_guard(source):
    entry = re.findall(
        r"pub fn export_loaded_tsv_bounded\(rows: &\[Row\], max_bytes: usize\)"
        r" -> \(String, usize\) \{([\s\S]+?)\n\}",
        source,
    )
    require(len(entry) == 1, "missing or ambiguous production function; review adapter")
    require(hashlib.sha256(entry[0].encode()).hexdigest() == SOURCE_BODY_SHA256,
            "production function body changed; review and re-pin the adapter")
    guards = re.findall(
        r"(?m)^        if (s\.len\(\)\.saturating_add\(line\.len\(\)\) [><=]+ max_bytes)"
        r" \{\n            break;\n        \}",
        entry[0],
    )
    require(len(guards) == 1, "missing/ambiguous production guard; review adapter")
    return guards[0]

def tlc_table(java, jar, work, cfg):
    run_dir = work / cfg.removesuffix(".cfg")
    run_dir.mkdir()
    for name in ["LoadedClipboard.tla", cfg]:
        shutil.copyfile(MODEL / name, run_dir / name)
    receipt = invoke([java, "-Xmx192m", "-cp", jar, "tlc2.TLC", "-workers", "1",
                      "-config", cfg, "LoadedClipboard"], run_dir)
    require(receipt.returncode == 0 and "No error has been found" in receipt.stdout,
            f"TLC did not complete {cfg}:\n{receipt.stdout[-5000:]}")
    states = re.findall(r"(\d+) distinct states found", receipt.stdout)
    require(bool(states), f"{cfg} has no state count")
    cases = {}
    for before, line, cap, stop in TRACE.findall(receipt.stdout):
        key = (int(before), int(line), int(cap))
        result = stop == "TRUE"
        require(cases.setdefault(key, result) == result, f"inconsistent TLC result {key}")
    require(bool(cases), f"no guard executions observed for {cfg}")
    print(f"TLC {cfg}: {states[-1]} distinct; {len(cases)} exact guard inputs")
    return cases

def build_native(guard, cases, work, rustc, name):
    src = work / (name + ".rs")
    binary = work / name
    src.write_text(
        """fn reject(s: &str, line: &str, max_bytes: usize) -> bool { GUARD }
fn main() {
    for (before, len, cap) in INPUTS {
        let accepted = reject(&"x".repeat(before), &"x".repeat(len), cap);
        println!("{before},{len},{cap},{accepted}");
    }
}
""".replace("GUARD", guard).replace("INPUTS", repr(sorted(cases))))
    result = invoke([rustc, "--edition", "2024", str(src), "-o", str(binary)], work)
    require(result.returncode == 0, f"native build {name} failed:\n{result.stdout}")
    result = invoke([str(binary)], work)
    require(result.returncode == 0, f"native execution {name} failed")
    out = {}
    for line in result.stdout.splitlines():
        a, b, c, answer = line.split(",")
        require(answer in ("true", "false"), "invalid native result")
        out[(int(a), int(b), int(c))] = answer == "true"
    require(out.keys() == cases.keys(), f"{name} missed or introduced a bounded input")
    return out

def prove(guard, work, verus, name, expected_failure=False):
    template = read(HERE / "proof.rs.in")
    require(template.count("/* RUST_GUARD */") == 1, "ambiguous proof-template splice")
    path = work / (name + ".rs")
    path.write_text(template.replace("/* RUST_GUARD */", guard))
    proof = invoke([verus, str(path)], work)
    if expected_failure:
        require(proof.returncode != 0 and "postcondition not satisfied" in proof.stdout
                and re.search(r"verification results::\s+2 verified, 1 errors?", proof.stdout),
                "changed guard did not fail the named Verus postcondition:\n" + proof.stdout)
    else:
        require(proof.returncode == 0 and re.search(r"verification results::\s+3 verified, 0 errors?", proof.stdout),
                "source guard proof failed:\n" + proof.stdout)
    summary = next(line for line in proof.stdout.splitlines() if "verification results::" in line)
    print(summary, fingerprint(path))

def main():
    jar = str(Path(os.environ["TLA2TOOLS_JAR"]).resolve())
    require(fingerprint(Path(jar)) == JAR_SHA256, "unexpected TLC jar checksum")
    verus = str(Path(os.environ["VERUS_BIN"]).resolve())
    rustc = shutil.which("rustc")
    java = shutil.which("java")
    require(rustc and java, "native rustc and Java are required")
    vc = invoke([verus, "--version"], ROOT)
    require(vc.returncode == 0 and "Version: 0.2026.12.06.d8ac11a" in vc.stdout
            and "1.100.1-x86_64-unknown-linux-gnu" in vc.stdout, "unexpected Verus/toolchain version")
    source = WORKFLOWS
    guard = extract_guard(read(source))
    require(guard == "s.len().saturating_add(line.len()) > max_bytes",
            "the compared production guard moved or changed; review this bridge")
    for path in [source, MODEL / "LoadedClipboard.tla", *(MODEL / cfg for cfg in CONFIGS),
                 HERE / "proof.rs.in"]:
        print(fingerprint(path), path.relative_to(ROOT))
    with tempfile.TemporaryDirectory(prefix="inventory-tsv-proof-") as tmp:
        work = Path(tmp)
        cases = {}
        for cfg in CONFIGS:
            table = tlc_table(java, jar, work, cfg)
            require(not (cases.keys() & table.keys()), "trace profiles overlap unexpectedly")
            cases.update(table)
        exact_fill = {x for x, stop in cases.items() if x[0] + x[1] == x[2] and not stop}
        require(bool(exact_fill), "the exact-fill boundary is untested")
        native = build_native(guard, cases, work, rustc, "native_guard")
        require(cases == native, "TLA and native truth tables differ")
        mutant = guard.replace(" > ", " >= ")
        other = build_native(mutant, cases, work, rustc, "inclusive_mutant")
        differences = {key for key in cases if other[key] != cases[key]}
        require(differences == exact_fill, f"inclusive guard mutation not caught: {differences}")
        prove(guard, work, verus, "source_guard")
        prove(mutant, work, verus, "inclusive_guard", expected_failure=True)
        print(f"Bijection over {len(cases)} reached guard inputs; exact-fill control {sorted(exact_fill)}")

if __name__ == "__main__":
    main()
