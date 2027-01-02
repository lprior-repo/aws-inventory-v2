use std::io::Write as _;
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
struct Temp(PathBuf);

impl Temp {
    fn create() -> Result<Self> {
        for retry in 0..32 {
            let path = env::temp_dir().join(format!("rebuild-probe-{}-{retry}", process::id()));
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
            let _ = writeln!(
                io::stderr().lock(),
                "could not remove {}: {error}",
                self.0.display()
            );
        }
    }
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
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

type Rows = BTreeSet<String>;
const REL: &str = "specs/verus/graph_rebuild_probe_receipts";
const SOURCE: &str = "crates/engine/src/inventory/projection/runner/rebuild.rs";
const CALLER: &str = "crates/engine/src/inventory/projection/runner.rs";

fn need(ok: bool, msg: impl Into<Box<dyn Error>>) -> Result {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn run(cmd: &mut Command, code: i32) -> Result<String> {
    let out = cmd.output()?;
    let mut text = String::from_utf8(out.stdout)?;
    text.push_str(&String::from_utf8(out.stderr)?);
    need(
        out.status.code() == Some(code),
        format!("{cmd:?}: {:?}\n{text}", out.status.code()),
    )?;
    Ok(text)
}
fn pin_env(key: &str, expected: &str) -> Result<PathBuf> {
    let path = fs::canonicalize(env::var_os(key).ok_or_else(|| format!("set {key}"))?)?;
    pinned(&path, expected)?;
    Ok(path)
}
fn add(rows: &mut Rows, row: &str) -> Result {
    let fields = row.split(',').collect::<Vec<_>>();
    need(
        fields.len() == 8
            && fields
                .iter()
                .all(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit())),
        format!("bad receipt: {row}"),
    )?;
    need(
        rows.insert(row.to_owned()),
        format!("duplicate receipt: {row}"),
    )
}
fn rows(text: &str) -> Result<Rows> {
    let mut rows = Rows::new();
    for row in text.lines() {
        add(&mut rows, row)?;
    }
    Ok(rows)
}
fn change(text: &str, before: &str, after: &str) -> Result<String> {
    need(
        text.matches(before).count() == 1,
        format!("mutation site drift: {before}"),
    )?;
    Ok(text.replacen(before, after, 1))
}
fn collect(log: &str, projection: &mut Rows) -> Result {
    for line in log
        .lines()
        .filter_map(|l| l.strip_prefix("<<\"REBUILD_PROBE\", "))
    {
        let body = line.strip_suffix(">>").ok_or("bad TLC row")?;
        add(projection, &format!("2,{}", body.replace(", ", ",")))?;
    }
    Ok(())
}

fn model(here: &Path, work: &Path, jar: &Path) -> Result<Rows> {
    let name = "RebuildProbeReceipt.tla";
    fs::copy(here.join(name), work.join(name))?;
    let mut projection = Rows::new();
    for variant in ["good", "skip-probe", "project-probe", "swallow-error"] {
        let cfg = format!("{variant}.cfg");
        fs::copy(here.join(&cfg), work.join(&cfg))?;
        let good = variant == "good";
        let log = run(
            bounded(work, "java")
                .args(["-Xmx192m", "-cp"])
                .arg(jar)
                .args([
                    "tlc2.TLC",
                    "-workers",
                    "1",
                    "-metadir",
                    &format!("states-{variant}"),
                    "-config",
                    &cfg,
                    name,
                ]),
            if good { 0 } else { 12 },
        )?;
        if good {
            need(log.contains("No error has been found"), log.as_str())?;
            let count = log
                .lines()
                .find(|l| {
                    l.contains("states generated, ")
                        && l.ends_with("distinct states found, 0 states left on queue.")
                })
                .ok_or("missing TLC state count")?;
            collect(&log, &mut projection)?;
            need(projection.len() == 11, "expected eleven TLC receipts")?;
            emit(format_args!("TLC: {count}"));
        } else {
            need(log.contains("Invariant ExactDecision is violated."), log)?;
            emit(format_args!("TLC rejected {variant}"));
        }
    }
    Ok(projection)
}
fn lock(path: &Path) -> Result<BTreeSet<String>> {
    let text = fs::read_to_string(path)?;
    let keys = ["name", "version", "source", "checksum"];
    let mut identities = BTreeSet::new();
    for package in text.split("[[package]]").skip(1) {
        let table = package.split("\n[").next().ok_or("empty package table")?;
        if !table.lines().any(|l| l.starts_with("checksum = ")) {
            continue;
        }
        let mut fields = Vec::new();
        for key in keys {
            let prefix = format!("{key} = ");
            let mut values = table.lines().filter_map(|l| l.strip_prefix(&prefix));
            let literal = values
                .next()
                .and_then(|v| v.strip_prefix('"'))
                .and_then(|v| v.strip_suffix('"'))
                .ok_or("invalid Cargo lock identity field")?;
            need(
                !literal.contains(['"', '\\']) && values.next().is_none(),
                "noncanonical lock identity",
            )?;
            fields.push(literal);
        }
        need(
            identities.insert(fields.join("\n")),
            "duplicate Cargo lock identity",
        )?;
    }
    need(!identities.is_empty(), "no locked source identities")?;
    Ok(identities)
}
fn native(
    root: &Path,
    here: &Path,
    work: &Path,
    exact: &str,
    model: &Rows,
) -> Result<(Rows, Rows)> {
    let project = work.join("native");
    let src = project.join("src");
    fs::create_dir_all(&src)?;
    fs::write(
        project.join("Cargo.toml"),
        "[package]\nname=\"rebuild-probe-fixture\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[dependencies]\nfutures-util=\"=0.3.34\"\n",
    )?;
    fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock"))?;
    fs::copy(here.join("native.rs"), src.join("main.rs"))?;
    let toolchain = |program| {
        let mut cmd = bounded(&project, program);
        cmd.env("RUSTUP_TOOLCHAIN", "1.100.0")
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", project.join("target"));
        cmd
    };
    run(
        toolchain("cargo").args(["update", "--offline", "--workspace"]),
        0,
    )?;
    let deps = lock(&project.join("Cargo.lock"))?;
    need(
        deps.is_subset(&lock(&root.join("Cargo.lock"))?),
        "native lock drift",
    )?;
    need(
        run(toolchain("rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "native version drift",
    )?;
    emit(format_args!("Native lock identities: {}", deps.len()));
    let observe = |budget: u32, body: &str| -> Result<Rows> {
        fs::write(
            src.join("budget.rs"),
            format!("const MAX_REBUILD_PAGES: usize = {budget};\n"),
        )?;
        fs::write(src.join("exact.rs"), body)?;
        rows(&run(
            toolchain("cargo").args(["run", "--quiet", "--offline", "--locked"]),
            0,
        )?)
    };
    let bounded = observe(2, exact)?;
    let production = observe(10_000, exact)?;
    need(
        &bounded == model && production.len() == 7,
        "native/TLC receipt mismatch or production receipt count",
    )?;
    let mutant = change(
        exact,
        "Ok(snapshot.resources(after, 1).await?.is_empty())",
        "let _ = (snapshot, after); Ok(true)",
    )?;
    let bad = observe(2, &mutant)?;
    let wanted = model
        .iter()
        .filter(|row| row.starts_with("2,2,"))
        .collect::<BTreeSet<_>>();
    need(
        wanted.len() == 3
            && model.difference(&bad).collect::<BTreeSet<_>>() == wanted
            && bad.difference(model).count() == 3,
        "skip-probe must disagree on the three bounded probe cases only",
    )?;
    emit(format_args!(
        "Native rejects skip-probe: three receipt mismatches"
    ));
    Ok((bounded, production))
}
fn verus(here: &Path, work: &Path, verifier: &Path, bounded_rows: &Rows, prod: &Rows) -> Result {
    let home = fs::canonicalize(env::var_os("VERUS_RUSTUP_HOME").ok_or("set VERUS_RUSTUP_HOME")?)?;
    let verify = || {
        let mut cmd = bounded(work, verifier);
        cmd.env("RUSTUP_HOME", &home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    let decision = here.join("decision.rs");
    let observed = work.join("observed");
    let output = run(
        verify()
            .arg("--compile")
            .arg("-o")
            .arg(&observed)
            .arg(&decision),
        0,
    )?;
    need(
        output.lines().any(|line| {
            line.split_once("verification results:: ")
                .and_then(|(_, rest)| rest.strip_suffix(" verified, 0 errors"))
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n > 0)
        }),
        output,
    )?;
    let proof = rows(&run(&mut bounded(work, observed), 0)?)?;
    need(
        proof.len() == 18 && proof == bounded_rows.union(prod).cloned().collect(),
        "native/Verus receipt mismatch",
    )?;
    let mutant = work.join("bad.rs");
    fs::write(
        &mutant,
        change(
            &fs::read_to_string(decision)?,
            "(calls,1,attempts,rows,kind)",
            "(calls,1,attempts,rows,if kind == 2 {0} else {kind})",
        )?,
    )?;
    let output = run(verify().arg(mutant), 1)?;
    need(output.contains("postcondition not satisfied"), output)?;
    emit(format_args!(
        "Verus rejects swallow-error: exact receipt postcondition"
    ));
    Ok(())
}
fn main() -> Result {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    need(
        args.next().is_none(),
        "usage: graph_rebuild_probe_receipts_check [repo-root]",
    )?;
    let here = root.join(REL);
    let source = root.join(SOURCE);
    let caller = root.join(CALLER);
    pinned(
        &source,
        "434f36f6ff9b214520770000dacac4756bd24abe2dee34f8b99d6854bad2c3f4",
    )?;
    pinned(
        &caller,
        "c125a2a0115d922bce1a1aa78b2a27da38b316e5f2b6f2e6cc7409e1bfa52f4b",
    )?;
    let jar = pin_env(
        "TLA2TOOLS_JAR",
        "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
    )?;
    let tool = pin_env(
        "VERUS_BIN",
        "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
    )?;
    pinned(
        &tool.with_file_name("rust_verify"),
        "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
    )?;
    let source = fs::read_to_string(source)?;
    let (_, tail) = source
        .split_once("async fn rebuild_resources")
        .ok_or("missing rebuild source")?;
    let (body, _) = tail
        .split_once("\nasync fn project_resources")
        .ok_or("missing project source")?;
    let exactly = format!("async fn rebuild_resources{body}");
    let caller = fs::read_to_string(caller)?;
    let budgets = caller
        .lines()
        .filter_map(|l| {
            l.split_once("const MAX_REBUILD_PAGES: usize = ")
                .map(|(_, v)| v)
        })
        .collect::<Vec<_>>();
    need(budgets == ["10_000;"], "budget drift")?;
    let tmp = Temp::create()?;
    let projection = model(&here, &tmp.0, &jar)?;
    let (bounded, prod) = native(&root, &here, &tmp.0, &exactly, &projection)?;
    verus(&here, &tmp.0, &tool, &bounded, &prod)?;
    for row in prod {
        emit(format_args!("{row}"));
    }
    emit(format_args!(
        "11 exact Rust/TLC/Verus receipts; seven production-budget Rust/Verus receipts"
    ));
    Ok(())
}
