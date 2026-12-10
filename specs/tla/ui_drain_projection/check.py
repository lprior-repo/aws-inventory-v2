"""Fail closed unless exact native Rust, bounded TLC and mutation oracles agree."""
from hashlib import sha256
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = "crates/cmdb-ui/src/worker/protocol.rs"
MODEL = "UiDrain"


def require(predicate, detail):
    if not predicate:
        raise RuntimeError(detail)


def run(cwd, args, expected=0):
    result = subprocess.run(args, cwd=cwd, timeout=75, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False)
    require(result.returncode == expected, f"{args[0]} returned {result.returncode}: {result.stdout}")
    return result.stdout


def replace_once(text, old, new):
    require(text.count(old) == 1, f"could not identify exact mutation marker {old!r}")
    return text.replace(old, new)


def receipts(rows):
    result = {}
    for key, value in rows:
        require(key not in result or result[key] == value, f"ambiguous receipt {key}")
        result[key] = value
    require(len(result) == 6175, f"incomplete or extra receipt domain: {len(result)}")
    return result


def main():
    source = (ROOT / SOURCE).read_bytes()
    jar = Path(os.environ["TLA2TOOLS_JAR"]).resolve()
    require(sha256(source).hexdigest() ==
            "67350d7320b6dfc91ec3287c79072424f2ce58c97d352de061f1ffbe3a4b3eea",
            "production protocol has changed; re-review mapping")
    require(sha256(jar.read_bytes()).hexdigest() ==
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
            "unexpected TLC release")
    configs = {"good": None, "stale": "Exact", "retain": "Exact", "wrong-order": "Exact",
               "reset-reach": "NeverResetAppend", "append-reach": "NeverAppendAfter"}
    native_controls = {
        "stale": (".filter(|output| revisions.accepts(output))",
                  ".filter(|output| revisions.accepts(output) || output.revision == Some(0))"),
        "retain": ("(status, graph, Some(event), None, estate)",
                   "(status, graph, Some(event), appended, estate)"),
        "wrong-order": ("        .chain(graph)\n        .chain(page)",
                        "        .chain(page)\n        .chain(graph)"),
        "budget-after-filter": ("        .take(EVENT_CAPACITY)\n        .filter(|output| revisions.accepts(output))",
                                "        .filter(|output| revisions.accepts(output))\n        .take(EVENT_CAPACITY)"),
    }
    with TemporaryDirectory(prefix="ui-drain-proof-") as temp:
        work = Path(temp)
        shutil.copyfile(HERE / "native.rs", work / "native.rs")
        shutil.copyfile(HERE / f"{MODEL}.tla", work / f"{MODEL}.tla")
        for label, inv in configs.items():
            shutil.copyfile(HERE / f"{label}.cfg", work / f"{label}.cfg")
            out = run(work, ["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                             "-metadir", label, "-config", f"{label}.cfg", MODEL], 0 if inv is None else 12)
            if inv is None:
                require("18525 states generated, 12350 distinct states found, 0 states left on queue." in out
                        and "Model checking completed. No error has been found." in out, out)
                model = receipts(re.findall(r'^<<"UIReceipt", (\d+), (\d+)>>$', out, re.M))
                print("TLC: 18,525 generated, 12,350 distinct")
            else:
                require(f"Error: Invariant {inv} is violated." in out, out)
                print(f"TLC {label}: {inv}")
        require(run(work, ["rustc", "--version"]).startswith("rustc 1.100.0 "), "unexpected rustc")
        for label, mutation in {"good": None, **native_controls}.items():
            exact = source.decode()
            (work / "exact_protocol.rs").write_text(exact if mutation is None else replace_once(exact, *mutation))
            run(work, ["rustc", "--edition", "2024", "-Dwarnings", "native.rs", "-o", "native"])
            out = run(work, [str(work / "native")], 0 if mutation is None else 101)
            if mutation is None:
                native = receipts(re.findall(r'^(\d+),(\d+)$', out, re.M))
                require(model == native, "TLC and exact native source disagree")
                require("6175 exhaustive short sequences and 2 exact 64/65 boundary controls matched" in out, out)
                serialized = "".join(f"{k},{v}\n" for k, v in sorted(native.items(), key=lambda row: int(row[0])))
                print("6,175 exact native/TLC receipts:", sha256(serialized.encode()).hexdigest())
                print("Native verified two exact production 64/65 boundary cases")
            else:
                require("assertion `left == right` failed:" in out, out)
                print(f"Native {label}: expected receipt mismatch")


if __name__ == "__main__":
    main()
