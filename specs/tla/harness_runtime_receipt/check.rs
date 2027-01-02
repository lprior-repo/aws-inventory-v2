use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs::{self, DirBuilder},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
struct Temp(PathBuf, bool);
impl Temp {
    fn create(label: &str) -> Result<Self> {
        for counter in 0..32 {
            let path = env::temp_dir().join(format!("{label}-{}-{counter}", process::id()));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path, true)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err("no unused temporary directory".into())
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if self.1
            && let Err(error) = fs::remove_dir_all(&self.0)
        {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "cannot remove {}: {error}",
                self.0.display()
            );
        }
    }
}

fn require(ok: bool, diagnosis: impl Into<Box<dyn Error>>) -> Result {
    if ok { Ok(()) } else { Err(diagnosis.into()) }
}

fn command(cwd: &Path, binary: impl AsRef<std::ffi::OsStr>, seconds: u16) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.current_dir(cwd)
        .arg("--kill-after=5s")
        .arg(format!("{seconds}s"))
        .arg(binary);
    cmd
}

fn run(cmd: &mut Command, expected: i32) -> Result<String> {
    let output = cmd.output()?;
    let mut text = String::from_utf8(output.stdout)?;
    text.push_str(&String::from_utf8(output.stderr)?);
    require(
        output.status.code() == Some(expected),
        format!(
            "unexpected exit {:?}, expected {expected}\n{}",
            output.status.code(),
            text.lines()
                .rev()
                .take(24)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n")
        ),
    )?;
    Ok(text)
}

fn digest(path: &Path) -> Result<String> {
    let mut cmd = Command::new("sha256sum");
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut input = child.stdin.take().ok_or("checksum stdin unavailable")?;
    let feed = input.write_all(&fs::read(path)?);
    drop(input);
    let output = child.wait_with_output()?;
    feed?;
    require(output.status.success(), "sha256sum failed")?;
    let line = String::from_utf8(output.stdout)?;
    let hash = line
        .split_whitespace()
        .next()
        .ok_or("missing SHA-256 digest")?;
    require(
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid SHA-256 digest",
    )?;
    Ok(hash.to_owned())
}

fn env_path(key: &str) -> Result<PathBuf> {
    Ok(fs::canonicalize(
        env::var_os(key).ok_or_else(|| format!("set {key}"))?,
    )?)
}

type LockIdentity = (String, String, String, String);

fn lock_identity(section: &str) -> Result<Option<LockIdentity>> {
    let mut values = BTreeMap::new();
    for line in section.lines() {
        if line.starts_with('[') {
            break;
        }
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        if !["name", "version", "source", "checksum"].contains(&key) {
            continue;
        }
        let literal = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or("invalid lock string")?;
        require(
            !literal.contains(['"', '\\']),
            "unsupported canonical Cargo.lock string",
        )?;
        require(
            values.insert(key, literal).is_none(),
            "duplicate lock identity field",
        )?;
    }
    if !values.contains_key("source") {
        return Ok(None);
    }
    let checksum = values.get("checksum").copied().unwrap_or_default();
    let get = |key| {
        values
            .get(key)
            .map(|x| (*x).to_owned())
            .ok_or("missing lock identity field")
    };
    Ok(Some((
        get("name")?,
        get("version")?,
        get("source")?,
        checksum.to_owned(),
    )))
}

fn checkout_lock(path: &Path) -> Result<BTreeSet<LockIdentity>> {
    let text = fs::read_to_string(path)?;
    let mut selected = BTreeSet::new();
    for section in text.split("[[package]]").skip(1) {
        if let Some(identity) = lock_identity(section)? {
            require(
                selected.insert(identity),
                "duplicate registry lock identity",
            )?;
        }
    }
    require(!selected.is_empty(), "empty lock identity set")?;
    Ok(selected)
}

