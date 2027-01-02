use std::{
    env,
    fs::{self, DirBuilder, File},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type AnyError = Box<dyn std::error::Error>;
const TIMEOUT: Duration = Duration::from_secs(120);
const MAX_OUTPUT_BYTES: u64 = 4 * 1024 * 1024;
const SUITE: &str = "specs/tla/sweep_slice_cancellation";
const LATCH: &str = "crates/sweep/src/execution/draining/slice_latch.rs";
const DRAINING: &str = "crates/sweep/src/execution/draining.rs";

struct Scratch(PathBuf);

impl Scratch {
    fn create() -> Result<Self, AnyError> {
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let parent = env::temp_dir().canonicalize()?;
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for attempt in 0..16 {
            let path = parent.join(format!(
                "sweep-slice-proof-{}-{epoch}-{attempt}",
                std::process::id()
            ));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        }
        Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "could not reserve scratch directory",
        )
        .into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "could not clean {}: {err}",
                self.0.display()
            );
        }
    }
}

struct Check<'a> {
    scratch: &'a Path,
    deadline: Instant,
}

impl Check<'_> {
    fn run(&self, command: &mut Command, code: i32, markers: &[&str]) -> Result<String, AnyError> {
        if Instant::now() >= self.deadline {
            return Err(io::Error::new(ErrorKind::TimedOut, "proof time budget exhausted").into());
        }
        let stdout = self.scratch.join("step.stdout");
        let stderr = self.scratch.join("step.stderr");
        let mut child = command
            .current_dir(self.scratch)
            .stdout(File::create(&stdout)?)
            .stderr(File::create(&stderr)?)
            .spawn()?;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= self.deadline {
                let _kill = child.kill();
                let _reap = child.wait();
                return Err(io::Error::new(ErrorKind::TimedOut, format!("{command:?}")).into());
            }
            thread::sleep(Duration::from_millis(25));
        };
        let out = read_log(&stdout)?;
        let err = read_log(&stderr)?;
        if status.code() != Some(code)
            || !markers
                .iter()
                .all(|marker| out.contains(marker) || err.contains(marker))
        {
            return Err(io::Error::other(format!("{command:?}: {status}\n{out}\n{err}")).into());
        }
        for line in out
            .lines()
            .chain(err.lines())
            .filter(|line| markers.iter().any(|marker| line.contains(marker)))
        {
            writeln!(io::stdout().lock(), "{line}")?;
        }
        Ok(out)
    }

    fn pin(&self, path: &Path, expected: &str) -> Result<(), AnyError> {
        let hash = self.run(Command::new("sha256sum").stdin(File::open(path)?), 0, &[])?;
        if hash.trim_end() != format!("{expected}  -") {
            return Err(io::Error::other(format!(
                "unexpected pin for {}; review before rebinding",
                path.display()
            ))
            .into());
        }
        Ok(())
    }
}

fn read_log(path: &Path) -> Result<String, AnyError> {
    let mut out = Vec::new();
    File::open(path)?
        .take(MAX_OUTPUT_BYTES + 1)
        .read_to_end(&mut out)?;
    if u64::try_from(out.len())? > MAX_OUTPUT_BYTES {
        return Err(io::Error::other("proof command output exceeded 4 MiB").into());
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn once(source: &str, from: &str, to: &str) -> Result<String, AnyError> {
    if source.matches(from).count() != 1 {
        return Err(io::Error::other(format!("expected one occurrence of {from:?}")).into());
    }
    Ok(source.replacen(from, to, 1))
}

fn env_path(name: &str) -> Result<PathBuf, AnyError> {
    let value = env::var_os(name)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, format!("set {name}")))?;
    Ok(PathBuf::from(value).canonicalize()?)
}

