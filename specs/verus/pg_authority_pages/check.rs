use std::io::Write as _;
mod fixture;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs::{self, DirBuilder},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}
type Receipt = [u32; 8];
const REL: &str = "specs/verus/pg_authority_pages";
const JAR: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const RUST_VERIFY: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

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
            if let Err(output_error) = writeln!(
                std::io::stderr().lock(),
                "cannot remove {}: {error}",
                self.0.display()
            ) {
                panic!("failed printing to stderr: {output_error}");
            }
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

fn copy(src: &Path, dest: &Path) -> Result {
    fs::create_dir_all(dest.parent().ok_or("no copy parent")?)?;
    fs::copy(src, dest)?;
    Ok(())
}

fn unique<'a>(text: &'a str, anchor: impl Fn(&str) -> bool, failure: &str) -> Result<&'a str> {
    let mut hits = text.lines().filter(|line| anchor(line));
    let value = hits.next().ok_or_else(|| format!("missing {failure}"))?;
    require(hits.next().is_none(), format!("duplicate {failure}"))?;
    Ok(value)
}

fn prepare(repo: &Path, here: &Path, work: &Path) -> Result {
    let pins = fs::read_to_string(here.join("source.sha256"))?;
    let mut count = 0;
    for line in pins.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [hash, file] = fields.as_slice() else {
            return Err("malformed source pin".into());
        };
        require(
            digest(&repo.join(file))? == *hash,
            format!("source drift: {file}"),
        )?;
        count += 1;
    }
    require(count == 8, "wrong source pin count")?;
    require(
        run(command(work, "rustc", 15).arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "native Rust 1.100.0 required",
    )?;
    fs::create_dir(work.join("crates"))?;
    symlink(repo.join("crates/core"), work.join("crates/core"))?;
    let manifest = fs::read_to_string(repo.join("Cargo.toml"))?;
    let (workspace, _) = manifest
        .split_once("[package]")
        .ok_or("missing root package table")?;
    let members = unique(
        workspace,
        |line| line.starts_with("members = "),
        "workspace member line",
    )?;
    let mut mini = workspace.replace(members, "members = [\"crates/core\"]");
    mini.push_str("\n[package]\nname = \"authority-receipt-lab\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ninventory-core.workspace = true\nsha2.workspace = true\nsqlx.workspace = true\ntokio.workspace = true\nthiserror.workspace = true\nfutures-util = \"0.3.34\"\n");
    fs::write(work.join("Cargo.toml"), mini)?;
    copy(&repo.join("Cargo.lock"), &work.join("Cargo.lock"))?;
    for (src, dst) in [
        ("main.rs", "src/main.rs"),
        ("inventory.rs", "src/inventory.rs"),
        ("work.rs", "src/inventory/work.rs"),
        ("postgres.rs", "src/inventory/postgres.rs"),
        ("completion.rs", "src/inventory/postgres/completion.rs"),
    ] {
        copy(&here.join(src), &work.join(dst))?;
    }
    let engine = repo.join("crates/engine");
    for path in [
        "src/inventory/work/transitions.rs",
        "src/inventory/postgres/completion/authorities.rs",
        "src/inventory/postgres/completion/success.rs",
    ] {
        copy(&engine.join(path), &work.join(path))?;
    }
    let pg = engine.join("src/inventory/postgres");
    let shared = fs::read_to_string(pg.join("schema/shared.rs"))?;
    let mut ddl = String::from("CREATE SCHEMA inventory;\n");
    for table in [
        "resources",
        "sweeps",
        "resource_scopes",
        "scope_outcomes",
        "scope_members",
        "work_queue",
    ] {
        let prefix = format!("\"CREATE TABLE inventory.{table}(");
        let definition = unique(
            &shared,
            |line| line.trim_start().starts_with(&prefix),
            &prefix,
        )?;
        let (_, tail) = definition.trim_start().split_at(1);
        let (sql, _) = tail.rsplit_once('"').ok_or("malformed DDL string")?;
        ddl.push_str(sql);
        ddl.push_str(";\n");
    }
    fs::write(work.join("src/ddl.sql"), ddl)?;
    let deletion = fs::read_to_string(pg.join("completion/deletion.rs"))?;
    let mut roots = String::new();
    for name in ["ROOTS", "ROOTS_SMALL"] {
        let key = format!("const {name}: &str = ");
        let line = unique(
            &deletion,
            |line| line.starts_with(&key) && line.ends_with(';'),
            &key,
        )?;
        roots.push_str(line);
        roots.push('\n');
    }
    fs::write(work.join("src/roots.rs"), roots)?;
    Ok(())
}

type LockIdentity = (String, String, String, String);

fn lock_fields(section: &str) -> Result<BTreeMap<&str, &str>> {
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
    Ok(values)
}

