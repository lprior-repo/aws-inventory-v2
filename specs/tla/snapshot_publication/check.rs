use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs::{self, DirBuilder},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
type Receipt = [u8; 5];

const MODEL: &str = "specs/tla/snapshot_publication";
const JAR_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS_SHA: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const RUST_VERIFY_SHA: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const FRAGMENTS: [(&str, &str, &str, &str, &str); 5] = [
    (
        "run.rs",
        "    let result = collect(",
        "\n}\n\nstruct State",
        "caller result gate",
        "d42c120fe526d1bd102f12f804ca9c2345009f029ef0a1930edc1dba4b5d7b92",
    ),
    (
        "run.rs",
        "        state.complete = page.next.is_none();",
        "\n    Ok(ExportSummary {",
        "EOF, SQL finish, sync and cancellation",
        "5073c0f0dde42e99a72eaa9e6581c754a95c713b95614a496a76f270e164010d",
    ),
    (
        "writer.rs",
        "    pub async fn synchronize(",
        "\n}\n\nstruct Bounded",
        "write flush and sync",
        "a402103583377e286e8b27e9ab728e285bce2e28b91e49cfc91ba861f7d71548",
    ),
    (
        "files.rs",
        "    pub async fn publish(",
        "\n    pub async fn sync_directory",
        "blocking handoff and publication cases",
        "70cf4d91a3acc4659f97fb2e5bf40e4ea1b8c0977a431bcc724c759e6ebc232b",
    ),
    (
        "files.rs",
        "fn sync_directory(path:",
        "\npub(super) fn suffix",
        "directory and discard helpers",
        "dacc1398a83db77fefc687f39b2b4556c57fdd200ac7bee23fac045ff4080cf0",
    ),
];

struct Temp(PathBuf);

impl Temp {
    fn create() -> Result<Self> {
        for retry in 0..32 {
            let path = env::temp_dir().join(format!("snapshot-pub-{}-{retry}", process::id()));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err("no unused temporary directory".into())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "could not remove {}: {error}",
                self.0.display()
            );
        }
    }
}

fn digest(bytes: &[u8]) -> Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .ok_or("missing SHA-256 stdin")?
        .write_all(bytes);
    let output = child.wait_with_output()?;
    write?;
    if !output.status.success() {
        return Err("sha256sum failed".into());
    }
    let text = String::from_utf8(output.stdout)?;
    let hash = text
        .split_whitespace()
        .next()
        .ok_or("missing SHA-256 digest")?;
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid SHA-256 digest".into());
    }
    Ok(hash.to_owned())
}

fn check_source(root: &Path) -> Result {
    let directory = root.join("crates/inventory-read/src/export");
    for (file, start, end, label, expected) in FRAGMENTS {
        let source = fs::read_to_string(directory.join(file))?.replace("\r\n", "\n");
        if source.matches(start).count() != 1 {
            return Err(format!("source anchor changed for {file}: {label}").into());
        }
        let (prefix, after) = source.split_once(start).ok_or("missing fragment start")?;
        let (body, _) = after.split_once(end).ok_or("missing fragment end")?;
        let fragment = &source[prefix.len()..prefix.len() + start.len() + body.len()];
        if digest(fragment.as_bytes())? != expected {
            return Err(format!("reviewed source changed for {file}: {label}").into());
        }
    }
    Ok(())
}

fn pinned(path: &Path, expected: &str) -> Result {
    if digest(&fs::read(path)?)? != expected {
        return Err(format!("unrecognized verifier artifact: {}", path.display()).into());
    }
    Ok(())
}

fn bounded(cwd: &Path, program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command.current_dir(cwd).args(["--kill-after=5s", "90s"]);
    command.arg(program);
    command
}

fn run(command: &mut Command, failure: Option<&str>) -> Result<String> {
    let output = command.output()?;
    let mut text = String::from_utf8(output.stdout)?;
    text.push_str(&String::from_utf8(output.stderr)?);
    let valid = match failure {
        Some(name) => {
            output
                .status
                .code()
                .is_some_and(|code| code != 0 && code != 124 && code != 137)
                && text.contains(name)
        }
        None => output.status.success(),
    };
    if !valid {
        return Err(format!("wrong command result: {command:?}\n{text}").into());
    }
    Ok(text)
}

fn field<'a>(label: &'a str, field_name: &str) -> Result<&'a str> {
    let key = format!("{field_name} = ");
    let (_, after) = label
        .split_once(&key)
        .ok_or_else(|| format!("missing {field_name}"))?;
    if after.contains(&key) {
        return Err(format!("duplicate {field_name}").into());
    }
    if let Some(quoted) = after.strip_prefix(r#"\""#) {
        return Ok(quoted
            .split_once(r#"\""#)
            .ok_or("unterminated DOT field")?
            .0);
    }
    for value in ["TRUE", "FALSE"] {
        if after.strip_prefix(value).is_some_and(|rest| {
            rest.is_empty() || rest.starts_with('\\') || rest.starts_with(char::is_whitespace)
        }) {
            return Ok(value);
        }
    }
    Err(format!("invalid DOT field {field_name}").into())
}

fn code(name: &str, alternatives: &[&str]) -> Result<u8> {
    let index = alternatives
        .iter()
        .position(|&value| value == name)
        .ok_or_else(|| format!("unexpected receipt field {name}"))?;
    Ok(u8::try_from(index)?)
}

