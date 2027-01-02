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
                env::temp_dir().join(format!("comparison-receipt-{}-{retry}", process::id()));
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

type Rows = BTreeSet<[u8; 4]>;
const HERE: &str = "specs/verus/catalog_compare_receipt";
const MODEL: &str = "specs/tla/catalog_file_publication/CatalogFilePublication.tla";
const PUBLISH: &str = "crates/catalog-tool/src/smithy/fields/publish.rs";
const FIELDS: &str = "crates/catalog-tool/src/smithy/fields.rs";
const NATIVE_FROM: &str = r#"    let result = compare_snapshot(path, original, limit)
        .and_then(|()| publish_locked(path, &temporary, &mut file, original, bytes));"#;
const NATIVE_TO: &str = r#"    let result = if original == Some(bytes) {
        Ok(Publication::Unchanged)
    } else {
        compare_snapshot(path, original, limit)
            .and_then(|()| publish_locked(path, &temporary, &mut file, original, bytes))
    };"#;
const TLC_FROM: &str = r#"IF snapshot[w] # destination /\ ~AllowStaleRename THEN "Changed"
           ELSE IF snapshot[w] = w THEN "Unchanged" ELSE "Written""#;
const TLC_TO: &str = r#"IF snapshot[w] = w THEN "Unchanged"
           ELSE IF snapshot[w] # destination /\ ~AllowStaleRename THEN "Changed" ELSE "Written""#;

