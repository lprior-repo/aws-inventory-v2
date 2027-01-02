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
            let path =
                env::temp_dir().join(format!("projection-tag-proof-{}-{retry}", process::id()));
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
            if let Err(output_error) = writeln!(
                io::stderr().lock(),
                "could not remove {}: {error}",
                self.0.display()
            ) {
                panic!("failed printing to stderr: {output_error}");
            }
        }
    }
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn projection_rows(log: &str) -> Result<Rows> {
    let mut text = String::new();
    for line in log
        .lines()
        .filter_map(|l| l.strip_prefix("<<\"TAG_RECEIPT\", "))
    {
        let row = line.strip_suffix(">>").ok_or("malformed TLC row")?;
        text.push_str(&row.replace(", ", ",").replace('"', ""));
        text.push('\n');
    }
    let rows = receipts(&text)?;
    need(rows.len() == 16, "incomplete TLC projection")?;
    Ok(rows)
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
type Rows = BTreeSet<String>;
const HERE: &str = "specs/verus/graph_tag_page_budget";
const SOURCE: &str = "crates/engine/src/inventory/projection/runner/tag_pages.rs";
const DEBIT: &str = "crates/engine/src/inventory/projection/runner/tag_page_debit.rs";
const CALLER: &str = "crates/engine/src/inventory/projection/runner.rs";
const FAULTS: [(&str, &str, &str, &str); 3] = [
    (
        "debit-first",
        "CorrectTerminal",
        "            if done {\n                return Ok(None);\n            }\n            let remaining = remaining_pages(remaining)?;",
        "            let remaining = remaining_pages(remaining)?;\n            if done {\n                return Ok(None);\n            }",
    ),
    (
        "extra-fetch",
        "CallLimit",
        "let remaining = remaining_pages(remaining)?;",
        "let remaining = remaining_pages(remaining).unwrap_or(0);",
    ),
    (
        "drop-last",
        "EveryFetchedPageEmitted",
        "Ok::<_, EntryError>(Some((page.tags,",
        "Ok::<_, EntryError>(Some((if remaining == 0 { Vec::new() } else { page.tags },",
    ),
];
fn run_one(cmd: &mut Command, codes: &[i32]) -> Result<String> {
    let out = cmd.output()?;
    let mut text = String::from_utf8(out.stdout)?;
    text.push_str(&String::from_utf8(out.stderr)?);
    need(
        out.status.code().is_some_and(|code| codes.contains(&code)),
        format!("unexpected {:?}: {text}", out.status.code()),
    )?;
    Ok(text)
}
fn change(text: &str, old: &str, new: &str) -> Result<String> {
    need(
        text.matches(old).count() == 1,
        format!("mutation site drift: {old}"),
    )?;
    Ok(text.replacen(old, new, 1))
}
fn receipts(output: &str) -> Result<Rows> {
    let mut items = Rows::new();
    for row in output.lines() {
        let fields = row.split(',').collect::<Vec<_>>();
        need(
            fields.len() == 5
                && fields
                    .iter()
                    .take(4)
                    .all(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
                && matches!(fields[4], "ok" | "bound"),
            format!("unexpected receipt: {row}"),
        )?;
        need(
            items.insert(row.to_owned()),
            format!("duplicate receipt: {row}"),
        )?;
    }
    Ok(items)
}
fn tlc(here: &Path, work: &Path, jar: &Path) -> Result<Rows> {
    let name = "TagPageBudget.tla";
    fs::copy(here.join(name), work.join(name))?;
    let mut projection = Rows::new();
    for (variant, invariant) in
        std::iter::once(("positive", "")).chain(FAULTS.iter().map(|f| (f.0, f.1)))
    {
        let cfg = format!("{variant}.cfg");
        fs::copy(here.join(&cfg), work.join(&cfg))?;
        let good = invariant.is_empty();
        let log = run(
            bounded(work, "java")
                .args(["-Xmx192m", "-cp"])
                .arg(jar)
                .args([
                    "tlc2.TLC",
                    "-workers",
                    "1",
                    "-metadir",
                    &format!("tlc-{variant}"),
                    "-config",
                    &cfg,
                    name,
                ]),
            if good { 0 } else { 12 },
        )?;
        if good {
            need(
                log.contains(
                    "68 states generated, 52 distinct states found, 0 states left on queue",
                ),
                log.as_str(),
            )?;
            projection = projection_rows(&log)?;
            emit(format_args!(
                "TLC: 52 distinct states, 16 terminal receipts"
            ));
        } else {
            need(
                log.contains(&format!("Error: Invariant {invariant} is violated.")),
                log,
            )?;
            emit(format_args!("TLC rejects {variant}: {invariant}"));
        }
    }
    Ok(projection)
}
fn verus(here: &Path, work: &Path, tool: &Path) -> Result<Rows> {
    let home = fs::canonicalize(env::var_os("VERUS_RUSTUP_HOME").ok_or("set VERUS_RUSTUP_HOME")?)?;
    let verify = || {
        let mut cmd = bounded(work, tool);
        cmd.env("RUSTUP_HOME", &home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    let decision = here.join("decision.rs");
    let binary = work.join("decision");
    let log = run(
        verify()
            .arg("--compile")
            .arg("-o")
            .arg(&binary)
            .arg(&decision),
        0,
    )?;
    need(
        log.lines().any(|line| {
            line.split_once("verification results:: ")
                .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|count| count > 0)
        }),
        log,
    )?;
    let verified = receipts(&run(&mut bounded(work, binary), 0)?)?;
    need(verified.len() == 19, "incomplete Verus receipts")?;
    let source = fs::read_to_string(decision)?;
    for (fault, old, new) in [
        (
            "debit-first",
            "if done {\n        Action::End",
            "if done && remaining > 0 {\n        Action::End",
        ),
        (
            "extra-fetch",
            "Action::Bound\n    } else",
            "Action::Fetch(0)\n    } else",
        ),
        (
            "wrong-debit",
            "Action::Fetch(remaining - 1)",
            "Action::Fetch(remaining)",
        ),
    ] {
        let mutant = work.join("mutant.rs");
        fs::write(&mutant, change(&source, old, new)?)?;
        let log = run(verify().arg(mutant), 1)?;
        need(
            log.contains("postcondition not satisfied"),
            format!("{fault}: {log}"),
        )?;
        emit(format_args!(
            "Verus rejects {fault}: contract postcondition"
        ));
    }
    Ok(verified)
}
fn native(
    root: &Path,
    here: &Path,
    work: &Path,
    source: &str,
    model: &Rows,
    proven: &Rows,
) -> Result {
    let project = work.join("native");
    let src = project.join("src");
    fs::create_dir_all(&src)?;
    fs::copy(here.join("native.rs"), src.join("main.rs"))?;
    fs::write(src.join("tag_pages.rs"), source)?;
    fs::create_dir(src.join("tag_pages"))?;
    fs::copy(root.join(DEBIT), src.join("tag_pages/tag_page_debit.rs"))?;
    fs::write(
        project.join("Cargo.toml"),
        "[package]\nname = \"tag-page-proof\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nfutures-util = \"=0.3.34\"\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"cfg(flux)\"] }\n",
    )?;
    fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock"))?;
    let cargo = |program| {
        let mut cmd = bounded(&project, program);
        cmd.env("RUSTUP_TOOLCHAIN", "1.100.0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", project.join("target"));
        cmd
    };
    need(
        run(cargo("rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "wrong native Rust version",
    )?;
    run(
        cargo("cargo").args(["update", "--offline", "--workspace"]),
        0,
    )?;
    let selected = lock(&project.join("Cargo.lock"))?;
    need(
        selected.is_subset(&lock(&root.join("Cargo.lock"))?),
        "dependency drift",
    )?;
    emit(format_args!(
        "Native: {} exact lock identities",
        selected.len()
    ));
    let observe = |budget: u32, accept: &[i32]| -> Result<String> {
        fs::write(
            src.join("budget.rs"),
            format!("const MAX_REBUILD_PAGES: usize = {budget};\n"),
        )?;
        run_one(
            cargo("cargo").args(["run", "--quiet", "--offline", "--locked"]),
            accept,
        )
    };
    let mut text = String::new();
    for budget in 0..4 {
        text.push_str(&observe(budget, &[0])?);
    }
    let baseline = receipts(&text)?;
    let exact = receipts(&observe(10_000, &[0])?)?;
    need(
        &baseline == model && &baseline.union(&exact).cloned().collect::<Rows>() == proven,
        "native/TLC/Verus receipt difference",
    )?;
    need(
        exact.iter().map(String::as_str).eq([
            "10000,10000,10000,10000,ok",
            "10000,10001,10000,10000,bound",
            "10000,9999,9999,9999,ok",
        ]),
        "incorrect production-budget receipts",
    )?;
    let witnesses = [
        (0, "1,1,1,1,bound"),
        (0, "1,2,2,2,ok"),
        (101, "unexpected stream output: Ready(Some(Ok([])))"),
    ];
    for ((fault, _, old, new), (code, witness)) in FAULTS.into_iter().zip(witnesses) {
        fs::write(src.join("tag_pages.rs"), change(source, old, new)?)?;
        let log = observe(1, &[code])?;
        need(log.contains(witness), format!("{fault}: {log}"))?;
        emit(format_args!(
            "Native rejects {fault}: expected receipt discrepancy"
        ));
    }
    emit(format_args!(
        "16 TLC/Verus/native receipts match; 3 production-budget Verus/native receipts match."
    ));
    for line in exact {
        emit(format_args!("{line}"));
    }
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
        "usage: graph_tag_page_budget_check [repo-root]",
    )?;
    let here = root.join(HERE);
    let source = root.join(SOURCE);
    let caller = root.join(CALLER);
    pinned(
        &root.join(DEBIT),
        "e5bd4ea2b2d74317fe82be3bff26d92e60b2d2def821d5e4620bfa5e8ce86243",
    )?;
    pinned(
        &source,
        "7f171409371fbec946397a209603fef612ca951345920125b7028f61f487ade5",
    )?;
    pinned(
        &caller,
        "c125a2a0115d922bce1a1aa78b2a27da38b316e5f2b6f2e6cc7409e1bfa52f4b",
    )?;
    let jar = pin_env(
        "TLC_JAR",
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
    let caller = fs::read_to_string(caller)?;
    need(
        caller
            .lines()
            .filter_map(|l| {
                l.split_once("const MAX_REBUILD_PAGES: usize = ")
                    .map(|(_, v)| v)
            })
            .eq(["10_000;"]),
        "re-review production budget",
    )?;
    let work = Temp::create()?;
    let model = tlc(&here, &work.0, &jar)?;
    let proven = verus(&here, &work.0, &tool)?;
    native(
        &root,
        &here,
        &work.0,
        &fs::read_to_string(source)?,
        &model,
        &proven,
    )
}
