use std::io::Write as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Check<T = ()> = Result<T, Box<dyn Error>>;
type Row = [u64; 3];
type Report = BTreeMap<Row, [u64; 2]>;
const SUITE: &str = "specs/verus/sweep_pending_report";
const SOURCE: &str = "crates/sweep/src/execution/draining.rs";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Check<Self> {
        let root = env::temp_dir().canonicalize()?;
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for i in 0..16 {
            let path = root.join(format!("sweep-pending-{}-{nonce}-{i}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("could not reserve pending-report scratch directory".into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "could not clean {}: {e}",
                self.0.display()
            );
        }
    }
}

fn timed(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command.args(["--kill-after=5s", "60s"]).arg(program);
    command
}

fn run(work: &Path, command: &mut Command, want: i32, markers: &[&str]) -> Check<String> {
    let output = command.current_dir(work).output()?;
    let text = [
        String::from_utf8(output.stdout)?,
        String::from_utf8(output.stderr)?,
    ]
    .concat();
    if output.status.code() != Some(want) || markers.iter().any(|marker| !text.contains(marker)) {
        return Err(format!(
            "{command:?}: expected exit {want} and {markers:?}; got {}\n{text}",
            output.status
        )
        .into());
    }
    Ok(text)
}

fn pin(work: &Path, path: &Path, expected: &str) -> Check {
    let hash = run(
        work,
        timed("sha256sum").stdin(fs::File::open(path)?),
        0,
        &[],
    )?;
    if hash.trim_end() != format!("{expected}  -") {
        return Err(format!("SHA-256 mismatch: {}", path.display()).into());
    }
    Ok(())
}

fn absolute_env(name: &str) -> Check<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("set {name}"))?;
    Ok(PathBuf::from(value).canonicalize()?)
}

fn exact_helper(source: &str) -> Check<String> {
    let start = "\nfn record_pending(\n";
    if source.matches(start).count() != 1 {
        return Err("production record_pending start drift".into());
    }
    let (_, tail) = source
        .split_once(start)
        .ok_or("missing production record_pending")?;
    let (body, _) = tail
        .split_once("\n}\n")
        .ok_or("missing record_pending end")?;
    Ok(format!("fn record_pending(\n{body}\n}}\n"))
}

fn fields<'a>(parts: impl Iterator<Item = &'a str>) -> Check<[u64; 5]> {
    let parsed: Vec<u64> = parts.map(str::parse).collect::<Result<_, _>>()?;
    parsed
        .try_into()
        .map_err(|_| "invalid receipt width".into())
}

fn receipts(rows: impl Iterator<Item = Check<[u64; 5]>>, keys: &BTreeSet<Row>) -> Check<Report> {
    let mut out = BTreeMap::new();
    for row in rows {
        let [pending, latch, prior, result, updated] = row?;
        let key = [pending, latch, prior];
        if !keys.contains(&key) || out.insert(key, [result, updated]).is_some() {
            return Err(format!("duplicate or unexpected receipt key: {key:?}").into());
        }
    }
    if out.len() != keys.len() {
        return Err("incomplete receipt coverage".into());
    }
    Ok(out)
}

fn tlc_row(line: &str) -> Check<[u64; 5]> {
    let line = line
        .strip_prefix("<<\"SWEEP_PENDING\", <<")
        .and_then(|line| line.strip_suffix(">>>>"))
        .ok_or("invalid TLC receipt envelope")?;
    let (inputs, outputs) = line
        .split_once(">>, <<")
        .ok_or("invalid TLC receipt fields")?;
    fields(inputs.split(", ").chain(outputs.split(", ")))
}

fn replace_guard(path: &Path) -> Check {
    let content = fs::read_to_string(path)?;
    if content.matches("if !").count() != 1 {
        return Err(format!("ambiguous guard: {}", path.display()).into());
    }
    fs::write(path, content.replacen("if !", "if false && !", 1))?;
    Ok(())
}

fn native(work: &Path, keys: &BTreeSet<Row>) -> Check<Report> {
    run(
        work,
        timed("rustc").args([
            "--edition",
            "2024",
            "-D",
            "warnings",
            "native.rs",
            "-o",
            "native",
        ]),
        0,
        &[],
    )?;
    let output = run(work, &mut timed(work.join("native")), 0, &[])?;
    receipts(
        output.lines().map(|line| fields(line.split_whitespace())),
        keys,
    )
}