const HERE: &str = "specs/tla/harness_runtime_receipt";
const MODEL: &str = "HarnessRuntimeReceipt";
const RUNTIME: &str = "crates/harness/src/postgres/runtime.rs";
const RUNTIME_SHA: &str = "61ae020aa17249de5d86d42191b3f9fdbf703c0bc50f32024d39eb8ec6d2ea2d";
const JAR_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS_SHA: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const RUST_VERIFY_SHA: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";
const ALL: [&str; 6] = [
    "ExitZero",
    "ExitNonzero",
    "TimeoutRelease",
    "SpawnIo",
    "WaitIo",
    "KillIo",
];
const NATIVE: [&str; 4] = ["ExitZero", "ExitNonzero", "TimeoutRelease", "SpawnIo"];
const MANIFEST: &str = r#"[package]
name = "runtime-receipt"
version = "0.0.0"
edition = "2024"
[dependencies]
tokio = { version = "=1.54.1", features = ["rt", "macros", "process", "time"] }
[profile.dev]
debug = 0
incremental = false
"#;
type Rows = BTreeMap<String, Vec<String>>;

fn check_keys(rows: &Rows, expected: &[&str]) -> Result {
    let keys = rows.keys().map(String::as_str).collect::<BTreeSet<_>>();
    require(
        keys == expected.iter().copied().collect(),
        format!("unexpected receipt keys: {keys:?}"),
    )
}

fn add_row(rows: &mut Rows, fields: Vec<String>, width: usize) -> Result {
    require(
        fields.len() == width,
        format!("unexpected receipt width: {fields:?}"),
    )?;
    let mut fields = fields.into_iter();
    let name = fields.next().ok_or("missing case")?;
    require(
        rows.insert(name, fields.collect()).is_none(),
        "duplicate receipt",
    )
}

fn tsv_rows(text: &str, cases: &[&str], width: usize, ignore_noise: bool) -> Result<Rows> {
    let mut rows = Rows::new();
    for line in text.lines() {
        if ignore_noise && !line.contains('\t') {
            continue;
        }
        add_row(
            &mut rows,
            line.split('\t').map(str::to_owned).collect(),
            width,
        )?;
    }
    check_keys(&rows, cases)?;
    Ok(rows)
}

fn pinned(path: &Path, expected: &str) -> Result {
    require(
        digest(path)? == expected,
        format!("SHA-256 mismatch: {}", path.display()),
    )
}

