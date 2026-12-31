"""Run pinned native, TLC, and Verus evidence for one fixed unwind schedule."""
import hashlib
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pinned_inputs as pins

import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODEL = ROOT / "specs/tla/fleet_worker_unwind"
SOURCES = {
    "parallel.rs": "9092fcc324f7d9747d95f2d55f4e02d27098a6760a8abb8b3b0dddb51d8b961a",
    "orchestration.rs": "de0bfd86d621f8e182c1fa510e260095f30ba4c5aa3c5506a4b3167ed6023a2e",
    "orchestration/deadline.rs": "06c54ae215c87458778cc0d2377184db4c5888b6fdf528db756e2ffc1e41d5dd",
}
TLC_HASH = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"


def check(ok, message):
    if not ok:
        raise SystemExit(message)


def exact(path, digest):
    check(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"source/tool drift: {path}")


def run(argv, cwd, expected=0, env=None):
    result = subprocess.run(argv, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=150, check=False)
    check(result.returncode == expected, f"{argv} -> {result.returncode}\n{result.stdout}")
    return result.stdout


def native_result(text):
    rows = re.findall(r"^FLEET_UNWIND_RECEIPT (true|false) (true|false) (true|false)$",
                      text, re.MULTILINE)
    check(len(rows) == 1, "missing or nonunique native receipt")
    return tuple(v == "true" for v in rows[0])


def tla_result(text):
    matched = text.rsplit("State ", 1)[-1]
    fields = []
    for key in ("sawInRunner", "extraRunner", "outcome"):
        value = re.search(r"^/\\ "+key+r' = (TRUE|FALSE|"Panicked")$', matched, re.MULTILINE)
        check(value is not None, f"missing terminal TLC receipt field: {key}")
        fields.append(value.group(1) in {"TRUE", '"Panicked"'})
    return tuple(fields)


def lock_ids(path):
    return {(x["name"], x["version"], x["source"], x["checksum"])
            for x in tomllib.loads(path.read_text())["package"] if "checksum" in x}


def verify():
    tlc = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    verus = str(Path(os.environ["VERUS_BIN"]).resolve())
    exact(tlc, TLC_HASH)
    venv = pins.verus_env(verus)
    native_toolchain = run(["rustc", "--version"], ROOT)
    check(native_toolchain.startswith("rustc 1.100.0 "), "native Rust pin mismatch")
    verus_toolchain = run([verus, "--version"], ROOT, env=venv)
    check("Version: 0.2026.12.06.d8ac11a" in verus_toolchain
          and "Toolchain: 1.100.1-x86_64-unknown-linux-gnu" in verus_toolchain,
          "Verus release or Rust pin mismatch")
    with tempfile.TemporaryDirectory(prefix="fleet-worker-unwind-") as temp:
        work = Path(temp)
        for source, digest in SOURCES.items():
            original = ROOT / "crates/fleet/src" / source
            exact(original, digest)
            copy = work / "src" / source
            copy.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(original, copy)
        for source in ("lib.rs", "unwind.rs"):
            shutil.copyfile(HERE / source, work / "src" / source)
        shutil.copyfile(HERE / "fixture.toml", work / "Cargo.toml")
        shutil.copyfile(ROOT / "Cargo.lock", work / "Cargo.lock")
        shutil.copytree(ROOT / "crates/fleet-core", work / "fleet-core")
        (work / "sweep/src").mkdir(parents=True)
        (work / "sweep/Cargo.toml").write_text(
            '[package]\nname = "inventory-sweep"\nversion.workspace = true\n'
            'edition.workspace = true\n[lints]\nworkspace = true\n')
        (work / "sweep/src/lib.rs").write_text(
            'pub struct BucketLimit { pub bucket: String, pub throttles: u64, pub requests: u64 }\n')
        run(["cargo","metadata","--offline","--format-version","1"],work)
        ids=lock_ids(work / "Cargo.lock")
        check(bool(ids) and not ids-lock_ids(ROOT / "Cargo.lock"), "fixture dependency drift")
        print(f"{len(ids)} exact registry lock identities")
        command=["cargo","test","--locked","--offline","later_worker_unwind","--","--nocapture"]
        positive=native_result(run(command,work))
        parallel=work / "src/parallel.rs"
        old='if self.armed {\n            self.cancel.cancel();\n        }'
        text=parallel.read_text()
        check(text.count(old)==1,"native mutation must match exactly once")
        parallel.write_text(text.replace(old,"let _unused = (self.armed, &self.cancel);"))
        failure=run(command,work,101)
        check("\nguard cancellation never observed before earlier worker join\n" in failure,
              "native mutant failed for another reason")
        negative=native_result(failure)
        m=work/"model"
        shutil.copytree(MODEL,m)
        traces={}
        for cfg, inv, depth in [
            ("Production",None,9),("NoGuard","BeforeJoined",5),
            ("NoGuardLaunch","NoExtraRunner",6),("Reach","Witness",9),
            ("ReachFault","MutantTerminalWitness",9),
        ]:
            output=run(["java","-Xmx192m","-jar",str(tlc),"-workers","1",
                        "-config",f"{cfg}.cfg","FleetWorkerUnwind.tla"],m,12 if inv else 0)
            if inv:
                check(f"Error: Invariant {inv} is violated." in output,
                      f"wrong failure for {cfg}\n{output}")
            check(f"The depth of the complete state graph search is {depth}." in output
                  and f"{depth} distinct states found" in output, f"count drift: {cfg}")
            traces[cfg]=output
        check(positive==tla_result(traces["Reach"])==(True,False,True),
              "native/model production receipt mismatch")
        check(negative==tla_result(traces["ReachFault"])==(False,True,True),
              "native/model guard-off receipt mismatch")
        source=(HERE/"receipt.rs").read_text()
        (work/"receipt.rs").write_text(source)
        proof=run([verus,"--compile","-o","receipt","receipt.rs"],work,env=venv)
        check("2 verified, 0 errors" in proof,"missing Verus positive obligations")
        executable = run([str(work/"receipt")], work).splitlines()
        check(len(executable)==2 and native_result(executable[0])==positive
              and native_result(executable[1])==negative,
              "compiled Verus receipts differ from native and TLC")
        old="let cancelled_prior_ordered_join = guard_broadcasts;"
        check(source.count(old)==1,"Verus mutation must match exactly once")
        (work/"receipt_no_guard.rs").write_text(
            source.replace(old,"let cancelled_prior_ordered_join = false;"))
        failed=run([verus,"receipt_no_guard.rs"],work,1,env=venv)
        check("postcondition not satisfied" in failed and "1 verified, 1 errors" in failed,
              "wrong Verus mutation rejection")
        print("native/TLC/Verus receipts true,false,true and false,true,true; Verus projection 2/0")


if __name__ == "__main__":
    verify()
