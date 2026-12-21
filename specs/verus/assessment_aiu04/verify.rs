use std::{env, fs, io, path::PathBuf, process::Command};

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

fn verify_tool(tool: &std::path::Path) -> io::Result<()> {
    for (path, digest) in [
        (tool, VERUS_SHA256),
        (tool.with_file_name("rust_verify").as_path(), VERIFY_SHA256),
    ] {
        let output = Command::new("sha256sum").arg(path).output()?;
        if !output.status.success()
            || String::from_utf8_lossy(&output.stdout)
                .split_whitespace()
                .next()
                != Some(digest)
        {
            return Err(io::Error::other("Verus executable hash mismatch"));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("aiu04_verus.rs");
    let tool = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let output = env::temp_dir().join(format!("assessment-aiu04-verus-{}", std::process::id()));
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
        .env("RUSTUP_HOME", rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(&root)
        .output()?;
    let mut log = String::from_utf8_lossy(&result.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    print!("{log}");
    if !result.status.success()
        || !log.lines().any(|line| {
            line.split_once("verification results:: ")
                .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
                .and_then(|count| count.parse::<u32>().ok())
                .is_some_and(|count| count > 0)
        })
    {
        let _ = fs::remove_file(&output);
        return Err(io::Error::other(
            "production-linked U04 Verus proofs did not verify",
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
        Err(io::Error::other("U04 Verus proof executable failed"))
    }
}
