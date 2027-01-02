use std::io::Write as _;
use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Check<T = ()> = Result<T, Box<dyn Error>>;
type Row = [u8; 3];
const SUITE: &str = "specs/verus/sweep_page_cancel_receipts";
const SETTLEMENT: &str = "crates/sweep/src/execution/page/settlement.rs";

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
            let path = root.join(format!("page-cancel-{}-{nonce}-{i}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("could not reserve page-cancel scratch directory".into())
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
        return Err(format!("unexpected pin for {}", path.display()).into());
    }
    Ok(())
}

fn absolute_env(name: &str) -> Check<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("set {name}"))?;
    Ok(PathBuf::from(value).canonicalize()?)
}

fn once(source: &str, from: &str, to: &str) -> Check<String> {
    if source.matches(from).count() != 1 {
        return Err(format!("mutation or template anchor drift: {from:?}").into());
    }
    Ok(source.replacen(from, to, 1))
}

fn extract<'a>(source: &'a str, start: &str, end: &str) -> Check<&'a str> {
    if source
        .lines()
        .filter(|line| line.starts_with(start))
        .count()
        != 1
    {
        return Err(format!("production classifier start drift: {start:?}").into());
    }
    let source = source
        .strip_prefix(start)
        .map(|_| source)
        .or_else(|| {
            source
                .split_once(&format!("\n{start}"))
                .and_then(|(before, _)| source.get(before.len().checked_add(1)?..))
        })
        .ok_or("production classifier start missing")?;
    let (body, _) = source
        .split_once(end)
        .ok_or("production classifier end missing")?;
    source
        .get(
            ..body
                .len()
                .checked_add(end.len())
                .ok_or("classifier length overflow")?,
        )
        .ok_or_else(|| "production classifier invalid span".into())
}

fn rows(text: &str) -> Check<Vec<Row>> {
    text.lines()
        .filter_map(|line| {
            line.strip_prefix("<<")
                .and_then(|line| line.strip_suffix(">>"))
        })
        .map(|line| {
            let fields: Vec<u8> = line
                .split(", ")
                .map(|field| {
                    if field.len() != 1 || !field.as_bytes().iter().all(u8::is_ascii_digit) {
                        return Err("invalid receipt field".into());
                    }
                    Ok(field.parse()?)
                })
                .collect::<Check<_>>()?;
            fields
                .try_into()
                .map_err(|_| "invalid receipt width".into())
        })
        .collect()
}

fn native(work: &Path, source: &str) -> Check<Vec<Row>> {
    fs::write(work.join("native.rs"), source)?;
    run(
        work,
        timed("rustc").args(["--edition=2024", "native.rs", "-o", "native"]),
        0,
        &[],
    )?;
    rows(&run(work, &mut timed(work.join("native")), 0, &[])?)
}

fn main() -> Check {
    let mut args = env::args_os().skip(1);
    let repo = args
        .next()
        .map_or_else(env::current_dir, |path| PathBuf::from(path).canonicalize())?;
    if args.next().is_some() {
        return Err("usage: check-sweep-page-cancel [checkout]".into());
    }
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
    let source = fs::read_to_string(repo.join(SETTLEMENT))?;
    let arm = extract(
        &source,
        "        SweepError::Api(inventory_engine::limiter::ApiError::Cancelled) => {",
        "\n        }",
    )?;
    let release = extract(&source, "async fn release(", "\n}")?;
    let projection = work.join("projection.rs");
    fs::write(&projection, format!("{arm}\n{release}\n"))?;
    pin(
        work,
        &projection,
        "867989f2252e64343f7f4ac0e519c3fb43188de54c7c70d21cb5372e1dc0e7bf",
    )?;
    let template = fs::read_to_string(suite.join("native.rs.in"))?;
    let body = once(&once(&template, "@RELEASE@", release)?, "@CANCEL@", arm)?;
    let observed = native(work, &body)?;
    let mutated = native(
        work,
        &once(
            &body,
            "release(store, lease).await?;",
            "let _ = release(store, lease).await;",
        )?,
    )?;
    if observed == mutated || mutated != [[0, 1, 1], [1, 1, 0], [2, 1, 0], [3, 1, 0]] {
        return Err("native hard-error control missed".into());
    }

    const MODEL: &str = "PageCancelReceipt.tla";
    for file in [
        MODEL,
        "Good.cfg",
        "DropHard.cfg",
        "RequeueStale.cfg",
        "proof.rs",
    ] {
        fs::copy(suite.join(file), work.join(file))?;
    }
    let tlc = |name: &str| {
        let mut command = timed("java");
        command.args(["-Xmx192m", "-jar"]).arg(&jar).args([
            "-workers",
            "1",
            "-metadir",
            name,
            "-config",
            &format!("{name}.cfg"),
            MODEL,
        ]);
        command
    };
    let good = run(
        work,
        &mut tlc("Good"),
        0,
        &["8 states generated, 8 distinct states found"],
    )?;
    let expected = rows(&good)?;
    let observed_set: BTreeSet<_> = observed.iter().collect();
    let expected_set: BTreeSet<_> = expected.iter().collect();
    if expected.len() != 4
        || observed.len() != 4
        || observed_set.len() != 4
        || expected_set != observed_set
    {
        return Err("native and TLC receipts differ".into());
    }
    for name in ["DropHard", "RequeueStale"] {
        run(
            work,
            &mut tlc(name),
            12,
            &["Invariant Receipt is violated."],
        )?;
    }

    let verifier = || {
        let mut command = timed(&verus);
        command
            .env("RUSTUP_HOME", &verus_home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        command
    };
    run(
        work,
        verifier().args(["--compile", "-o", "proof", "proof.rs"]),
        0,
        &["1 verified, 0 errors"],
    )?;
    if rows(&run(work, &mut timed(work.join("proof")), 0, &[])?)? != observed {
        return Err("compiled Verus differs from native".into());
    }
    let proof = fs::read_to_string(work.join("proof.rs"))?;
    for (before, after) in [
        ("_ => (reply, false)", "_ => (1, false)"),
        ("1 => (1, false)", "1 => (1, true)"),
    ] {
        fs::write(work.join("negative.rs"), once(&proof, before, after)?)?;
        run(
            work,
            verifier().arg("negative.rs"),
            1,
            &["postcondition not satisfied"],
        )?;
    }
    let census = good
        .lines()
        .find(|line| line.contains("states generated,") && line.contains("distinct states found"))
        .ok_or("missing TLC state census")?;
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "{census} Four matching native/TLC/compiled Verus receipts {observed:?}; hard-error and stale-requeue controls rejected"
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}
