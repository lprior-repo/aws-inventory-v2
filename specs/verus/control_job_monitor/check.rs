//! Reproduce the bounded controller-monitor receipt checks without Python.
#![forbid(unsafe_code)]

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::UNIX_EPOCH,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Table = [[u8; 4]; 8];
type LockEntry = [String; 4];
const SUITE: &str = "specs/verus/control_job_monitor";
const MODEL: &str = "specs/tla/control_job_monitor";
const RUST: &str = "crates/fleet/src/service";
const EXPECTED: Table = [
    [0, 1, 0, 0],
    [0, 0, 0, 0],
    [0, 1, 1, 0],
    [1, 0, 1, 0],
    [1, 0, 0, 0],
    [1, 0, 1, 0],
    [1, 1, 1, 1],
    [1, 1, 1, 2],
];
const DONE: &str = "            ()=done.cancelled()=>return Ok(()),\n";
const ABORT: &str = "            ()=abort.cancelled()=>{cancel.cancel();return Ok(());}\n";
const QUERY: &str = "if bounded(&store,store.cancellation_requested(&claim)).await? {";

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Result<Self> {
        let base = env::temp_dir().canonicalize()?;
        let name = format!(
            "control-monitor-{}-{}",
            std::process::id(),
            UNIX_EPOCH.elapsed()?.as_nanos()
        );
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(base.join(&name))?;
        Ok(Self(base.join(name)))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("temporary proof cleanup failed: {error}");
        }
    }
}

fn run(directory: &Path, command: &Command, expected: i32) -> Result<String> {
    let result = Command::new("timeout")
        .args(["--kill-after=3s", "85s"])
        .arg(command.get_program())
        .args(command.get_args())
        .envs(
            command
                .get_envs()
                .filter_map(|(key, value)| value.map(|value| (key, value))),
        )
        .current_dir(directory)
        .output()?;
    if result.stdout.len().saturating_add(result.stderr.len()) > 1_048_576 {
        return Err("proof subprocess output exceeds 1 MiB".into());
    }
    let stdout = String::from_utf8(result.stdout)?;
    let stderr = String::from_utf8(result.stderr)?;
    if result.status.code() != Some(expected) {
        return Err(format!(
            "proof tool {:?} exited {}; expected {expected}\n{stdout}\n{stderr}",
            command.get_program(),
            result.status
        )
        .into());
    }
    Ok(format!("{stdout}\n{stderr}"))
}

fn require(valid: bool, message: &str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(io::Error::other(message).into())
    }
}

fn pin(directory: &Path, path: &Path, expected: &str) -> Result<()> {
    let hash = run(directory, Command::new("sha256sum").arg("--").arg(path), 0)?;
    require(
        hash.split_ascii_whitespace().next() == Some(expected),
        &format!("pin mismatch: {}", path.display()),
    )
}

fn env_path(name: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os(name).ok_or_else(|| format!("set {name}"))?).canonicalize()?)
}

fn replace_once(text: &str, old: &str, new: &str) -> Result<String> {
    require(
        text.matches(old).count() == 1,
        &format!("mutation marker drift: {old:?}"),
    )?;
    Ok(text.replacen(old, new, 1))
}

fn span<'a>(source: &'a str, start: &str, end: &str) -> Result<&'a str> {
    require(
        source.matches(start).count() == 1 && source.matches(end).count() == 1,
        "extraction marker drift",
    )?;
    let a = source.find(start).ok_or("missing slice start")?;
    let b = source.find(end).ok_or("missing slice end")?;
    source
        .get(a..b)
        .ok_or_else(|| "reversed extraction markers".into())
}

fn program(root: &Path, scratch: &Path) -> Result<String> {
    let service = root.join(RUST);
    pin(
        scratch,
        &service.join("execution.rs"),
        "0a6cfa915d09d529a29345be081b2716116aecc4da666b6e0862de9302550935",
    )?;
    let monitor = service.join("monitor.rs");
    pin(
        scratch,
        &monitor,
        "3eba15a8fb4fa7388feaa65db5edde53d9caadf01e036036263f80faadd3e741",
    )?;
    let source = fs::read_to_string(monitor)?;
    let imports = "use std::future::Future;\nuse inventory_control::{Claim, ControlStore, Error, Result};\nuse tokio_util::sync::CancellationToken;\n\n";
    Ok(format!(
        "{imports}{}{}",
        span(&source, "pub(super) async fn guarded(", "\n/// Drain")?,
        span(&source, "pub(super) async fn job(", "\n#[cfg(test)]")?
    ))
}