fn need(ok: bool, msg: impl Into<Box<dyn Error>>) -> Result {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn run(cmd: &mut Command, code: i32) -> Result<String> {
    let out = cmd.output()?;
    let mut text = String::from_utf8(out.stdout)?;
    text.push_str(&String::from_utf8(out.stderr)?);
    need(
        out.status.code() == Some(code),
        format!("{cmd:?}: {:?}, expected {code}:\n{text}", out.status.code()),
    )?;
    Ok(text)
}
fn env_path(key: &str) -> Result<PathBuf> {
    Ok(fs::canonicalize(
        env::var_os(key).ok_or_else(|| format!("set {key}"))?,
    )?)
}
fn change(text: &str, original: &str, patched: &str) -> Result<String> {
    need(text.matches(original).count() == 1, "mutation marker drift")?;
    Ok(text.replacen(original, patched, 1))
}
fn snippet<'a>(text: &'a str, start: &str, end: &str) -> Result<&'a str> {
    let (offset, _) = text
        .match_indices(start)
        .next()
        .ok_or("missing helper start")?;
    let (_, after) = text[offset..].split_once(end).ok_or("missing helper end")?;
    Ok(&text[offset..text.len() - after.len() - end.len()])
}
fn native_table(output: &str) -> Result<Rows> {
    let mut receipts = Rows::new();
    for line in output
        .lines()
        .filter_map(|line| line.strip_prefix("RECEIPT "))
    {
        let row: [u8; 4] = line
            .split(' ')
            .map(str::parse)
            .collect::<std::result::Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "bad receipt width")?;
        let [writer, prior, current, result] = row;
        need(
            (2..=3).contains(&writer) && prior <= 3 && current <= 3 && result <= 2,
            "bad native receipt",
        )?;
        need(receipts.insert(row), "duplicate native receipt")?;
    }
    need(receipts.len() == 32, "wrong native/Verus table cardinality")?;
    Ok(receipts)
}
fn model_table(output: &str) -> Result<Rows> {
    let mut receipts = Rows::new();
    for line in output.lines() {
        let Some((_, tail)) = line.split_once("<<\"RECEIPT\", ") else {
            continue;
        };
        let (row, _) = tail.split_once(">>").ok_or("malformed TLC row")?;
        let fields = row
            .split(", ")
            .map(|value| {
                value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'))
                    .ok_or("bad TLC field")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let [writer, prior, current, decision] = fields.as_slice() else {
            return Err("bad TLC receipt width".into());
        };
        let state = |value| match value {
            "Missing" => Ok(0),
            "Initial" => Ok(1),
            "A" => Ok(2),
            "B" => Ok(3),
            _ => Err("unknown model state"),
        };
        let writer = match *writer {
            "A" => 2,
            "B" => 3,
            _ => return Err("unknown model writer".into()),
        };
        let decision = match *decision {
            "Changed" => 0,
            "Unchanged" => 1,
            "Written" => 2,
            _ => return Err("unknown model decision".into()),
        };
        receipts.insert([writer, state(prior)?, state(current)?, decision]);
    }
    need(receipts.len() == 32, "wrong TLC cardinality")?;
    Ok(receipts)
}
fn main() -> Result {
    let mut args = env::args_os().skip(1);
    let root = fs::canonicalize(
        args.next()
            .map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    need(
        args.next().is_none(),
        "usage: catalog_compare_receipt_check [repo-root]",
    )?;
    let here = root.join(HERE);
    let model = root.join(MODEL);
    let publish = root.join(PUBLISH);
    let fields = root.join(FIELDS);
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let rustup = env_path("VERUS_RUSTUP_HOME")?;
    for (path, hash) in [
        (
            &publish,
            "e4cf28b5e88bc6a06975d869f6bc6188cca2bc4757118cce248cee839c9d3a4d",
        ),
        (
            &fields,
            "136fafedbbe7656ee6f496f4425ca3742840dc7150fffb8d5968ad942ea965fc",
        ),
        (
            &model,
            "c3b883c3b8be34aad0efac583b97eb132fff136d380a6289ef7c6a5da2afe631",
        ),
        (
            &jar,
            "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
        ),
        (
            &verus,
            "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
        ),
        (
            &verus.with_file_name("rust_verify"),
            "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
        ),
    ] {
        pinned(path, hash)?;
    }
    let tmp = Temp::create()?;
    let work = &tmp.0;
    for path in [
        "CompareReceipt.tla",
        "CompareReceipt.cfg",
        "native.rs",
        "compare_verus.rs",
    ] {
        fs::copy(here.join(path), work.join(path))?;
    }
    fs::copy(&model, work.join("CatalogFilePublication.tla"))?;
    fs::copy(&publish, work.join("publisher.rs"))?;
    let fields = fs::read_to_string(fields)?;
    fs::write(
        work.join("field_helpers.rs"),
        format!(
            "{}{}",
            snippet(
                &fields,
                "#[derive(Debug)]\nenum Snapshot",
                "\nstruct PreparedRegistry"
            )?,
            snippet(&fields, "fn registry_too_large(", "\nfn prepare_registry(")?
        ),
    )?;
    let tlc = |dir: &str| {
        let mut cmd = bounded(work, "java");
        cmd.args(["-Xmx192m", "-cp"]).arg(&jar).args([
            "tlc2.TLC",
            "-workers",
            "1",
            "-config",
            "CompareReceipt.cfg",
            "-metadir",
            dir,
            "CompareReceipt",
        ]);
        cmd
    };
    let verify = || {
        let mut cmd = bounded(work, &verus);
        cmd.env("RUSTUP_HOME", &rustup)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    let positive = run(&mut tlc("positive-states"), 0)?;
    need(
        positive.contains("No error has been found"),
        "TLC positive did not complete",
    )?;
    let expected = model_table(&positive)?;
    need(
        run(bounded(work, "rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "native Rust pin mismatch",
    )?;
    let build = |output: &str| {
        run(
            bounded(work, "rustc").args(["--edition=2024", "native.rs", "-o", output]),
            0,
        )
    };
    build("native")?;
    let files = work.join("files");
    fs::create_dir(&files)?;
    let actual = native_table(&run(bounded(work, work.join("native")).arg(files), 0)?)?;
    need(
        run(
            verify().args(["--compile", "-o", "proved", "compare_verus.rs"]),
            0,
        )?
        .contains("1 verified, 0 errors"),
        "Verus positive missing",
    )?;
    let proved = native_table(&run(&mut bounded(work, work.join("proved")), 0)?)?;
    need(
        actual == expected && actual == proved,
        "Rust, TLA and compiled Verus receipt sets differ",
    )?;

    fs::write(
        work.join("publisher.rs"),
        change(&fs::read_to_string(publish)?, NATIVE_FROM, NATIVE_TO)?,
    )?;
    build("bad-native")?;
    let bad_files = work.join("bad-files");
    fs::create_dir(&bad_files)?;
    let negative = run(bounded(work, work.join("bad-native")).arg(bad_files), 1)?;
    need(
        negative.contains("bad publication outcome Ok(())"),
        "native mutation rejected for wrong reason",
    )?;
    fs::write(
        work.join("CatalogFilePublication.tla"),
        change(&fs::read_to_string(model)?, TLC_FROM, TLC_TO)?,
    )?;
    let negative = run(&mut tlc("mutant-states"), 12)?;
    need(
        negative.contains("Invariant UnchangedOnlyAfterMatchingSnapshot is violated"),
        "wrong TLC mutation failure",
    )?;
    let file = work.join("compare_verus.rs");
    fs::write(
        &file,
        change(
            &fs::read_to_string(&file)?,
            "if snapshot != destination { 0 }\n    else if snapshot == writer { 1 }",
            "if snapshot == writer { 1 }\n    else if snapshot != destination { 0 }",
        )?,
    )?;
    let negative = run(verify().arg(file), 1)?;
    need(
        negative.contains("postcondition not satisfied")
            && negative.contains("0 verified, 1 errors"),
        "wrong Verus mutation failure",
    )?;
    emit(format_args!(
        "32 exact real-file Rust/TLC/compiled Verus comparison receipts; stale-before-no-op negative rejected in all three."
    ));
    for line in positive
        .lines()
        .filter(|line| line.contains("distinct states found, 0 states left"))
    {
        emit(format_args!("{line}"));
    }
    Ok(())
}
