"""Run bounded completed-sweep model and check exact named controls."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
CONFIGS = (
    ("ClosedSweepSeed", 0, "No error has been found", (533, 61)),
    ("Reopen", 12, "Invariant CompletedQueueFrozen is violated", (22, 14)),
    ("PartialApply", 12, "Invariant CompletedQueueFrozen is violated", (22, 14)),
    ("NoReplayReceipt", 12, "Invariant NoReplayReceipt is violated", (10, 10)),
    ("NoMixedRejectionReceipt", 12, "Invariant NoMixedRejectionReceipt is violated", (24, 15)),
    ("NoExclusionOnlyClosure", 12, "Invariant NoExclusionOnlyClosure is violated", (3, 3)),
    ("NoOrdinaryClosure", 12, "Invariant NoOrdinaryClosure is violated", (19, 12)),
)

def main():
    jar = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    if sha256(jar.read_bytes()).hexdigest() != (
        "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
    ):
        raise RuntimeError("expected official TLC 1.8.0")
    with TemporaryDirectory(prefix="closed-sweep-") as directory:
        scratch = Path(directory)
        model = HERE / "ClosedSweepSeed.tla"
        (scratch / model.name).write_bytes(model.read_bytes())
        for cfg, code, marker, counts in CONFIGS:
            name = f"{cfg}.cfg"
            (scratch / name).write_bytes((HERE / name).read_bytes())
            result = subprocess.run(
                ["java", "-Xmx192m", "-jar", str(jar), "-workers", "1",
                 "-metadir", f"states-{cfg}", "-config", name, model.name],
                cwd=scratch, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                text=True, check=False, timeout=60,
            )
            generated, distinct = counts
            summary = f"{generated} states generated, {distinct} distinct states found"
            if result.returncode != code or marker not in result.stdout or summary not in result.stdout:
                raise RuntimeError(f"{cfg}: {result.returncode}\n{result.stdout}")
            print(f"{cfg}: {marker}; {summary}")

if __name__ == "__main__":
    main()