fn harness_runtime(repo: &Path, work: &Path) -> Result<Rows> {
    let source = repo.join(RUNTIME);
    pinned(&source, RUNTIME_SHA)?;
    fs::create_dir(work.join("src"))?;
    let path = work.join("src/runtime.rs");
    fs::copy(&source, &path)?;
    fs::copy(
        repo.join(HERE).join("native.rs.in"),
        work.join("src/main.rs"),
    )?;
    fs::write(work.join("Cargo.toml"), MANIFEST)?;
    fs::copy(repo.join("Cargo.lock"), work.join("Cargo.lock"))?;
    let native = |binary| {
        let mut cmd = command(work, binary, 90);
        cmd.env("RUSTUP_TOOLCHAIN", "1.100.0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_TARGET_DIR", work.join("target"))
            .env("CARGO_INCREMENTAL", "0");
        cmd
    };
    require(
        run(native("rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "wrong native Rust",
    )?;
    run(
        native("cargo").args(["metadata", "--offline", "--format-version", "1"]),
        0,
    )?;
    let selected = checkout_lock(&work.join("Cargo.lock"))?;
    require(
        selected.is_subset(&checkout_lock(&repo.join("Cargo.lock"))?),
        "fixture dependencies differ",
    )?;
    let run_native = |status| {
        run(
            native("cargo").args(["run", "--offline", "--locked", "--quiet"]),
            status,
        )
    };
    let observed = tsv_rows(&run_native(0)?, &NATIVE, 2, true)?;
    let original = "return Err(HarnessError::invalid(\n                \"container runtime exceeded its deadline\",\n            ));";
    let body = fs::read_to_string(source)?;
    require(
        body.matches(original).count() == 1,
        "native mutation anchor changed",
    )?;
    fs::write(path, body.replace(original, "return Ok(());"))?;
    let negative = run_native(1)?;
    require(
        negative.contains("expected Deadline for TimeoutRelease, observed Ok"),
        negative,
    )?;
    writeln!(
        io::stdout().lock(),
        "{} real native child result receipts, {} exact locked dependencies; false timeout success rejected",
        observed.len(),
        selected.len()
    )?;
    Ok(observed)
}

fn tlc_receipts(repo: &Path, work: &Path, jar: &Path) -> Result<Rows> {
    for file in [
        "HarnessRuntimeReceipt.tla",
        "HarnessRuntimeReceipt.cfg",
        "HarnessRuntimeReceiptSkipReap.cfg",
    ] {
        fs::copy(repo.join(HERE).join(file), work.join(file))?;
    }
    let check = |name: &str, status| {
        run(
            command(work, "java", 90)
                .args(["-Xmx192m", "-jar"])
                .arg(jar)
                .args([
                    "-workers",
                    "1",
                    "-metadir",
                    &format!("states-{name}"),
                    "-config",
                    &format!("{name}.cfg"),
                    "HarnessRuntimeReceipt.tla",
                ]),
            status,
        )
    };
    let source = check(MODEL, 0)?;
    require(
        source.contains("26 states generated, 20 distinct states found, 0 states left on queue"),
        "unexpected TLC state count",
    )?;
    let mut rows = Rows::new();
    for line in source
        .lines()
        .filter(|line| line.contains("<<\"RUNTIME_RECEIPT\""))
    {
        let (_, tail) = line
            .split_once("<<\"RUNTIME_RECEIPT\", ")
            .ok_or("missing TLC receipt prefix")?;
        let (fields, _) = tail.split_once(">>").ok_or("missing TLC receipt suffix")?;
        let fields = fields
            .split(", ")
            .map(|value| {
                if let Some(value) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                    return Ok(value.to_owned());
                }
                match value {
                    "TRUE" => Ok("true".into()),
                    "FALSE" => Ok("false".into()),
                    _ => Err("invalid TLC field"),
                }
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        add_row(&mut rows, fields, 3)?;
    }
    check_keys(&rows, &ALL)?;
    let negative = check("HarnessRuntimeReceiptSkipReap", 12)?;
    require(
        negative.contains("Invariant DeadlineAfterReap is violated.")
            && negative.contains("16 distinct states found"),
        negative,
    )?;
    Ok(rows)
}

fn verus_receipts(repo: &Path, work: &Path, tool: &Path) -> Result<Rows> {
    let source = repo.join("specs/verus/harness_runtime_receipt/receipt.rs");
    let home = env_path("VERUS_RUSTUP_HOME")?;
    let verus = || {
        let mut cmd = command(work, tool, 90);
        cmd.env("RUSTUP_HOME", &home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    fs::copy(&source, work.join("receipt.rs"))?;
    let proof = run(
        verus().args(["--compile", "receipt.rs", "-o", "verus-receipts"]),
        0,
    )?;
    require(proof.contains("1 verified, 0 errors"), proof)?;
    let lines = run(&mut command(work, work.join("verus-receipts"), 90), 0)?;
    let raw = fs::read_to_string(source)?;
    let marker = "Cause::TimeoutRelease => Receipt { report: Report::Deadline, reaped: true },";
    require(
        raw.matches(marker).count() == 1,
        "Verus mutation anchor changed",
    )?;
    fs::write(
        work.join("mutant.rs"),
        raw.replace(marker, &marker.replace("true", "false")),
    )?;
    let negative = run(verus().arg("mutant.rs"), 1)?;
    require(
        negative.contains("postcondition not satisfied")
            && negative.contains("0 verified, 1 errors"),
        negative,
    )?;
    tsv_rows(&lines, &ALL, 3, false)
}

fn main() -> Result {
    let mut args = env::args_os().skip(1);
    let repo = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    require(
        args.next().is_none(),
        "usage: harness_runtime_receipt_check [repo-root]",
    )?;
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    pinned(&jar, JAR_SHA)?;
    pinned(&verus, VERUS_SHA)?;
    pinned(&verus.with_file_name("rust_verify"), RUST_VERIFY_SHA)?;
    let tmp = Temp::create("harness-runtime-receipt")?;
    let work = &tmp.0;
    let model = tlc_receipts(&repo, work, &jar)?;
    let proof = verus_receipts(&repo, work, &verus)?;
    require(
        model == proof,
        format!("TLC and Verus disagree: {model:?} != {proof:?}"),
    )?;
    let native = harness_runtime(&repo, work)?;
    require(
        native.iter().all(|(key, row)| {
            model
                .get(key)
                .is_some_and(|other| other.first() == row.first())
        }),
        format!("TLC and native projections differ: {model:?} != {native:?}"),
    )?;
    writeln!(
        io::stdout().lock(),
        "6 TLC/Verus receipts, 4 native result projections, three negative controls passed"
    )?;
    Ok(())
}