fn tlc_rows(dot: &str) -> Result<BTreeSet<Receipt>> {
    let fates = [
        "LinkFailed",
        "Published",
        "PostLinkErrorRetained",
        "PostLinkErrorCleaned",
    ];
    let mut rows = BTreeSet::new();
    for line in dot.lines() {
        let Some((_, label)) = line.split_once(" [label=\"") else {
            continue;
        };
        let Some((label, _)) = label.split_once("\",tooltip=") else {
            continue;
        };
        if !label.contains("phase = ") {
            continue;
        }
        let phase = field(label, "phase")?;
        if !fates.contains(&phase) {
            continue;
        }
        let observed = code(
            field(label, "observed")?,
            &["None", "Failure", "Success", "PublishedError"],
        )?;
        rows.insert([
            u8::from(observed != 0),
            code(phase, &fates)?,
            code(field(label, "output")?, &["FALSE", "TRUE"])?,
            code(field(label, "staging")?, &["FALSE", "TRUE"])?,
            observed,
        ]);
    }
    Ok(rows)
}

fn native_rows(output: &str) -> Result<BTreeSet<Receipt>> {
    let mut rows = BTreeSet::new();
    for line in output.lines() {
        let values = line
            .split_whitespace()
            .map(str::parse::<u8>)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let row: Receipt = values.try_into().map_err(|_| "wrong receipt width")?;
        if !rows.insert(row) {
            return Err("duplicate terminal receipt".into());
        }
    }
    Ok(rows)
}

fn named<'a>(output: &'a str, witness: &str) -> Result<&'a str> {
    output
        .lines()
        .find(|line| line.contains(witness))
        .ok_or_else(|| format!("missing {witness}: {output}").into())
}

fn verus_command(work: &Path, binary: &Path) -> Command {
    let mut cmd = bounded(work, binary);
    if let Some(home) = env::var_os("VERUS_RUSTUP_HOME").filter(|home| !home.is_empty()) {
        cmd.env("RUSTUP_HOME", home);
    }
    cmd.env_remove("RUSTUP_TOOLCHAIN");
    cmd
}

fn main() -> Result {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    if args.next().is_some() {
        return Err("usage: snapshot_publication_check [repo-root]".into());
    }
    check_source(&root)?;
    let here = root.join(MODEL);
    let jar = fs::canonicalize(env::var_os("TLA2TOOLS_JAR").ok_or("set TLA2TOOLS_JAR")?)?;
    let verus = fs::canonicalize(env::var_os("VERUS_BIN").ok_or("set VERUS_BIN")?)?;
    pinned(&jar, JAR_SHA)?;
    pinned(&verus, VERUS_SHA)?;
    pinned(&verus.with_file_name("rust_verify"), RUST_VERIFY_SHA)?;
    let work = Temp::create()?;
    let work = &work.0;
    for file in [
        "SnapshotPublication.tla",
        "Source.cfg",
        "SkipSync.cfg",
        "Cancel.cfg",
    ] {
        fs::copy(here.join(file), work.join(file))?;
    }
    let tlc = |config: &str, dump: bool| {
        let mut cmd = bounded(work, "java");
        cmd.args(["-Xmx192m", "-jar"])
            .arg(&jar)
            .args(["-workers", "1"]);
        if dump {
            cmd.args(["-dump", "dot", "states.dot"]);
        }
        cmd.args(["-config", config, "SnapshotPublication"]);
        cmd
    };
    let source = run(&mut tlc("Source", true), None)?;
    named(&source, "No error has been found")?;
    let counts = named(&source, "21 distinct states found, 0 states left on queue")?;
    for (variant, invariant) in [
        ("SkipSync", "CompleteBeforeLink"),
        ("Cancel", "NoAbortAfterDispatch"),
    ] {
        let expect = format!("Invariant {invariant} is violated");
        let negative = run(&mut tlc(variant, false), Some(&expect))?;
        writeln!(io::stdout().lock(), "{}", named(&negative, &expect)?)?;
    }
    let executable = work.join("receipt");
    let receipt = here.join("receipt.rs");
    let proof = run(
        verus_command(work, &verus)
            .arg("--compile")
            .arg(&receipt)
            .arg("-o")
            .arg(&executable),
        None,
    )?;
    named(&proof, "2 verified, 0 errors")?;
    let verified = native_rows(&run(&mut bounded(work, executable), None)?)?;
    let modeled = tlc_rows(&fs::read_to_string(work.join("states.dot"))?)?;
    if modeled != verified || modeled.len() != 8 {
        return Err(format!("TLC and Verus mismatch: {modeled:?} != {verified:?}").into());
    }
    let mutant = work.join("retain_waiter.rs");
    let source = fs::read_to_string(receipt)?;
    let before = "if !waiting { 0 }";
    if source.matches(before).count() != 1 {
        return Err("Verus mutant anchor not unique".into());
    }
    fs::write(&mutant, source.replace(before, "if !waiting { 2 }"))?;
    run(
        verus_command(work, &verus).arg(mutant),
        Some("postcondition not satisfied"),
    )?;
    let mut output = io::stdout().lock();
    writeln!(output, "{counts}")?;
    writeln!(
        output,
        "TLC (including liveness) and compiled Verus agree on eight terminal rows;"
    )?;
    writeln!(
        output,
        "TLC's skip-sync and dropped-dispatch mutants and Verus's false-ack mutant failed."
    )?;
    Ok(())
}
