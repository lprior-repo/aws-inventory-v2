use std::io::Write;
use std::{env, io, path::PathBuf, process::Command};

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const VERIFIED_COUNT: u32 = 9;
const ERROR_COUNT: u32 = 0;

fn exact_positive_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut receipts = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .filter(|line| line.starts_with("verification results::"));
    let first = receipts.next();
    let duplicate = receipts.next();
    duplicate.is_none()
        && first.is_some_and(|line| {
            let Some(details) = line.strip_prefix("verification results:: ") else {
                return false;
            };
            let Some((verified, errors)) = details.split_once(" verified, ") else {
                return false;
            };
            let Some(errors) = errors.strip_suffix(" errors") else {
                return false;
            };
            verified.parse::<u32>() == Ok(VERIFIED_COUNT)
                && errors.parse::<u32>() == Ok(ERROR_COUNT)
        })
}

fn verify_tool(tool: &std::path::Path) -> io::Result<()> {
    let verifier = tool.with_file_name("rust_verify");
    for (path, expected) in [(tool, VERUS_SHA256), (verifier.as_path(), VERIFY_SHA256)] {
        let result = Command::new("sha256sum").arg(path).output()?;
        if !result.status.success()
            || String::from_utf8_lossy(&result.stdout)
                .split_whitespace()
                .next()
                != Some(expected)
        {
            return Err(io::Error::other(
                "Verus executable does not match checked pin",
            ));
        }
    }
    Ok(())
}

fn emit_log(log: &str) {
    if let Err(error) = io::stdout().lock().write_all(log.as_bytes()) {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("specs/verus/proofair15.rs");
    let tool = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(&tool)
        .args([
            "--no-cheating",
            "--edition=2024",
            "--cfg",
            "inventory_verus",
        ])
        .arg(&source)
        .env("RUSTUP_HOME", rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(&root)
        .output()?;
    let mut log = String::from_utf8_lossy(&result.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    emit_log(&log);
    let verified = exact_positive_receipt(&result.stdout, &result.stderr);
    if result.status.success() && verified {
        Ok(())
    } else {
        Err(io::Error::other(
            "Verus did not verify production HTML decisions",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::exact_positive_receipt;

    #[test]
    fn rejects_zero_count_receipt() {
        assert!(exact_positive_receipt(
            b"verification results:: 9 verified, 0 errors\n",
            b""
        ));
        assert!(exact_positive_receipt(
            b"note: diagnostics",
            b"verification results:: 9 verified, 0 errors"
        ));
        assert!(!exact_positive_receipt(
            b"verification results:: 0 verified, 0 errors\n",
            b""
        ));
        assert!(!exact_positive_receipt(
            b"verification results:: 9 verified, 1 errors\n",
            b""
        ));
        assert!(!exact_positive_receipt(
            b"verification results:: 9 verified, 0 errors\nverification results:: 9 verified, 0 errors\n",
            b""
        ));
        assert!(!exact_positive_receipt(b"", b""));
    }
}