fn run() -> Result<(), AnyError> {
    if env::args_os().len() != 1 {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "run without arguments from the AWS Inventory v2 checkout",
        )
        .into());
    }
    let repo = env::current_dir()?.canonicalize()?;
    let suite = repo.join(SUITE);
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let scratch_dir = Scratch::create()?;
    let scratch = &scratch_dir.0;
    let check = Check {
        scratch,
        deadline: Instant::now() + TIMEOUT,
    };

    let latch_path = repo.join(LATCH);
    let latch_hash = check
        .run(
            Command::new("sha256sum").stdin(File::open(&latch_path)?),
            0,
            &[],
        )?
        .trim_end()
        .split_whitespace()
        .next()
        .ok_or_else(|| io::Error::other("empty sha256sum output for slice_latch.rs"))?
        .to_owned();
    for (path, expected) in [
        (
            repo.join(DRAINING),
            "6461753bc0af046fa56178ecbce8bcf0263d75de49aa35e18bdfef29706802de",
        ),
        (
            jar.clone(),
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
        ),
    ] {
        check.pin(&path, expected)?;
    }
    if !check
        .run(Command::new("rustc").arg("--version"), 0, &[])?
        .starts_with("rustc 1.100.0 ")
    {
        return Err(io::Error::other("use the native Rust 1.100.0 toolchain").into());
    }
    fs::create_dir(scratch.join("drain"))?;
    for name in [
        "SliceCancellation.tla",
        "Positive.cfg",
        "MissingGuard.cfg",
        "LateControl.cfg",
        "native.rs",
        "slice_cancellation_verus.rs",
    ] {
        fs::copy(suite.join(name), scratch.join(name))?;
    }
    let src = fs::read_to_string(repo.join(LATCH))?;
    fs::write(scratch.join("exact.rs"), &src)?;
    check.pin(&scratch.join("exact.rs"), &latch_hash)?;
    fs::write(
        scratch.join("native_mutant_helper.rs"),
        once(
            &src,
            "exhausted.load(Relaxed) || cancelled()",
            "exhausted.load(Relaxed)",
        )?,
    )?;
    let harness = fs::read_to_string(scratch.join("native.rs"))?;
    fs::write(
        scratch.join("native_mutant.rs"),
        once(&harness, "exact.rs", "native_mutant_helper.rs")?,
    )?;
    let proof = fs::read_to_string(scratch.join("slice_cancellation_verus.rs"))?;
    fs::write(
        scratch.join("verus_missing_guard.rs"),
        once(
            &proof,
            "phase: if cancelled { Phase::Stop } else { Phase::Sample },",
            "phase: Phase::Sample,",
        )?,
    )?;

    for (cfg, code, markers) in [
        (
            "Positive",
            0,
            &["Model checking completed. No error has been found."][..],
        ),
        (
            "MissingGuard",
            12,
            &["Error: Invariant CancellationSkipsSample is violated."][..],
        ),
        (
            "LateControl",
            12,
            &["Error: Invariant NoLateAllow is violated."][..],
        ),
    ] {
        check.run(
            Command::new("java")
                .arg("-Xmx192m")
                .arg("-cp")
                .arg(&jar)
                .args([
                    "tlc2.TLC",
                    "-workers",
                    "1",
                    "-metadir",
                    cfg,
                    "-config",
                    &format!("{cfg}.cfg"),
                    "SliceCancellation.tla",
                ]),
            code,
            markers,
        )?;
    }

    for (src, bin, code, markers) in [
        ("native.rs", "native", 0, &["4 passed; 0 failed"][..]),
        (
            "native_mutant.rs",
            "native_mutant",
            101,
            &[
                "2 passed; 2 failed",
                "cancellation_during_clear_sample_revokes_permission ... FAILED",
                "cancellation_does_not_sample_or_latch_expiration ... FAILED",
            ][..],
        ),
    ] {
        check.run(
            Command::new("rustc").args(["--test", "--edition", "2024", src, "-o", bin]),
            0,
            &[],
        )?;
        check.run(&mut Command::new(scratch.join(bin)), code, markers)?;
    }

    let verifier = |file: &str| {
        let mut command = Command::new(&verus);
        command.arg(file);
        if let Some(home) = env::var_os("VERUS_RUSTUP_HOME") {
            command
                .env("RUSTUP_HOME", home)
                .env("RUSTUP_TOOLCHAIN", "1.100.1");
        }
        command
    };
    check.run(
        &mut verifier("slice_cancellation_verus.rs"),
        0,
        &["2 verified, 0 errors"],
    )?;
    check.run(
        &mut verifier("verus_missing_guard.rs"),
        1,
        &[
            "1 verified, 1 errors",
            "error: postcondition not satisfied",
            "ensures inv(read(s, latched)), inv(check(s, cancelled)),",
        ],
    )?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _diagnostic = writeln!(io::stderr().lock(), "{err}");
            ExitCode::FAILURE
        }
    }
}
