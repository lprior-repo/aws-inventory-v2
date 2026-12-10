"""Run scoped TLC and executable AccountBarrier controls without workspace CI."""
from hashlib import sha256
import os
import re
from pathlib import Path
import shutil
import subprocess as sp
from tempfile import TemporaryDirectory
import tomllib

DIRECTORY = Path(__file__).resolve().parent
PRODUCER = "crates/inventory-writer/src/producer.rs"
TLC_SHA = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b"
RUST_BODY_SHA = "34e08b0aab47ff927c8d6e13b74c5a4214b912594b8250194d764f8ab872a8b5"
TLC = {
    "projection": (0, "Model checking completed. No error has been found.", "7490 distinct states"),
    "positive": (0, "Model checking completed. No error has been found.", "7490 distinct states"),
    "coupled": (13, "Action property WaitDoesNotSettle is violated.", "depth of the complete state graph search is 5"),
    "flush": (12, "Invariant PublishPrecedence is violated.", "depth of the complete state graph search is 6"),
    "forget": (12, "Invariant UnknownSticks is violated.", "depth of the complete state graph search is 3"),
    "lost": (12, "Invariant NotificationRetained is violated.", "depth of the complete state graph search is 6"),
    "reach_after_timeout": (12, "Invariant NotReachedBackendAfterTimeout is violated.", "depth of the complete state graph search is 7"),
    "reach_other": (12, "Invariant NotReachedNonTarget is violated.", "depth of the complete state graph search is 7"),
    "reach_precedence": (12, "Invariant NotReachedFlushBeatsCollectError is violated.", "depth of the complete state graph search is 6"),
}
NATIVE = {
    "forget": ("self.uncertain.store(true", "self.uncertain.store(false",
               "ambiguity did not latch across remaining known dispatch"),
    "lost": ("self.settled.notify_waiters();", "",
             "same account settled but unrelated work blocked it"),
    "coupled": (".map_err(|_| error::unknown())?;",
                ".map_err(|_| { self.accepted.store(0, Ordering::Release); error::unknown() })?;",
                "timeout did not retain an in-flight work obligation"),
}


def checked(cmd, cwd, timeout, status=0, receipts=(), env=None):
    run = sp.run(cmd, cwd=cwd, timeout=timeout, stdout=sp.PIPE, stderr=sp.STDOUT,
                 text=True, check=False, env=env)
    if run.returncode != status or any(x not in run.stdout for x in receipts):
        raise SystemExit(f"{cmd}: expected exit {status}, received {run.returncode}\n{run.stdout}")
    for line in receipts:
        print(line, flush=True)
    return run.stdout


def digest(data, expected, label):
    actual = sha256(data).hexdigest()
    if actual != expected:
        raise SystemExit(f"{label} changed: {actual}; expected {expected}")


def lock_ids(path):
    return {(p["name"], p["version"], p["source"], p["checksum"])
            for p in tomllib.loads(path.read_text())["package"] if "checksum" in p}


def body_from(root):
    data = (root / PRODUCER).read_bytes()
    start = b"pub(crate) struct AccountBarrier"
    end = b"pub(crate) enum Command"
    if data.count(start) != 1 or data.count(end) != 1:
        raise SystemExit("AccountBarrier boundary changed")
    body = data[data.index(start):data.index(end)]
    digest(body, RUST_BODY_SHA, "Rust AccountBarrier")
    return body.decode()


