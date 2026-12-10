"""Check the source-derived release fold against the reached production TLC edges."""
from itertools import product
import hashlib
import os
import re
import shutil
import tempfile
from pathlib import Path

from check import HERE, MODULE, ROOT, TLA, require, run


def replace_once(text, old, new):
    require(text.count(old) == 1, f"expected one source marker: {old!r}")
    return text.replace(old, new)


def production_fragments():
    source = (ROOT / "crates/sweep/src/execution/draining/settlement.rs").read_text()
    normalize, = re.findall(
        r"match store\.release_lease\(lease\)\.await (\{[^{}]+\})", source
    )
    fold, = re.findall(r"\.fold\(Ok\(\(\)\), \|prior, next\| async move \{ ([^{}]+) \}\)", source)
    print("source fragments SHA-256:", hashlib.sha256(f"{normalize}\n{fold}".encode()).hexdigest())
    return f"match reply {normalize}", fold


def edges(cwd):
    text = (TLA / f"{MODULE}.tla").read_text()
    text = replace_once(text, "EXTENDS Naturals", "EXTENDS Naturals, TLC")
    text = replace_once(
        text, "THEN r ELSE first\n           /\\ UNCHANGED",
        'THEN r ELSE first\n           /\\ PrintT(<<"FOLD", first, oracle[attempts + 1], first\'>>)'
        "\n           /\\ UNCHANGED",
    )
    (cwd / f"{MODULE}.tla").write_text(text)
    shutil.copy(TLA / "Production.cfg", cwd)
    output = run(["java", "-Xmx192m", "-cp", os.environ["TLA2TOOLS_JAR"], "tlc2.TLC",
                  "-workers", "1", "-config", "Production.cfg", MODULE], cwd)
    require("Model checking completed. No error has been found." in output, output)
    require("416 distinct states found" in output, output)
    rows = set(re.findall(r'<<"FOLD", "(\w+)", "(\w+)", "(\w+)">>', output))
    expected = set(product(("Ok", "Error1", "Error2"), ("Ok", "Stale", "Error1", "Error2")))
    require(len(rows) == len(expected) and {(f, r) for f, r, _ in rows} == expected,
            f"missing or ambiguous reached fold rows: {sorted(rows)}")
    print(f"TLC Production: 416 states, {len(rows)} distinct fold edges")
    return rows


def native(cwd, normalize, fold):
    template = (HERE / "fold_native.rs.in").read_text()
    path = cwd / "fold_native.rs"
    path.write_text(template.replace("PRODUCTION_NORMALIZE", normalize).replace("PRODUCTION_FOLD", fold))
    run(["rustc", "--edition=2024", "-Dwarnings", str(path), "-o", "fold_native"], cwd)
    rows = run([str(cwd / "fold_native")], cwd).splitlines()
    require(len(rows) == 12 and len(set(rows)) == 12, "missing or duplicate native rows")
    return {tuple(row.split(",")) for row in rows}


def verus(cwd, normalize, fold, expected=0):
    template = (HERE / "fold_proof.rs.in").read_text()
    path = cwd / "fold_proof.rs"
    adapt = normalize.replace("=> Ok(())", "=> FoldResult::Ok").replace(
        "=> Err(SweepError::", "=> FoldResult::Err(SweepError::")
    path.write_text(template.replace("PRODUCTION_NORMALIZE", adapt).replace("PRODUCTION_FOLD", fold))
    result = run([os.environ["VERUS_BIN"], str(path)], cwd, expected=expected)
    counts = r"1 verified, 1 errors" if expected else r"2 verified, 0 errors"
    require(re.search(r"verification results::\s+" + counts, result), result)
    if expected:
        require("postcondition not satisfied" in result, result)
    print(next(line for line in result.splitlines() if "verification results::" in line))


def main():
    normalize, fold = production_fragments()
    with tempfile.TemporaryDirectory(prefix="sweep-fold-") as directory:
        cwd = Path(directory)
        tla_rows = edges(cwd)
        require(native(cwd, normalize, fold) == tla_rows, "two-direction native / TLC mismatch")
        verus(cwd, normalize, fold)
        stale = replace_once(normalize, "Ok(()) | Err(StoreError::StaleLease) => Ok(()),",
                             "Ok(()) => Ok(()),")
        newest = replace_once(fold, "prior.and(next)", "next.and(prior)")
        for label, nn, nf, missing, extra in (
            ("Stale becomes a hard error", stale, fold,
             {("Ok", "Stale", "Ok")}, {("Ok", "Stale", "Stale")}),
            ("Last hard error overwrites first", normalize, newest,
             {("Error1", "Error2", "Error1"), ("Error2", "Error1", "Error2")},
             {("Error1", "Error2", "Error2"), ("Error2", "Error1", "Error1")}),
        ):
            mutated = native(cwd, nn, nf)
            require(tla_rows - mutated == missing and mutated - tla_rows == extra,
                    f"unexpected edge differences: {label}")
            verus(cwd, nn, nf, expected=1)
            print(f"Caught: {label}")


if __name__ == "__main__":
    main()
