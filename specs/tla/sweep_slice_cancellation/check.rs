//! Standalone checker; see README.md for arguments and toolchain requirements.
use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type AnyError = Box<dyn std::error::Error>;

fn step(command: &mut Command, code: i32, markers: &[&str]) -> Result<(), AnyError> {
    let output = command.output()?;
    let out = String::from_utf8_lossy(&output.stdout);
    let err = String::from_utf8_lossy(&output.stderr);
    if output.status.code() != Some(code)
        || !markers
            .iter()
            .all(|marker| out.contains(marker) || err.contains(marker))
    {
        return Err(
            io::Error::other(format!("{command:?}: {}\n{out}\n{err}", output.status)).into(),
        );
    }
    for line in out
        .lines()
        .chain(err.lines())
        .filter(|line| markers.iter().any(|marker| line.contains(marker)))
    {
        println!("{line}");
    }
    Ok(())
}

fn once(source: &str, from: &str, to: &str) -> Result<String, AnyError> {
    if source.matches(from).count() != 1 {
        return Err(io::Error::other(format!("expected one occurrence of {from:?}")).into());
    }
    Ok(source.replacen(from, to, 1))
}

fn run() -> Result<(), AnyError> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [repo, suite, scratch, jar, verus] = args.as_slice() else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "usage: check REPO SUITE NEW_SCRATCH TLC_JAR VERUS",
        )
        .into());
    };
    let repo = repo.canonicalize()?;
    let suite = suite.canonicalize()?;
    let jar = jar.canonicalize()?;
    let verus = verus.canonicalize()?;
    // An already-existing scratch directory is an error: no overwrites.
    fs::create_dir(scratch)?;
    let scratch = scratch.canonicalize()?;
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
    let src = fs::read_to_string(repo.join("crates/sweep/src/execution/draining/slice_latch.rs"))?;
    fs::write(scratch.join("exact.rs"), &src)?;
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

    for (cfg, code, marker) in [
        (
            "Positive",
            0,
            "Model checking completed. No error has been found.",
        ),
        (
            "MissingGuard",
            12,
            "Error: Invariant CancellationSkipsSample is violated.",
        ),
        (
            "LateControl",
            12,
            "Error: Invariant NoLateAllow is violated.",
        ),
    ] {
        step(
            Command::new("java")
                .current_dir(&scratch)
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
            &[marker],
        )?;
    }

    for (src, bin, code, marker) in [
        ("native.rs", "native", 0, "4 passed; 0 failed"),
        (
            "native_mutant.rs",
            "native_mutant",
            101,
            "2 passed; 2 failed",
        ),
    ] {
        let status = Command::new("rustc")
            .current_dir(&scratch)
            .args(["--test", "--edition", "2024", src, "-o", bin])
            .status()?;
        if !status.success() {
            return Err(io::Error::other(format!("native compile failed: {src}: {status}")).into());
        }
        step(
            Command::new(scratch.join(Path::new(bin))).current_dir(&scratch),
            code,
            &[marker],
        )?;
    }

    step(
        Command::new(&verus)
            .current_dir(&scratch)
            .arg("slice_cancellation_verus.rs"),
        0,
        &["2 verified, 0 errors"],
    )?;
    step(
        Command::new(&verus)
            .current_dir(&scratch)
            .arg("verus_missing_guard.rs"),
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
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
