import ast
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

spec = Path(__file__).resolve().parent
protocol = spec.parents[2] / "crates/cmdb-ui/src/worker/protocol.rs"
with tempfile.TemporaryDirectory(prefix="ui-revision-proof.") as work:
    def run(argv, expected=0, env=None):
        output = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, check=False, cwd=work, env=env, timeout=40)
        if output.returncode != expected:
            raise SystemExit(f"{argv[0]} exit {output.returncode}; expected {expected}\n{output.stdout}")
        return output.stdout

    def require(cond, reason):
        if not cond:
            raise SystemExit(reason)

    def verified_binary(variable, sha):
        path = Path(os.environ[variable]).resolve()
        require(hashlib.sha256(path.read_bytes()).hexdigest() == sha, variable + " SHA mismatch")
        return str(path)

    def parse_receipts(output):
        ordered = [ast.literal_eval("["+line[2:-2]+"]")
                   for line in output.splitlines() if line.startswith('<<"') and line.endswith('>>')]
        return {"|".join(map(str, receipt)) for receipt in ordered}

    jar = verified_binary("TLA2TOOLS_JAR", "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")
    verifier = verified_binary("VERUS_BIN", "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    require(hashlib.sha256(Path(verifier).with_name("rust_verify").read_bytes()).hexdigest() ==
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
            "Verus rust_verify SHA mismatch")
    for name in ("exact.py", "proof.py", "receipt.verus.template", "UiRevisionAdmission.tla",
                 "normal.cfg", "saturation.cfg", "both.cfg", "reach.cfg"):
        shutil.copyfile(spec/name,Path(work)/name)
    env = dict(os.environ, UI_REVISION_PROTOCOL_RS=str(protocol))
    run(["python3","exact.py"],env=env)
    run(["python3","proof.py"],env=env)
    require(run(["rustc","--version"]).startswith("rustc 1.100.0 "), "wrong native compiler")
    for arm in ("exact","mutant"):
        run(["rustc","--edition","2024",arm+".rs","-o",arm])
    normal = run(["java","-Xmx192m","-jar",jar,"-workers","1","-config","normal.cfg",
                  "-metadir","states-normal","UiRevisionAdmission.tla"])
    require("31 states generated, 10 distinct states found" in normal, "TLC state census changed")
    require("No error has been found" in normal, "TLC no-error receipt missing")
    tla = parse_receipts(normal)
    native = run(["./exact"]).splitlines()
    require(len(native)==len(tla)==30 and set(native)==tla,
            "native/TLC receipt mismatch "+str(set(native)^tla))
    boundary = {x for x in tla if x.split("|")[1] == "3"}
    require(len(boundary) == 12, "exhaustion not reached for all page/operation tuples")
    mutant = set(run(["./mutant"]).splitlines())
    require(len(mutant)==30 and len(mutant ^ tla)==24 and
            (tla - mutant)==boundary,
            "saturation fault was not caught on exactly the 12 exhaustion transitions")
    for mode, failure in (("saturation","Parity"),("both","Parity"),
                          ("reach","ReachExhaustedWithDifferentPage")):
        counter = run(["java","-Xmx192m","-jar",jar,"-workers","1","-config",mode+".cfg",
                       "-metadir","states-"+mode,"UiRevisionAdmission.tla"],12)
        require(re.search(r"Invariant "+failure+r" is violated",counter), "wrong TLC violation")
    verus_env = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"],RUSTUP_TOOLCHAIN="1.100.1")
    checked = run([verifier,"--compile","receipt.rs"],env=verus_env)
    require("1 verified, 0 errors" in checked, "positive proof count changed")
    verus = run(["./receipt"]).splitlines()
    require(len(verus)==len(tla)==30 and set(verus)==tla and native==verus,
            "native/TLC/Verus receipt mismatch")
    denied = run([verifier,"receipt_mutant.rs"],1,env=verus_env)
    require("postcondition not satisfied" in denied and "0 verified, 1 errors" in denied
            and "serial == u64::MAX ==> (!r.ok" in denied, "wrong Verus mutation failure")
    print("30 native/TLC/Verus receipts identical; 12 exhaustion regressions caught; 3 TLC controls; 1 Verus proof")
