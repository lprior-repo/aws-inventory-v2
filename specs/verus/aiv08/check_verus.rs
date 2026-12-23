use std::{env, io, path::PathBuf, process::Command};

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const VERIFIED_COUNT: u32 = 39;

fn exact_verification_receipt(stdout: &[u8], stderr: &[u8]) -> bool {
    let stdout = String::from_utf8_lossy(stdout);
    let stderr = String::from_utf8_lossy(stderr);
    let mut receipts = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .filter(|line| line.starts_with("verification results::"));
    let Some(receipt) = receipts.next() else {
        return false;
    };
    let Some(details) = receipt.strip_prefix("verification results:: ") else {
        return false;
    };
    let Some((verified, errors)) = details.split_once(" verified, ") else {
        return false;
    };
    receipts.next().is_none()
        && verified.parse::<u32>() == Ok(VERIFIED_COUNT)
        && errors.strip_suffix(" errors").and_then(|count| count.parse::<u32>().ok()) == Some(0)
}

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
    let source = root.join("proofaiv08.rs");
    let tool =
        PathBuf::from(env::var_os("VERUS_BIN").ok_or_else(|| {
            io::Error::other("VERUS_BIN must point to the pinned Verus executable")
        })?);
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(env::var_os("VERUS_RUSTUP_HOME").ok_or_else(|| {
        io::Error::other("VERUS_RUSTUP_HOME must point to the isolated Rust toolchain home")
    })?);
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(&tool)
        .args([
            "--edition=2024",
            "--crate-type",
            "lib",
            "--cfg",
            "inventory_verus",
            "--no-cheating",
        ])
        .arg(&source)
        .env("RUSTUP_HOME", &rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(&root)
        .output()?;
    let mut log = String::from_utf8_lossy(&result.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    print!("{log}");
    if !result.status.success() || !exact_verification_receipt(&result.stdout, &result.stderr)
    {
        return Err(io::Error::other(
            "Verus did not verify the production-linked serverless topology decisions",
        ));
    }
    Ok(())
}
