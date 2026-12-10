"""Check actual TLC dump, compiled Verus receipts, and named negative controls."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


# This pins the actual reviewed source fragments. A changed fragment needs a new
# review; hashing does not itself establish refinement.
SOURCE_FRAGMENTS = (
    ('run.rs', '    let result = collect(', '\n}\n\nstruct State',
     'caller result gate', "d42c120fe526d1bd102f12f804ca9c2345009f029ef0a1930edc1dba4b5d7b92"),
    ('run.rs', '        state.complete = page.next.is_none();', '\n    Ok(ExportSummary {',
     'EOF, SQL finish, sync and cancellation', "5073c0f0dde42e99a72eaa9e6581c754a95c713b95614a496a76f270e164010d"),
    ('writer.rs', '    pub async fn synchronize(', '\n}\n\nstruct Bounded',
     'write flush and sync', "a402103583377e286e8b27e9ab728e285bce2e28b91e49cfc91ba861f7d71548"),
    ('files.rs', '    pub async fn publish(', '\n    pub async fn sync_directory',
     'blocking handoff and publication cases', "70cf4d91a3acc4659f97fb2e5bf40e4ea1b8c0977a431bcc724c759e6ebc232b"),
    ('files.rs', 'fn sync_directory(path:', '\npub(super) fn suffix',
     'directory and discard helpers', "dacc1398a83db77fefc687f39b2b4556c57fdd200ac7bee23fac045ff4080cf0"),
)


def check_source():
    directory = ROOT / "crates/inventory-read/src/export"
    for filename, start, end, label, expected in SOURCE_FRAGMENTS:
        source = (directory / filename).read_text()
        if source.count(start) != 1:
            raise RuntimeError(f"source anchor changed for {filename}: {label}")
        after = source.split(start, 1)[1]
        body, separator, _ = after.partition(end)
        if not separator or hashlib.sha256((start + body).encode()).hexdigest() != expected:
            raise RuntimeError(f"reviewed source changed for {filename}: {label}")


def run(args, cwd, *, failure=None, env=None):
    proc = subprocess.run(args, cwd=cwd, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, check=False, timeout=90, env=env)
    if failure is not None:
        if proc.returncode == 0 or failure not in proc.stdout:
            raise RuntimeError(f"wrong negative-control result: {args}\n{proc.stdout}")
    else:
        if proc.returncode != 0:
            raise RuntimeError(f"command failed: {args}\n{proc.stdout}")
    return proc.stdout

def tlc_projection(dot):
    fates = {"LinkFailed": 0, "Published": 1, "PostLinkErrorRetained": 2,
             "PostLinkErrorCleaned": 3}
    observations = {"None": 0, "Failure": 1, "Success": 2, "PublishedError": 3}
    rows = set()
    for line in dot.splitlines():
        if ' [label="' not in line:
            continue
        label = line.split(' [label="', 1)[1].split('",tooltip=', 1)[0]
        fields = dict(re.findall(r'(\w+) = (TRUE|FALSE|\\"\w+\\")', label))
        phase = fields.get("phase", "").strip('\\"')
        if phase in fates:
            observed = observations[fields["observed"].strip('\\"')]
            rows.add((int(observed != 0), fates[phase], int(fields["output"] == "TRUE"),
                      int(fields["staging"] == "TRUE"), observed))
    return rows

def main():
    check_source()
    jar = str(Path(os.environ["TLA2TOOLS_JAR"]).resolve())
    verus = str(Path(os.environ["VERUS_BIN"]).resolve())
    verus_env = os.environ.copy()
    if verus_env.get("VERUS_RUSTUP_HOME"):
        verus_env["RUSTUP_HOME"] = verus_env["VERUS_RUSTUP_HOME"]
    verus_env.pop("RUSTUP_TOOLCHAIN", None)
    with tempfile.TemporaryDirectory(prefix="snapshot-pub-") as name:
        tmp = Path(name)
        for p in [HERE / "SnapshotPublication.tla"]:
            (tmp / p.name).write_bytes(p.read_bytes())
        for p in HERE.glob("*.cfg"):
            (tmp / p.name).write_bytes(p.read_bytes())
        model = ["java", "-Xmx192m", "-jar", jar, "-workers", "1"]
        source = run(model + ["-dump", "dot", "states.dot", "-config", "Source",
                              "SnapshotPublication"], tmp)
        if ("No error has been found" not in source or
            not re.search(r"21 distinct states found, 0 states left on queue", source)):
            raise RuntimeError(source)
        for variant, invariant in (("SkipSync", "CompleteBeforeLink"),
                                   ("Cancel", "NoAbortAfterDispatch")):
            negative = run(model + ["-config", variant, "SnapshotPublication"], tmp,
                           failure=f"Invariant {invariant} is violated")
            print(next(line for line in negative.splitlines()
                       if f"Invariant {invariant} is violated" in line))
        executable = tmp / "receipt"
        proof = run([verus, "--compile", str(HERE / "receipt.rs"), "-o", str(executable)], tmp, env=verus_env)
        if "2 verified, 0 errors" not in proof:
            raise RuntimeError(proof)
        verified = {tuple(map(int, row.split())) for row in run([executable], tmp).splitlines()}
        modeled = tlc_projection((tmp / "states.dot").read_text())
        if modeled != verified or len(modeled) != 8:
            raise RuntimeError(f"TLC and Verus mismatch: {modeled=} {verified=}")
        mutant = tmp / "retain_waiter.rs"
        spec = (HERE / "receipt.rs").read_text()
        before = "if !waiting { 0 }"
        if spec.count(before) != 1:
            raise RuntimeError("Verus mutant anchor not unique")
        mutant.write_text(spec.replace(before, "if !waiting { 2 }"))
        run([verus, str(mutant)], tmp, failure="postcondition not satisfied", env=verus_env)
        print(next(line for line in source.splitlines() if "0 states left on queue" in line))
        print("TLC (including liveness) and compiled Verus agree on eight terminal rows;")
        print("TLC's skip-sync and dropped-dispatch mutants and Verus's false-ack mutant failed.")

if __name__ == "__main__":
    main()
