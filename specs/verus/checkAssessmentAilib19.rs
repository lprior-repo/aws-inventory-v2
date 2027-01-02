use std::io::Write;
use std::{env, fs, io, path::PathBuf, process::Command};

fn emit_log(log: &str) {
    if let Err(error) = io::stdout().lock().write_all(log.as_bytes()) {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("specs/verus/proofAssessmentAilib19.rs");
    let tool = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let output = env::temp_dir().join(format!("assessment-ailib19-verus-{}", std::process::id()));
    let _ = fs::remove_file(&output);
    let result = Command::new("timeout")
        .args(["--kill-after=5s", "90s"])
        .arg(tool)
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
    emit_log(&log);
    let verified = log.lines().any(|line| {
        line.split_once("verification results:: ")
            .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
            .and_then(|count| count.parse::<u32>().ok())
            .is_some_and(|count| count > 0)
    });
    let _ = fs::remove_file(&output);
    if result.status.success() && verified {
        Ok(())
    } else {
        Err(io::Error::other(
            "Verus did not verify endpoint query projection decisions",
        ))
    }
}