fn checkout_lock(path: &Path) -> Result<BTreeSet<LockIdentity>> {
    let text = fs::read_to_string(path)?;
    let mut selected = BTreeSet::new();
    for section in text.split("[[package]]").skip(1) {
        let values = lock_fields(section)?;
        if let Some(checksum) = values.get("checksum") {
            let get = |key| {
                values
                    .get(key)
                    .map(|x| (*x).to_owned())
                    .ok_or("missing lock identity field")
            };
            require(
                selected.insert((
                    get("name")?,
                    get("version")?,
                    get("source")?,
                    (*checksum).to_owned(),
                )),
                "duplicate registry lock identity",
            )?;
        }
    }
    require(!selected.is_empty(), "empty lock identity set")?;
    Ok(selected)
}

fn uniq_row(rows: &mut BTreeSet<Receipt>, fields: impl Iterator<Item = u32>) -> Result {
    let row: Receipt = fields
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "wrong receipt width")?;
    require(rows.insert(row), "duplicate matrix receipt")
}

fn csv_row(rows: &mut BTreeSet<Receipt>, line: &str) -> Result {
    let fields = line
        .split(',')
        .map(|field| field.trim().parse())
        .collect::<std::result::Result<Vec<u32>, _>>()?;
    uniq_row(rows, fields.into_iter())
}

fn pg_field(index: usize, name: &str, input: &str) -> Result<i64> {
    let (field, value) = input
        .split_once('=')
        .ok_or("missing PostgreSQL field value")?;
    require(
        field == name,
        format!("unexpected PostgreSQL field {field}"),
    )?;
    if index < 3 {
        return value.parse().map_err(Into::into);
    }
    match value {
        "true" => Ok(1),
        "false" => Ok(0),
        _ => Err("invalid PostgreSQL Boolean".into()),
    }
}

fn parse_pg(log: &str) -> Result<BTreeSet<Receipt>> {
    let names = [
        "marker",
        "resource_misses",
        "member_misses",
        "roots",
        "roots_small",
        "complete",
        "prefix",
    ];
    let mut rows = BTreeSet::new();
    for line in log.lines().filter(|line| line.starts_with("matrix-")) {
        let (mask, data) = line
            .split_once("|rank=[1000, 1001]|")
            .ok_or("wrong PostgreSQL rank delimiter")?;
        let mut fields = vec![
            mask.strip_prefix("matrix-")
                .ok_or("missing matrix mask")?
                .parse()?,
        ];
        let input = data.split(',').collect::<Vec<_>>();
        require(
            input.len() == names.len(),
            "unexpected PostgreSQL receipt width",
        )?;
        for (index, (name, value)) in names.iter().zip(input).enumerate() {
            fields.push(pg_field(index, name, value)?);
        }
        uniq_row(&mut rows, fields.into_iter())?;
    }
    Ok(rows)
}

fn native(repo: &Path, work: &Path, build: bool) -> Result<Option<BTreeSet<Receipt>>> {
    let target = env::var_os("AUTHORITY_RECEIPT_TARGET_DIR")
        .map_or_else(|| work.join("target"), PathBuf::from);
    fs::create_dir_all(&target)?;
    let target = fs::canonicalize(target)?;
    let cargo = |seconds| {
        let mut cmd = command(work, "cargo", seconds);
        cmd.env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", &target);
        cmd
    };
    run(
        cargo(175).args(["metadata", "--offline", "--format-version", "1"]),
        0,
    )?;
    let chosen = checkout_lock(&work.join("Cargo.lock"))?;
    require(
        chosen.is_subset(&checkout_lock(&repo.join("Cargo.lock"))?),
        "fixture dependency drift",
    )?;
    emit(format_args!("{} exact locked identities", chosen.len()));
    if !build {
        return Ok(None);
    }
    let build = |seconds| run(cargo(seconds).args(["build", "--locked", "--offline"]), 0);
    build(235)?;
    let executable = target.join("debug/authority-receipt-lab");
    let receipt = fixture::execute(Some(&executable), 0)?;
    require(
        receipt.contains("postgres|180007|on|on|true") && receipt.contains("server stopped"),
        "PostgreSQL provenance or cleanup failed",
    )?;
    for line in receipt
        .lines()
        .filter(|line| line.starts_with("both-complete|") || line.starts_with("unrelated-partial|"))
    {
        emit(format_args!("{line}"));
    }
    let source = work.join("src/inventory/postgres/completion/authorities.rs");
    let exact = fs::read_to_string(&source)?;
    let complete = "inventory_complete_authorities.complete AND EXCLUDED.complete";
    let prefix = "inventory_complete_authorities.prefix AND EXCLUDED.prefix";
    require(
        exact.matches(complete).count() == 1 && exact.matches(prefix).count() == 1,
        "native mutation site drift",
    )?;
    fs::write(
        &source,
        exact
            .replace(complete, "EXCLUDED.complete")
            .replace(prefix, "EXCLUDED.prefix"),
    )?;
    let mutated = (|| -> Result {
        build(175)?;
        let negative = fixture::execute(Some(&executable), 101)?;
        require(
            negative.contains("assertion `left == right` failed: matrix-14")
                && negative.contains("left: (0, 2, 2, true, true, true, true)")
                && negative.contains("server stopped"),
            "native overwrite failed for the wrong reason",
        )
    })();
    fs::write(&source, exact)?;
    if env::var_os("AUTHORITY_RECEIPT_TARGET_DIR").is_some() {
        build(175)?;
    }
    mutated?;
    Ok(Some(parse_pg(&receipt)?))
}

