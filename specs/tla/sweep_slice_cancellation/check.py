"""Run the scoped slice-cancellation check with exact native source and TLC."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCES = {
    ROOT / "crates/sweep/src/execution/draining/slice_latch.rs":
        "3f284fbec80e53608a0c7c2e11eaf66fe8bd720ab3f8e05d7997c08ffe138696",
    ROOT / "crates/sweep/src/execution/draining.rs":
        "6461753bc0af046fa56178ecbce8bcf0263d75de49aa35e18bdfef29706802de",
    Path(os.environ["TLA2TOOLS_JAR"]).resolve():
        "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
}
for path, expected in SOURCES.items():
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit(f"Unexpected pin for {path}; review before rebinding.")
if not subprocess.check_output(["rustc", "--version"], text=True).startswith("rustc 1.100.0 "):
    raise SystemExit("Use the native Rust 1.100.0 toolchain.")
with tempfile.TemporaryDirectory(prefix="sweep-slice-proof-") as tmp:
    work = Path(tmp)
    checker = work / "checker"
    subprocess.run(["rustc", "--edition=2024", str(HERE / "check.rs"), "-o", str(checker)],
                   check=True, timeout=60)
    subprocess.run([str(checker), str(ROOT), str(HERE), str(work / "run"),
                    os.environ["TLA2TOOLS_JAR"], os.environ["VERUS_BIN"]],
                   check=True, timeout=120)
