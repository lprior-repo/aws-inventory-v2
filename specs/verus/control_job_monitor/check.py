"""Compare bounded job-monitor receipts from production slices, actual TLC, and compiled Verus."""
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
MODEL = ROOT / "specs/tla/control_job_monitor"
RUST = ROOT / "crates/fleet/src/service"
PINS = {
    "monitor.rs": "3eba15a8fb4fa7388feaa65db5edde53d9caadf01e036036263f80faadd3e741",
    "execution.rs": "0a6cfa915d09d529a29345be081b2716116aecc4da666b6e0862de9302550935",
}
EXPECTED = {
    0: (0, 1, 0, 0), 1: (0, 0, 0, 0), 2: (0, 1, 1, 0),
    3: (1, 0, 1, 0), 4: (1, 0, 0, 0), 5: (1, 0, 1, 0),
    6: (1, 1, 1, 1), 7: (1, 1, 1, 2),
}
MUTANTS = {
    "AbortFirst": ({0}, "DoneWins"),
    "InterruptQuery": ({5, 6, 7}, "PollSettles"),
}
DONE = "            ()=done.cancelled()=>return Ok(()),\n"
ABORT = "            ()=abort.cancelled()=>{cancel.cancel();return Ok(());}\n"
QUERY = "if bounded(&store,store.cancellation_requested(&claim)).await? {"


def require(valid, detail):
    if not valid:
        raise RuntimeError(detail)


def checked(path, expected):
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == expected, f"pin mismatch: {path.name}")
    return data


def replace(source, old, new):
    require(source.count(old) == 1, f"source extractor or control drift: {old}")
    return source.replace(old, new)


def span(source, start, end):
    require(source.count(start) == source.count(end) == 1, (start, end))
    a, b = source.index(start), source.index(end)
    require(a < b, (start, end))
    return source[a:b]


def program():
    checked(RUST / "execution.rs", PINS["execution.rs"])
    s = checked(RUST / "monitor.rs", PINS["monitor.rs"]).decode()
    imports = ("use std::future::Future;\n"
               "use inventory_control::{Claim, ControlStore, Error, Result};\n"
               "use tokio_util::sync::CancellationToken;\n\n")
    return (imports + span(s, "pub(super) async fn guarded(", "\n/// Drain")
            + span(s, "pub(super) async fn job(", "\n#[cfg(test)]"))


def run(directory, cmd, code=0, env=None):
    proc = subprocess.run(cmd, cwd=directory, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=85, check=False, env=env)
    require(proc.returncode == code, f"{cmd[0]} exited {proc.returncode}; expected {code}\n{proc.stdout}")
    return proc.stdout


def lock_ids(path):
    pkgs = tomllib.loads(path.read_text())["package"]
    return {(p["name"], p["version"], p["source"], p.get("checksum")) for p in pkgs if "source" in p}


def receipts(output, pattern):
    rows = {}
    for match in re.finditer(pattern, output, re.M):
        i, *values = map(int, match.group(1).split(","))
        require(i not in rows, f"duplicate schedule {i}")
        rows[i] = tuple(values)
    require(rows.keys() == EXPECTED.keys(), f"receipt schedule mismatch: {rows}")
    return rows


def native(cwd, source):
    (cwd / "src/source.rs").write_text(source)
    log = run(cwd, ["cargo", "+1.100.0", "run", "--offline"])
    ids = lock_ids(cwd / "Cargo.lock")
    require(ids and ids <= lock_ids(ROOT / "Cargo.lock"), "reduced dependency lock differs")
    return receipts(log, r"^(\d,\d,\d,\d,\d)$")


def tlc(cwd, jar, cfg):
    log = run(cwd, ["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                    "-config", f"{cfg}.cfg", "ControlJobMonitor"], 0 if cfg == "None" else 12)
    counts = re.search(r"(\d+) states generated, (\d+) distinct states found", log)
    require(counts, log)
    if cfg == "None":
        require(counts.groups() == ("30", "22"), log)
        return receipts(log.replace(", ", ","), r"^<<(\d,\d,\d,\d,\d)>>$")
    invariant = MUTANTS[cfg][1]
    require(f"Error: Invariant {invariant} is violated." in log, log)
    print(f"{cfg}: TLC rejected {invariant}; generated/distinct {counts.groups()}")


def verifier(cwd, executable, source, mutant=False):
    path = cwd / "monitor_verus.rs"
    path.write_text(source)
    env = os.environ.copy()
    if env.get("VERUS_RUSTUP_HOME"):
        env["RUSTUP_HOME"] = env["VERUS_RUSTUP_HOME"]
    env.pop("RUSTUP_TOOLCHAIN", None)
    if mutant:
        log = run(cwd, [str(executable), path.name], 1, env)
        require("postcondition not satisfied" in log, log)
        return None
    log = run(cwd, [str(executable), "--compile", path.name], env=env)
    require("1 verified, 0 errors" in log, log)
    return receipts(run(cwd, [str(cwd / "monitor_verus")]), r"^(\d,\d,\d,\d,\d)$")


def main():
    jar, executable = (Path(os.environ[k]).resolve() for k in ("TLA2TOOLS_JAR", "VERUS_BIN"))
    checked(jar, "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    checked(executable, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    checked(executable.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    rust, verus = program(), (HERE / "monitor_verus.rs").read_text()
    native_mutants = {
        "AbortFirst": replace(rust, DONE + ABORT, ABORT + DONE),
        "InterruptQuery": replace(rust, QUERY, "if tokio::select! { biased; "
            "()=done.cancelled()=>return Ok(()), "
            "r=bounded(&store,store.cancellation_requested(&claim))=>r?, } {"),
    }
    proof_mutants = {
        "AbortFirst": replace(verus, "if done {", "if done && !abort {"),
        "InterruptQuery": replace(verus, "} else if query == 1 {",
            "} else if _late_done { (1, false, false, 0) } else if query == 1 {"),
    }
    with tempfile.TemporaryDirectory(prefix="control-job-monitor-") as scratch:
        cwd = Path(scratch)
        (cwd / "src").mkdir()
        shutil.copyfile(ROOT / "Cargo.lock", cwd / "Cargo.lock")
        shutil.copyfile(HERE / "Cargo.fixture.toml", cwd / "Cargo.toml")
        shutil.copyfile(HERE / "native.rs", cwd / "src/main.rs")
        for path in MODEL.iterdir():
            if path.suffix in (".tla", ".cfg") and "_TTrace_" not in path.name:
                shutil.copyfile(path, cwd / path.name)
        require(native(cwd, rust) == tlc(cwd, jar, "None") == verifier(cwd, executable, verus)
                == EXPECTED, "cross-layer receipt mismatch")
        print("Eight exact receipts match native Tokio, TLC (30 generated/22 distinct) and Verus")
        for name, (keys, _) in MUTANTS.items():
            rows = native(cwd, native_mutants[name])
            require({i for i in rows if rows[i] != EXPECTED[i]} == keys, (name, rows))
            tlc(cwd, jar, name)
            verifier(cwd, executable, proof_mutants[name], mutant=True)
            print(f"{name}: native schedules {sorted(keys)} changed and Verus rejected mutant")


if __name__ == "__main__":
    main()