fn formal(here: &Path, work: &Path) -> Result<BTreeSet<Receipt>> {
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let home = env_path("VERUS_RUSTUP_HOME")?;
    for (path, wanted) in [
        (&jar, JAR),
        (&verus, VERUS),
        (&verus.with_file_name("rust_verify"), RUST_VERIFY),
    ] {
        require(
            digest(path)? == wanted,
            format!("verifier digest mismatch: {}", path.display()),
        )?;
    }
    let check = || {
        let mut cmd = command(work, &verus, 175);
        cmd.env("RUSTUP_HOME", &home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        cmd
    };
    for name in [
        "PageAuthority.tla",
        "PageAuthority.cfg",
        "PageAuthority_mut.cfg",
        "authority.rs",
    ] {
        copy(&here.join(name), &work.join(name))?;
    }
    let tlc = |metadir: &str, config: &str| {
        let mut cmd = command(work, "java", 175);
        cmd.args(["-Xmx192m", "-cp"]).arg(&jar).args([
            "tlc2.TLC",
            "-workers",
            "1",
            "-metadir",
            metadir,
            "-config",
            config,
            "PageAuthority",
        ]);
        cmd
    };
    let model = run(&mut tlc("positive", "PageAuthority.cfg"), 0)?;
    let model_mutant = run(&mut tlc("negative", "PageAuthority_mut.cfg"), 12)?;
    require(
        model.contains("192 states generated, 160 distinct states found, 0 states left on queue")
            && model_mutant.contains("Invariant Exact is violated"),
        "unexpected TLC receipt or mutant",
    )?;
    let checked = run(
        check().args(["--compile", "authority.rs", "-o", "receipt"]),
        0,
    )?;
    require(
        checked.contains("1 verified, 0 errors"),
        "unexpected Verus proof",
    )?;
    let verus_rows = run(&mut command(work, work.join("receipt"), 15), 0)?;
    let mut compiled = BTreeSet::new();
    for row in verus_rows.lines() {
        csv_row(&mut compiled, row)?;
    }
    let mut projected = BTreeSet::new();
    for row in model.lines().filter(|line| line.starts_with("<<")) {
        let fields = row
            .strip_prefix("<<")
            .and_then(|line| line.strip_suffix(">>"))
            .ok_or("malformed TLC receipt")?;
        csv_row(&mut projected, fields)?;
    }
    require(
        projected.len() == 32 && projected == compiled,
        "TLC and compiled Verus receipts differ",
    )?;
    let authority = fs::read_to_string(work.join("authority.rs"))?;
    let marker = "let complete=if a && b";
    require(
        authority.matches(marker).count() == 1,
        "Verus mutation site drift",
    )?;
    fs::write(
        work.join("authority_mut.rs"),
        authority.replace(marker, "let complete=if b"),
    )?;
    let mutant = run(check().arg("authority_mut.rs"), 1)?;
    require(
        mutant.contains("postcondition not satisfied") && mutant.contains("0 verified, 1 errors"),
        "wrong Verus mutant",
    )?;
    emit(format_args!(
        "32 identical TLC and compiled Verus receipts; 160 distinct states; both formal overwrite controls rejected"
    ));
    Ok(projected)
}

fn main() -> Result {
    let mut args = env::args().skip(1);
    let mode = match args.next() {
        Some(mode) => mode,
        None => String::new(),
    };
    require(
        args.next().is_none()
            && ["", "--validate-fixture", "--prepare-only", "--formal-only"]
                .contains(&mode.as_str()),
        "usage: pg_authority_pages_check [--validate-fixture|--prepare-only|--formal-only]",
    )?;
    if mode == "--validate-fixture" {
        let row = fixture::execute(None, 0)?;
        require(
            row.contains("postgres|180007|on|on|true") && row.contains("server stopped"),
            "PostgreSQL fixture provenance or cleanup failed",
        )?;
        if let Err(error) = write!(std::io::stdout().lock(), "{row}") {
            panic!("failed printing to stdout: {error}");
        }
        return Ok(());
    }
    let repo = fs::canonicalize(
        env::var_os("AUTHORITY_RECEIPT_REPO").map_or_else(|| PathBuf::from("."), PathBuf::from),
    )?;
    let here = repo.join(REL);
    let work = Temp::create("pg-authority-receipts")?;
    if mode == "--formal-only" {
        formal(&here, &work.0)?;
        return Ok(());
    }
    prepare(&repo, &here, &work.0)?;
    let rows = native(&repo, &work.0, mode != "--prepare-only")?;
    if let Some(native) = rows {
        require(
            native == formal(&here, &work.0)?,
            "native, TLC and compiled Verus receipts differ",
        )?;
        emit(format_args!(
            "32 native/TLC/Verus receipts, 160 distinct states, three overwrite controls"
        ));
    }
    Ok(())
}
