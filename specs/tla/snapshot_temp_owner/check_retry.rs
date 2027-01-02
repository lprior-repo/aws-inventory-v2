use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::PathBuf,
    process::{self, Command},
};

struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "cannot remove {}: {error}",
                self.0.display()
            );
        }
    }
}

const JAR: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const DIR: &str = "specs/tla/snapshot_temp_owner";
const CASES: [(&str, i32, &str); 5] = [
    (
        "RetrySource",
        0,
        "331 states generated, 163 distinct states found, 0 states left on queue.",
    ),
    (
        "RetryCheckFirstExists",
        12,
        "Invariant NoExistsWithoutLock is violated",
    ),
    (
        "RetryCheckFirstStale",
        12,
        "Invariant NoAdmissionToPresent is violated",
    ),
    (
        "RetryReachBusyVisible",
        12,
        "Invariant NoBusyAfterLinkWitness is violated",
    ),
    (
        "RetryReachExists",
        12,
        "Invariant NoAlreadyExistsWitness is violated",
    ),
];

fn main() -> Result<(), Box<dyn Error>> {
    let jar = fs::canonicalize(env::var_os("TLA2TOOLS_JAR").ok_or("set TLA2TOOLS_JAR")?)?;
    let checksum = Command::new("timeout")
        .args(["10s", "sha256sum", "--"])
        .arg(&jar)
        .output()?;
    let hash = std::str::from_utf8(&checksum.stdout)?;
    if !checksum.status.success() || hash.split_whitespace().next() != Some(JAR) {
        return Err("expected pinned official TLC 1.8.0 jar".into());
    }
    let base = env::temp_dir();
    let mut made = None;
    for attempt in 0..32 {
        let path = base.join(format!("snapshot-retry-{}-{attempt}", process::id()));
        match fs::create_dir(&path) {
            Ok(()) => {
                made = Some(Work(path));
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    let work = made.ok_or("no unique scratch directory")?;
    for name in ["SnapshotTempOwner.tla", "SnapshotRetryAdmission.tla"] {
        fs::copy(PathBuf::from(DIR).join(name), work.0.join(name))?;
    }
    for (case, expected, receipt) in CASES {
        let config = format!("{case}.cfg");
        fs::copy(PathBuf::from(DIR).join(&config), work.0.join(&config))?;
        let output = Command::new("timeout")
            .current_dir(&work.0)
            .args(["--kill-after=5s", "45s", "java", "-Xmx192m", "-cp"])
            .arg(&jar)
            .args([
                "tlc2.TLC",
                "-workers",
                "1",
                "-metadir",
                case,
                "-config",
                &config,
                "SnapshotRetryAdmission",
            ])
            .output()?;
        let stdout = std::str::from_utf8(&output.stdout)?;
        let stderr = std::str::from_utf8(&output.stderr)?;
        if output.status.code() != Some(expected)
            || !stdout.contains(receipt)
            || (expected == 0 && !stdout.contains("No error has been found"))
        {
            return Err(format!(
                "{case}: unexpected TLC result {:?}\n{stdout}\n{stderr}",
                output.status.code()
            )
            .into());
        }
        writeln!(io::stdout().lock(), "{case}: {receipt}")?;
    }
    Ok(())
}