// Parse the package identity fields of Cargo-generated lockfiles, not arbitrary TOML.
fn lock_ids(path: &Path) -> Result<BTreeSet<LockEntry>> {
    let text = fs::read_to_string(path)?;
    let mut set = BTreeSet::new();
    for package in text.split("\n[[package]]").skip(1) {
        let mut fields = [None; 4];
        for line in package.lines().map(str::trim) {
            let Some((key, value)) = line.split_once(" = ") else {
                continue;
            };
            let slot = match key {
                "name" => 0,
                "version" => 1,
                "source" => 2,
                "checksum" => 3,
                _ => continue,
            };
            let value = value
                .strip_prefix('"')
                .and_then(|x| x.strip_suffix('"'))
                .ok_or("invalid lock field")?;
            require(
                !value.is_empty() && !value.contains(['"', '\\']),
                "invalid Cargo lock string",
            )?;
            require(
                fields[slot].replace(value).is_none(),
                "duplicate package identity field",
            )?;
        }
        if let [Some(name), Some(version), Some(source), checksum] = fields {
            require(
                set.insert([
                    name.into(),
                    version.into(),
                    source.into(),
                    checksum.unwrap_or_default().into(),
                ]),
                "duplicate Cargo package identity",
            )?;
        } else {
            require(
                fields[0].is_some()
                    && fields[1].is_some()
                    && fields[2].is_none()
                    && fields[3].is_none(),
                "incomplete package identity",
            )?;
        }
    }
    require(!set.is_empty(), "empty package identity set")?;
    Ok(set)
}

fn parse(log: &str, tlc: bool) -> Result<Table> {
    let mut seen = [false; 8];
    let mut table = [[0; 4]; 8];
    for line in log.lines().map(str::trim) {
        let row = if tlc {
            let Some(row) = line.strip_prefix("<<").and_then(|x| x.strip_suffix(">>")) else {
                continue;
            };
            row
        } else {
            line
        };
        let Some((head, _)) = row.split_once(',') else {
            continue;
        };
        if !head.trim().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let mut columns = row.split(',').map(str::trim);
        let mut read = || -> Result<u8> {
            let digit = columns.next().ok_or("missing receipt value")?;
            require(digit.len() == 1, "invalid receipt digit")?;
            Ok(digit.parse()?)
        };
        let key = usize::from(read()?);
        let [polls, aborted, cancelled, failed] = [read()?, read()?, read()?, read()?];
        require(
            columns.next().is_none() && polls <= 1 && aborted <= 1 && cancelled <= 1 && failed <= 2,
            "invalid or additional receipt field",
        )?;
        let present = seen.get_mut(key).ok_or("unknown receipt schedule")?;
        require(!*present, "duplicate receipt schedule")?;
        *present = true;
        *table.get_mut(key).ok_or("unknown receipt schedule")? =
            [polls, aborted, cancelled, failed];
    }
    require(seen.into_iter().all(|x| x), "missing receipt schedule")?;
    Ok(table)
}

fn native(scratch: &Path, source: &str) -> Result<Table> {
    fs::write(scratch.join("src/source.rs"), source)?;
    let output = run(
        scratch,
        Command::new("cargo").args(["+1.100.0", "run", "--offline", "--locked"]),
        0,
    )?;
    parse(&output, false)
}

fn tlc(scratch: &Path, jar: &Path, config: &str, invariant: Option<&str>) -> Result<String> {
    let log = run(
        scratch,
        Command::new("java")
            .args(["-Xmx192m", "-cp"])
            .arg(jar)
            .args([
                "tlc2.TLC",
                "-workers",
                "1",
                "-config",
                &format!("{config}.cfg"),
                "ControlJobMonitor",
            ]),
        if invariant.is_some() { 12 } else { 0 },
    )?;
    let marker = if let Some(name) = invariant {
        format!("Error: Invariant {name} is violated.")
    } else {
        "30 states generated, 22 distinct states found".into()
    };
    let counts = log
        .lines()
        .find_map(|line| {
            let (generated, rest) = line.split_once(" states generated, ")?;
            let (distinct, _) = rest.split_once(" distinct states found")?;
            Some((
                generated.trim().parse::<u64>().ok()?,
                distinct.parse::<u64>().ok()?,
            ))
        })
        .ok_or("missing TLC state counts")?;
    require(
        log.contains(&marker) && (invariant.is_some() || counts == (30, 22)),
        &log,
    )?;
    if invariant.is_some() {
        println!("{config}: TLC generated/distinct {counts:?}");
    }
    Ok(log)
}