fn main() -> Check {
    let repo = env::current_dir()?.canonicalize()?;
    let suite = repo.join(SUITE);
    let jar = absolute_env("TLA2TOOLS_JAR")?;
    let verus = absolute_env("VERUS_BIN")?;
    let verus_home = absolute_env("VERUS_RUSTUP_HOME")?;
    let scratch = Scratch::new()?;
    let work = &scratch.0;
    for (path, digest) in [
        (
            jar.as_path(),
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
        ),
        (
            verus.as_path(),
            "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
        ),
        (
            &verus.with_file_name("rust_verify"),
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
        ),
    ] {
        pin(work, path, digest)?;
    }
    if !run(work, timed("rustc").arg("--version"), 0, &[])?.starts_with("rustc 1.100.0 ") {
        return Err("native Rust 1.100.0 is required".into());
    }

    const MODEL: &str = "SweepPendingReport.tla";
    for name in [
        MODEL,
        "Positive.cfg",
        "ForgivePending.cfg",
        "native.rs",
        "bridge.rs",
    ] {
        fs::copy(suite.join(name), work.join(name))?;
    }
    let extracted = work.join("record_pending.rs");
    fs::write(
        &extracted,
        exact_helper(&fs::read_to_string(repo.join(SOURCE))?)?,
    )?;
    pin(
        work,
        &extracted,
        "3f102dd7063c5c84ba4523c6a61bc10a14fc2b1a7604872c7b91249f1459aa16",
    )?;

    let keys: BTreeSet<Row> = (0..3)
        .flat_map(|pending| {
            (0..2).flat_map(move |latch| [0, 7].map(move |prior| [pending, latch, prior]))
        })
        .collect();
    let original = native(work, &keys)?;
    let tlc = |cfg: &str| {
        let mut command = timed("java");
        command.args(["-Xmx192m", "-cp"]).arg(&jar).args([
            "tlc2.TLC",
            "-workers",
            "1",
            "-metadir",
            cfg,
            "-config",
            &format!("{cfg}.cfg"),
            MODEL,
        ]);
        command
    };
    let good = run(
        work,
        &mut tlc("Positive"),
        0,
        &[
            "36 states generated, 24 distinct states found",
            "No error has been found",
        ],
    )?;
    let modeled = receipts(
        good.lines()
            .filter(|line| line.starts_with("<<\"SWEEP_PENDING\","))
            .map(tlc_row),
        &keys,
    )?;

    let verifier = || {
        let mut command = timed(&verus);
        command
            .env("RUSTUP_HOME", &verus_home)
            .env_remove("RUSTUP_TOOLCHAIN");
        command
    };
    run(
        work,
        verifier().args(["--compile", "bridge.rs", "-o", "checked"]),
        0,
        &["2 verified, 0 errors"],
    )?;
    let compiled = run(work, &mut timed(work.join("checked")), 0, &[])?;
    let checked = receipts(
        compiled.lines().map(|line| fields(line.split_whitespace())),
        &keys,
    )?;
    if original != modeled || modeled != checked {
        return Err("Rust, TLC and Verus receipts differ".into());
    }

    run(
        work,
        &mut tlc("ForgivePending"),
        12,
        &["Invariant Reportability is violated"],
    )?;
    replace_guard(&extracted)?;
    let changed = native(work, &keys)?;
    let deltas: BTreeSet<Row> = keys
        .iter()
        .copied()
        .filter(|key| changed.get(key) != original.get(key))
        .collect();
    let expected: BTreeSet<Row> = keys
        .iter()
        .copied()
        .filter(|key| key[0] != 0 && key[1] == 0)
        .collect();
    if deltas != expected || deltas.len() != 4 {
        return Err(format!("wrong native mutation deltas: {deltas:?}").into());
    }
    replace_guard(&work.join("bridge.rs"))?;
    run(
        work,
        verifier().args(["--compile", "bridge.rs", "-o", "checked"]),
        1,
        &["postcondition not satisfied"],
    )?;
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "12 exact native, TLC and compiled Verus receipts match; 36 generated / 24 distinct."
    ) {
        panic!("failed printing to stdout: {error}");
    }
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "ForgivePending rejected by TLC, four Rust receipt deltas and the Verus postcondition."
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}
