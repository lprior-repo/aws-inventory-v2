use std::{
    env,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("formal-checks manifest directory unavailable"))?,
    )
    .join("../..");
    let verus = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(verus)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--cfg",
            "inventory_verus",
            "--no-cheating",
            "--num-threads",
            "8",
        ])
        .arg(root.join("specs/verus/proofAiwec206.rs"))
        .env("RUSTUP_HOME", rustup_home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1")
        .current_dir(&root)
        .output()?;
    io::stdout().write_all(&result.stdout)?;
    io::stderr().write_all(&result.stderr)?;
    let output = String::from_utf8_lossy(&result.stdout);
    let verified = output.lines().any(|line| {
        line.split_once("verification results:: ")
            .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
            .and_then(|count| count.parse::<usize>().ok())
            .is_some_and(|count| count > 0)
    });
    if result.status.success() && verified {
        Ok(())
    } else {
        Err(io::Error::other("Verus did not verify aiwec206 proof"))
    }
}