fn verify(
    scratch: &Path,
    verus: &Path,
    home: &Path,
    source: &str,
    mutant: bool,
) -> Result<Option<Table>> {
    fs::write(scratch.join("monitor_verus.rs"), source)?;
    let mut command = Command::new(verus);
    command
        .env("RUSTUP_HOME", home)
        .env("RUSTUP_TOOLCHAIN", "1.100.1");
    if !mutant {
        command.arg("--compile");
    }
    let log = run(scratch, command.arg("monitor_verus.rs"), i32::from(mutant))?;
    if mutant {
        require(log.contains("postcondition not satisfied"), &log)?;
        return Ok(None);
    }
    require(log.contains("1 verified, 0 errors"), &log)?;
    let receipts = run(scratch, &Command::new(scratch.join("monitor_verus")), 0)?;
    Ok(Some(parse(&receipts, false)?))
}

fn check(root: &Path) -> Result<()> {
    let scratch = Scratch::create()?;
    let dir = &scratch.0;
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let home = env_path("VERUS_RUSTUP_HOME")?;
    for (path, hash) in [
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
        pin(dir, path, hash)?;
    }
    let source = program(root, dir)?;
    let suite = root.join(SUITE);
    let model = root.join(MODEL);
    fs::create_dir(dir.join("src"))?;
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock"))?;
    fs::copy(suite.join("Cargo.fixture.toml"), dir.join("Cargo.toml"))?;
    fs::copy(suite.join("native.rs"), dir.join("src/main.rs"))?;
    for file in [
        "ControlJobMonitor.tla",
        "None.cfg",
        "AbortFirst.cfg",
        "InterruptQuery.cfg",
    ] {
        fs::copy(model.join(file), dir.join(file))?;
    }
    fs::write(dir.join("src/source.rs"), &source)?;
    run(
        dir,
        Command::new("cargo").args(["+1.100.0", "metadata", "--offline", "--format-version", "1"]),
        0,
    )?;
    let reduced = lock_ids(&dir.join("Cargo.lock"))?;
    let authoritative = lock_ids(&root.join("Cargo.lock"))?;
    require(
        reduced.is_subset(&authoritative),
        "reduced registry identities differ",
    )?;
    println!("{} exact offline dependency identities", reduced.len());

    let proof = fs::read_to_string(suite.join("monitor_verus.rs"))?;
    require(
        native(dir, &source)? == EXPECTED
            && parse(&tlc(dir, &jar, "None", None)?, true)? == EXPECTED
            && verify(dir, &verus, &home, &proof, false)? == Some(EXPECTED),
        "cross-layer receipt mismatch",
    )?;
    println!(
        "Eight exact receipts match native Tokio, TLC (30 generated/22 distinct) and compiled Verus"
    );
    for (name, changed, invariant, variant, proof_variant) in [
        (
            "AbortFirst",
            &[0][..],
            "DoneWins",
            replace_once(
                &source,
                &format!("{DONE}{ABORT}"),
                &format!("{ABORT}{DONE}"),
            )?,
            replace_once(&proof, "if done {", "if done && !abort {")?,
        ),
        (
            "InterruptQuery",
            &[5, 6, 7][..],
            "PollSettles",
            replace_once(
                &source,
                QUERY,
                "if tokio::select! { biased; ()=done.cancelled()=>return Ok(()), r=bounded(&store,store.cancellation_requested(&claim))=>r?, } {",
            )?,
            replace_once(
                &proof,
                "} else if query == 1 {",
                "} else if _late_done { (1, false, false, 0) } else if query == 1 {",
            )?,
        ),
    ] {
        let rows = native(dir, &variant)?;
        require(
            rows.into_iter()
                .zip(EXPECTED)
                .enumerate()
                .filter_map(|(i, (a, b))| (a != b).then_some(i))
                .eq(changed.iter().copied()),
            "native mutant changed unexpected schedules",
        )?;
        tlc(dir, &jar, name, Some(invariant))?;
        verify(dir, &verus, &home, &proof_variant, true)?;
        println!(
            "{name}: changed native schedules {changed:?}; TLC rejected {invariant}; Verus rejected postcondition"
        );
    }
    Ok(())
}

fn entry() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    require(args.next().is_none(), "usage: check [repo root]")?;
    check(&root.canonicalize()?)
}

fn main() -> ExitCode {
    if let Err(error) = entry() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
