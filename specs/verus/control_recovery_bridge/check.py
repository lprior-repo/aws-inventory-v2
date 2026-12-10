"""Compare the actual TLA+ operator with the extracted Rust recovery branch."""
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BRANCH = re.compile(r"let \(state, kind, code\) = (if cancelled \{.*?\n        \});\n        sqlx::query\(\"UPDATE inventory.fleet_control_jobs", re.S)


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def run(args, cwd, expected=0):
    result = subprocess.run(args, cwd=cwd, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=150, check=False)
    if result.returncode != expected:
        raise RuntimeError(f"{args[0]} exited {result.returncode}:\n{result.stdout}")
    return result.stdout


def extract():
    source = ROOT / "crates/control/src/store/lease.rs"
    body = source.read_text().split("async fn recover(", 1)[1].split("pub(super) async fn event(", 1)[0]
    expression, = BRANCH.findall(body)
    token = "i16::from(self.options.spec().max_attempts)"
    require(expression.count(token) == 1, "Rust budget expression moved")
    print("recovery-expression sha256:", hashlib.sha256(expression.encode()).hexdigest())
    return expression.replace(token, "i16::from(max_attempts)")


def decode(output, pattern):
    rows = [tuple(row) for row in re.findall(pattern, output, re.M)]
    require(len(rows) == len(set(row[:3] for row in rows)) == 200,
            f"Expected 200 unique recovery inputs; found {len(rows)} rows")
    return {row[:3]: row[3:] for row in rows}


def native(cwd, expression):
    source = cwd / "native.rs"
    source.write_text('''
#[derive(Clone, Copy)]
enum JobState { Cancelled, Failed, Queued }
impl JobState {
    fn name(self) -> &'static str {
        match self { Self::Cancelled => "cancelled", Self::Failed => "failed", Self::Queued => "queued" }
    }
}
fn decide(cancelled: bool, attempt: i16, max_attempts: u8) -> (JobState, &'static str, Option<&'static str>) {
''' + expression + '''
}
fn main() {
    for cancelled in [false, true] {
        for attempt in 1..=10 {
            for budget in 1..=10 {
                let (state, event, Some(code)) = decide(cancelled, attempt, budget) else {
                    std::process::exit(2);
                };
                println!("{},{attempt},{budget},{},{event},{code}", if cancelled {"TRUE"} else {"FALSE"}, state.name());
            }
        }
    }
}
''')
    run(["rustc", "--edition=2024", "-Dwarnings", str(source), "-o", "native"], cwd)
    return decode(run([str(cwd / "native")], cwd), r"^(TRUE|FALSE),(\d+),(\d+),(\w+),(\w+),(\w+)$")


def proof(cwd, expression, succeeds):
    replacements = {
        'JobState::Cancelled,\n                "recovered_cancelled",\n                Some("cancelled"),': "Outcome::Cancelled",
        'JobState::Failed,\n                "recovery_exhausted",\n                Some("recovery_exhausted"),': "Outcome::Failed",
        'JobState::Queued, "recovered", Some("worker_lost")': "Outcome::Queued",
    }
    projected = expression
    for raw, tag in replacements.items():
        require(projected.count(raw) == 1, f"Production outcome changed: {raw}")
        projected = re.sub(r"\(\s*" + re.escape(raw) + r"\s*\)", tag, projected)
    require('JobState::' not in projected and '"' not in projected, "Incomplete Verus adapter")
    projected = projected.replace("i16::from(max_attempts)", "max_attempts as i16")
    source = cwd / "prove.rs"
    source.write_text('''
use vstd::prelude::*;
verus! {
enum Outcome { Cancelled, Failed, Queued }
fn decide(cancelled: bool, attempt: i16, max_attempts: u8) -> (out: Outcome)
    ensures
        matches!(out, Outcome::Cancelled) == cancelled,
        matches!(out, Outcome::Failed) == (!cancelled && (attempt as int) >= (max_attempts as int)),
        matches!(out, Outcome::Queued) == (!cancelled && (attempt as int) < (max_attempts as int)),
{
''' + projected + '''
}
}
fn main() {}
''')
    result = run([os.environ["VERUS_BIN"], str(source)], cwd, 0 if succeeds else 1)
    require(bool(re.search(r"verification results::\s+1 verified, 0 errors", result))
            if succeeds else ("postcondition not satisfied" in result), result)
    print(result.split("verification results::", 1)[-1].splitlines()[0].strip())


def main():
    expression = extract()
    source = ROOT / "specs/tla/control_job_lifecycle/ControlJobLifecycle.tla"
    with tempfile.TemporaryDirectory(prefix="control-recovery-") as tmp:
        cwd = Path(tmp)
        shutil.copy(source, cwd)
        shutil.copy(HERE / "RecoveryBridge.tla", cwd)
        (cwd / "RecoveryBridge.cfg").write_text("INIT Init\nNEXT Next\nCHECK_DEADLOCK FALSE\n")
        tlc = run(["java", "-Xmx192m", "-cp", os.environ["TLA2TOOLS_JAR"], "tlc2.TLC",
                   "-workers", "1", "-config", "RecoveryBridge.cfg", "RecoveryBridge.tla"], cwd)
        require("Model checking completed. No error has been found." in tlc, tlc)
        expected = decode(tlc, r'^<<\s*"recovery",\s*(TRUE|FALSE),\s*(\d+),\s*(\d+),\s*"(\w+)",\s*"(\w+)",\s*"(\w+)"\s*>>$')
        require(native(cwd, expression) == expected, "Rust and TLC recovery tables differ")
        print(f"Exact two-way Rust/TLC match: {len(expected)} recovery decisions")
        proof(cwd, expression, True)
        controls = (("strict boundary", ">=", ">", ("FALSE", "2", "2")),
                    ("equality only", ">=", "==", ("FALSE", "2", "1")),
                    ("exhaustion wins on cancel", "if cancelled {",
                     "if cancelled && attempt < i16::from(max_attempts) {", ("TRUE", "2", "2")))
        for name, old, new, witness in controls:
            require(expression.count(old) == 1, f"Cannot apply control: {name}")
            changed = expression.replace(old, new)
            actual = native(cwd, changed)
            require(actual.keys() == expected.keys() and actual[witness] != expected[witness],
                    f"Missed mismatch for {name} at {witness}")
            print(f"Rejected {name}: {witness}")
            proof(cwd, changed, False)


if __name__ == "__main__":
    main()
