use std::io::Write;
use std::{env, fs, io, path::PathBuf, process::Command};

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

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
    let source = root.join("specs/verus/aiv11/ownership_verus.rs");
    let tool = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let output = env::temp_dir().join(format!("assessment-aiv11-verus-{}", std::process::id()));
    let _ = fs::remove_file(&output);
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(&tool)
        .args([
            "--edition=2024",
            "--cfg",
            "inventory_verus",
            "--compile",
            "-o",
        ])
        .arg(&output)
        .arg(&source)
        .env("RUSTUP_HOME", &rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(&root)
        .output()?;
    let mut log = String::from_utf8_lossy(&result.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    emit_log(&log);
    let verified = log.lines().any(|line| {
        line.split_once("verification results:: ")
            .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
            .and_then(|count| count.parse::<u32>().ok())
            .is_some_and(|count| count > 0)
    });
    if !result.status.success() || !verified {
        let _ = fs::remove_file(&output);
        return Err(io::Error::other(
            "Verus did not verify production ownership decisions",
        ));
    }
    let run = Command::new("timeout")
        .args(["--kill-after=5s", "15s"])
        .arg(&output)
        .current_dir(&root)
        .status()?;
    let _ = fs::remove_file(&output);
    if run.success() {
        Ok(())
    } else {
        Err(io::Error::other("ownership proof executable failed"))
    }
}
