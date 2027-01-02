use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

const MODEL: &str = "ClosedSweepSeed.tla";
const JAR_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const CONFIGS: &[(&str, i32, &str, u32, u32)] = &[
    ("ClosedSweepSeed", 0, "No error has been found", 533, 61),
    (
        "Reopen",
        12,
        "Invariant CompletedQueueFrozen is violated",
        22,
        14,
    ),
    (
        "PartialApply",
        12,
        "Invariant CompletedQueueFrozen is violated",
        22,
        14,
    ),
    (
        "NoReplayReceipt",
        12,
        "Invariant NoReplayReceipt is violated",
        10,
        10,
    ),
    (
        "NoMixedRejectionReceipt",
        12,
        "Invariant NoMixedRejectionReceipt is violated",
        24,
        15,
    ),
    (
        "NoExclusionOnlyClosure",
        12,
        "Invariant NoExclusionOnlyClosure is violated",
        3,
        3,
    ),
    (
        "NoOrdinaryClosure",
        12,
        "Invariant NoOrdinaryClosure is violated",
        19,
        12,
    ),
];

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, Box<dyn Error>> {
        let root = env::temp_dir();
        for suffix in 0..64 {
            let path = root.join(format!("closed-sweep-{}-{suffix}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error.into()),
            }
        }
        Err("no disposable closed-sweep directory available".into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "failed to clean closed-sweep check directory: {error}"
            );
        }
    }
}

fn pinned_jar() -> Result<PathBuf, Box<dyn Error>> {
    let var = env::var_os("TLA2TOOLS_JAR").ok_or("set TLA2TOOLS_JAR to official TLC 1.8.0")?;
    let jar = fs::canonicalize(Path::new(&var))?;
    let hash = Command::new("sha256sum").arg("--").arg(&jar).output()?;
    if !hash.status.success()
        || std::str::from_utf8(&hash.stdout)?
            .split_ascii_whitespace()
            .next()
            != Some(JAR_SHA)
    {
        return Err("expected official TLC 1.8.0".into());
    }
    Ok(jar)
}

fn main() -> Result<(), Box<dyn Error>> {
    let configs = Path::new("specs/tla/closed_sweep_seed");
    let jar = pinned_jar()?;
    let scratch = Scratch::new()?;
    fs::copy(configs.join(MODEL), scratch.0.join(MODEL))?;
    for &(cfg, code, marker, generated, distinct) in CONFIGS {
        let name = format!("{cfg}.cfg");
        fs::copy(configs.join(&name), scratch.0.join(&name))?;
        let result = Command::new("timeout")
            .args(["60s", "java", "-Xmx192m", "-jar"])
            .arg(&jar)
            .args(["-workers", "1", "-metadir"])
            .arg(format!("states-{cfg}"))
            .args(["-config", &name, MODEL])
            .current_dir(&scratch.0)
            .output()?;
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        let summary = format!("{generated} states generated, {distinct} distinct states found");
        if result.status.code() != Some(code)
            || !stdout.contains(marker)
            || !stdout.contains(&summary)
        {
            return Err(format!("{cfg}: {}\n{stdout}\n{stderr}", result.status).into());
        }
        writeln!(io::stdout().lock(), "{cfg}: {marker}; {summary}")?;
    }
    Ok(())
}
