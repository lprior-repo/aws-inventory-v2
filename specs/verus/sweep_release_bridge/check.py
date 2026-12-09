"""Bind the extracted post-release match to reached TLC states and a Verus proof."""
from collections import Counter
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODULE = "SweepReleaseReceipt"
TLA = ROOT / "specs/tla/sweep_release_receipt"
API = "inventory_engine::limiter::ApiError"


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def run(args, cwd, expected=0):
    result = subprocess.run(args, cwd=cwd, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=120, check=False)
    require(result.returncode == expected, f"{args[0]} exited {result.returncode}\n{result.stdout}")
    return result.stdout


def extract():
    path = ROOT / "crates/sweep/src/execution/draining/settlement.rs"
    expression, = re.findall(r'phase: "lease release",\n        \}\)\?\?;\n    (match result \{.*?\n    \})\n\}', path.read_text(), re.S)
    print("post-release expression SHA-256:", hashlib.sha256(expression.encode()).hexdigest())
    declaration = (ROOT / "crates/sweep/src/lib.rs").read_text()
    sweep_error = declaration.split("pub enum SweepError {", 1)[1].split("\n}", 1)[0]
    require(f"Api(#[from] {API})" in sweep_error, "production ApiError conversion changed")
    return expression.replace(f"{API}::", "ApiError::")


def from_tlc(cwd):
    for name in (f"{MODULE}.tla", "Production.cfg"):
        shutil.copy(TLA / name, cwd)
    result = run(["java", "-Xmx192m", "-cp", os.environ["TLA2TOOLS_JAR"], "tlc2.TLC",
                  "-workers", "1", "-config", "Production.cfg",
                  "-dump", "dot,actionlabels", "states.dot", MODULE], cwd)
    require("Model checking completed. No error has been found." in result, result)
    labels = re.findall(r'\[label="(.*?)",tooltip=', (cwd / "states.dot").read_text())
    selected = []
    for row in labels:
        fields = {key: (quoted, bare) for key, quoted, bare in re.findall(r'(\w+) = (?:\\"(\w+)\\"|(TRUE|FALSE|\d+))', row)}
        # Dict values select either the quoted word or the Boolean/integer.
        if not all(k in fields for k in ("phase", "cancelled", "attempts", "first", "work", "output")):
            continue
        values = {k: quoted or bare for k, (quoted, bare) in fields.items()}
        if (values["phase"], values["cancelled"], values["attempts"], values["first"]) == ("Done", "TRUE", "2", "Ok"):
            selected.append((values["work"], values["output"]))
    require(sorted(Counter(selected).values()) == [4, 4, 4, 4],
            f"Expected four reached release cases per category; got {Counter(selected)}")
    print(next(line for line in result.splitlines() if "0 states left on queue" in line))
    return set(selected), len(selected)


def native(cwd, expression, expected_exit=0):
    path = cwd / "native.rs"
    path.write_text((HERE / "native.rs.in").read_text().replace("PRODUCTION_MATCH", expression))
    run(["rustc", "--edition=2024", "-Dwarnings", str(path), "-o", "native"], cwd)
    return run([str(cwd / "native")], cwd, expected=expected_exit)


def verus(cwd, expression, expected_exit=0):
    token = "ApiError::Cancelled.into()"
    require(expression.count(token) == 1, "production conversion expression changed")
    body = expression.replace(token, "SweepError::Api(ApiError::Cancelled)")
    path = cwd / "prove.rs"
    path.write_text((HERE / "proof.rs.in").read_text().replace("PRODUCTION_MATCH", body))
    result = run([os.environ["VERUS_BIN"], str(path)], cwd, expected=expected_exit)
    require("postcondition not satisfied" in result if expected_exit else
            re.search(r"verification results::\s+1 verified, 0 errors", result), result)
    print(next(line for line in result.splitlines() if "verification results::" in line))


def categories(output):
    return set(tuple(x.split(",")) for x in output.splitlines() if "," in x)


def main():
    expression = extract()
    with tempfile.TemporaryDirectory(prefix="sweep-receipt-") as temp:
        cwd = Path(temp)
        expected, reached = from_tlc(cwd)
        output = native(cwd, expression)
        require(categories(output) == expected and len(expected) == 4, "native category mismatch")
        print(f"Two-way match over {len(expected)} categories from {reached} reached states")
        verus(cwd, expression)
        for label, old, new, witness, changed_pairs in (
            ("API timeout mistaken for cancellation", "Err(SweepError::Api(ApiError::Cancelled))",
             "Err(SweepError::Api(ApiError::Cancelled | ApiError::Timeout))",
             "Err(Api(Timeout))", {("WorkError", "Cancelled")}),
            ("operation error payload overwritten", "Err(error) => Err(error),",
             'Err(SweepError::Operation(_)) => Err(SweepError::Operation("first")),\n        Err(error) => Err(error),',
             'Err(Operation("second"))', set()),
        ):
            require(expression.count(old) == 1, f"cannot apply {label}")
            changed = expression.replace(old, new)
            output = native(cwd, changed, 2)
            mismatches = re.findall(r"^typed receipt mismatch: (.*)$", output, re.M)
            require(mismatches == [witness], output)
            require(categories(output) ^ expected == changed_pairs, f"wrong category delta: {label}")
            print(f"Caught: {label}")
            verus(cwd, changed, 1)


if __name__ == "__main__":
    main()
