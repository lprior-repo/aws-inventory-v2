use std::{env, fs, io, io::Write, path::PathBuf, process::Command};

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

fn verify_tool(tool: &std::path::Path) -> io::Result<()> {
    let verifier = tool.with_file_name("rust_verify");
    let expected = [(tool, VERUS_SHA256), (verifier.as_path(), VERIFY_SHA256)];
    for (path, digest) in expected {
        let result = Command::new("sha256sum").arg(path).output()?;
        if !result.status.success() {
            return Err(io::Error::other("unable to hash pinned Verus tool"));
        }
        let actual = String::from_utf8_lossy(&result.stdout);
        if actual.split_whitespace().next() != Some(digest) {
            return Err(io::Error::other(
                "Verus executable hash does not match the checked pin",
            ));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("receipt_verus.rs");
    let tool =
        PathBuf::from(env::var_os("VERUS_BIN").ok_or_else(|| {
            io::Error::other("VERUS_BIN must point to the pinned Verus executable")
        })?);
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(env::var_os("VERUS_RUSTUP_HOME").ok_or_else(|| {
        io::Error::other("VERUS_RUSTUP_HOME must point to the isolated Rust toolchain home")
    })?);
    let output = env::temp_dir().join(format!("assessment-aip03-verus-{}", std::process::id()));
    let _ = fs::remove_file(&output);
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(&tool)
        .args([
            "--edition=2024",
            "--cfg",
            "inventory_verus",
            "--no-cheating",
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
    io::stdout().write_all(log.as_bytes())?;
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
            "Verus did not verify the production-linked AIP03 receipt",
        ));
    }
    let run = Command::new("timeout")
        .args(["--kill-after=5s", "15s"])
        .arg(&output)
        .current_dir(&root)
        .output()?;
    let _ = fs::remove_file(&output);
    if !run.status.success() {
        return Err(io::Error::other("Verus proof executable failed"));
    }
    let stdout = String::from_utf8_lossy(&run.stdout);
    if !stdout.contains("AIP03_RECEIPT=exact-usd,true")
        || !stdout.contains("AIP03_RECEIPT=inexact,false")
        || !stdout.contains("AIP03_RECEIPT=negative,false")
        || !stdout.contains("AIP03_REPLAY=true,false,2,2,true")
    {
        return Err(io::Error::other(
            "AIP03 executable receipt output is incomplete",
        ));
    }
    Ok(())
}