def main():
    root = Path(checked(["git", "rev-parse", "--show-toplevel"], DIRECTORY, 10).strip())
    location = os.environ.get("TLA2TOOLS_JAR")
    if not location:
        raise SystemExit("Set TLA2TOOLS_JAR to the pinned TLC 1.8.0 jar")
    jar = Path(location).resolve()
    digest(jar.read_bytes(), TLC_SHA, "TLC 1.8.0 jar")
    toolchain = tomllib.loads((root / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    if toolchain != "1.100.0":
        raise SystemExit(f"Rust pin changed: {toolchain}")
    checked(["rustc", f"+{toolchain}", "--version"], root, 10, receipts=(f"rustc {toolchain}",))
    body = body_from(root)
    with TemporaryDirectory(prefix="account-barrier-check.") as tmp:
        scratch = Path(tmp)
        shutil.copyfile(DIRECTORY / "AccountBarrier.tla", scratch / "AccountBarrier.tla")
        states = set()
        for name, (status, receipt, count) in TLC.items():
            cfg = scratch / f"{name}.cfg"
            shutil.copyfile(DIRECTORY / cfg.name, cfg)
            print(f"TLC {name}:", flush=True)
            result = checked(["java", "-Xmx192m", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
                     "-metadir", f"states-{name}", "-config", cfg.name, "AccountBarrier.tla"],
                    scratch, 40, status, (receipt, count))
            if name == "projection":
                states = {(n, u.lower(), o.lower(), r) for n, u, o, r in re.findall(
                    r'<<"BarrierInspect", (\d+), (TRUE|FALSE), (TRUE|FALSE), "(\w+)">>', result)}

        target = scratch / "src"
        target.mkdir()
        shutil.copyfile(DIRECTORY / "native.Cargo.toml", scratch / "Cargo.toml")
        shutil.copyfile(DIRECTORY / "native.rs", target / "main.rs")
        owner_lock = root / "Cargo.lock"
        shutil.copyfile(owner_lock, scratch / "Cargo.lock")
        selected = target / "barrier.rs"
        selected.write_text(body)
        env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_INCREMENTAL="0",
                   CARGO_PROFILE_DEV_DEBUG="0", CARGO_TARGET_DIR=str(scratch / "target"))
        cargo = ["cargo", f"+{toolchain}"]
        checked(cargo + ["metadata", "--offline", "--format-version", "1"], scratch, 40, env=env)
        used = lock_ids(scratch / "Cargo.lock")
        if len(used) != 2 or not used <= lock_ids(owner_lock):
            raise SystemExit("reduced native lock provenance mismatch")
        run = cargo + ["run", "--locked", "--offline"]
        print("Native exact:", flush=True)
        native = checked(run, scratch, 75, receipts=("exact AccountBarrier: parallel waiters, unrelated account, timeout + fresh wait, drop + sticky unknown verified",), env=env)
        receipts = set(re.findall(
            r'^NATIVE_INSPECT=(\d+),(true|false),(true|false),(\w+)$', native, re.MULTILINE))
        expected_inputs = {(str(n), u, o) for n in range(3) for u in ("true", "false")
                           for o in ("true", "false")}
        if (len(states) != 12 or len(receipts) != 12 or
                {row[:3] for row in states} != expected_inputs or states != receipts):
            raise SystemExit(f"inspect receipt parity mismatch: TLC-only {states-receipts}, native-only {receipts-states}")
        verifier = Path(os.environ["VERUS_BIN"]).resolve()
        digest(verifier.read_bytes(), "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
               "Verus verifier")
        digest(verifier.with_name("rust_verify").read_bytes(),
               "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
               "Verus rust_verify")
        venv = dict(os.environ, RUSTUP_HOME=os.environ["VERUS_RUSTUP_HOME"], RUSTUP_TOOLCHAIN="1.100.1")
        spec = (DIRECTORY / "receipt_verus.rs").read_text()
        (scratch / "receipt_verus.rs").write_text(spec)
        checked([str(verifier), "--compile", "-o", "receipt", "receipt_verus.rs"], scratch, 60,
                receipts=("1 verified, 0 errors",), env=venv)
        vrows = re.findall(r'^NATIVE_INSPECT=(\d+),(true|false),(true|false),(\w+)$',
                           checked(["./receipt"], scratch, 10), re.MULTILINE)
        if len(vrows) != 12 or set(vrows) != states:
            raise SystemExit("compiled Verus Inspect receipts differ from Rust and TLC")
        guard = "if target != 0 { return 0; }"
        if spec.count(guard) != 1:
            raise SystemExit("nonunique Verus negative target")
        (scratch / "receipt_mutant.rs").write_text(spec.replace(guard, "if target != 0 && !uncertain { return 0; }"))
        checked([str(verifier), "receipt_mutant.rs"], scratch, 60, 1,
                ("postcondition not satisfied", "0 verified, 1 errors"), env=venv)
        print("Exact Rust, TLC and compiled Verus Inspect: all 12 projected tuples match both directions.", flush=True)
        for name, (old, new, message) in NATIVE.items():
            if body.count(old) != 1:
                raise SystemExit(f"nonunique control target: {name}")
            print(f"Native {name}:", flush=True)
            selected.write_text(body.replace(old, new))
            checked(run, scratch, 25, 1, ("Running `", f'Error: "{message}"'), env=env)


if __name__ == "__main__":
    main()
