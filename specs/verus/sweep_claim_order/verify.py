"""Execute both concrete and bounded pending-claim order checks in a private workspace."""
from pathlib import Path
import os, shutil, subprocess, tempfile

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]

def main():
    with tempfile.TemporaryDirectory(prefix="sweep-claim-order-") as s:
        work=Path(s)
        models=("SweepClaimOrder.tla","order-good.cfg","order-start.cfg","order-order.cfg","order-collapse.cfg")
        for name in (*models,"extract.py","check-order.py","claim_verus.rs"):
            shutil.copyfile(HERE/name,work/name)
        shutil.copyfile(Path(os.environ["TLA2TOOLS_JAR"]).resolve(),work/"tla2tools.jar")
        (work/"repo").symlink_to(ROOT,target_is_directory=True)
        native=work/"native"
        (native/"src"/"execution").mkdir(parents=True)
        shutil.copyfile(HERE/"Cargo.fixture.toml",native/"Cargo.toml")
        shutil.copyfile(ROOT/"Cargo.lock",native/"Cargo.lock")
        shutil.copyfile(HERE/"probe.rs",native/"src"/"main.rs")
        subprocess.run(["cargo","update","--offline","--workspace","--quiet"],cwd=native,timeout=40,check=True)
        subprocess.run(["python3","check-order.py"],cwd=work,timeout=180,check=True)

if __name__=="__main__":
    main()
