"""Identity checks shared by the standalone proof runners."""
import hashlib
import os
from pathlib import Path
import subprocess


def verified_bytes(path, digest):
    data = Path(path).read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise SystemExit(f"unexpected SHA-256 for {path}")
    return data


def native_pin(rustc="rustc"):
    version = subprocess.check_output([rustc, "--version"], text=True, timeout=15)
    if not version.startswith("rustc 1.100.0 "):
        raise SystemExit("native Rust pin mismatch")


def check_jar(path):
    verified_bytes(path, "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b")


def verus_env(path):
    binary = Path(path).resolve(strict=True)
    verified_bytes(binary, "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8")
    verified_bytes(binary.with_name("rust_verify"), "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900")
    home = Path(os.environ.get("VERUS_RUSTUP_HOME", ""))
    if not home.is_absolute() or not home.is_dir():
        raise SystemExit("VERUS_RUSTUP_HOME must name an absolute toolchain directory")
    return dict(os.environ, RUSTUP_HOME=str(home), RUSTUP_TOOLCHAIN="1.100.1")
