"""Use the same local proof-tool paths as the other Moon formal tasks."""
import os
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[3]
sys.exit(subprocess.call([sys.executable, str(Path(__file__).with_name("check_bridge.py")),
                          "--repo", str(root), "--jar", os.environ["TLA2TOOLS_JAR"],
                          "--verus", os.environ["VERUS_BIN"]], cwd=root))
