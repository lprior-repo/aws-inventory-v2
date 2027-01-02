#![forbid(unsafe_code)]

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::UNIX_EPOCH,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type LockEntry = [String; 4];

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
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "temporary proof cleanup failed: {error}"
            );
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

fn lock_field<'a>(line: &'a str, fields: &mut [Option<&'a str>; 4]) -> Result<()> {
    let Some((key, value)) = line.split_once(" = ") else {
        return Ok(());
    };
    let slot = match key {
        "name" => 0,
        "version" => 1,
        "source" => 2,
        "checksum" => 3,
        _ => return Ok(()),
    };
    let value = value
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .ok_or("invalid lock field")?;
    require(
        !value.is_empty() && !value.contains(['"', '\\']),
        "invalid Cargo lock string",
    )?;
    let field = fields
        .get_mut(slot)
        .ok_or("invalid package identity field")?;
    require(
        field.replace(value).is_none(),
        "duplicate package identity field",
    )
}

fn lock_ids(path: &Path) -> Result<BTreeSet<LockEntry>> {
    let text = fs::read_to_string(path)?;
    let mut set = BTreeSet::new();
    for package in text.split("\n[[package]]").skip(1) {
        let mut fields = [None; 4];
        for line in package.lines().map(str::trim) {
            lock_field(line, &mut fields)?;
        }
        if let [Some(name), Some(version), Some(source), checksum] = fields {
            let registry_checksum = checksum.unwrap_or_default();
            require(
                set.insert([
                    name.into(),
                    version.into(),
                    source.into(),
                    registry_checksum.into(),
                ]),
                "duplicate Cargo package identity",
            )?;
        } else {
            require(
                matches!(fields, [Some(_), Some(_), None, None]),
                "incomplete package identity",
            )?;
        }
    }
    require(!set.is_empty(), "empty package identity set")?;
    Ok(set)
}

type Row = [u8; 6];
const HERE: &str = "specs/tla/fleet_monitor_join_receipts";

fn rows(output: &str) -> Result<Vec<Row>> {
    output
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("<<")
                .and_then(|line| line.strip_suffix(">>"))
        })
        .filter(|row| {
            row.trim_start()
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_digit)
        })
        .map(|row| {
            let fields: Vec<_> = row.split(',').map(str::trim).collect();
            let [a, b, c, d, e, f] = fields.as_slice() else {
                return Err("receipt must have six columns".into());
            };
            require(
                fields
                    .iter()
                    .all(|x| x.len() == 1 && x.as_bytes().first().is_some_and(u8::is_ascii_digit)),
                "receipt value does not match finite domain",
            )?;
            Ok([
                a.parse()?,
                b.parse()?,
                c.parse()?,
                d.parse()?,
                e.parse()?,
                f.parse()?,
            ])
        })
        .collect()
}

fn cargo(directory: &Path, args: &[&str]) -> Result<String> {
    run(
        directory,
        Command::new("cargo")
            .args(args)
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "1")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", directory.join("target")),
        0,
    )
}

fn tlc(directory: &Path, jar: &Path, config: &str, expected: i32) -> Result<String> {
    run(
        directory,
        Command::new("java")
            .args(["-Xmx192m", "-jar"])
            .arg(jar)
            .args([
                "-workers",
                "1",
                "-metadir",
                config,
                "-config",
                &format!("{config}.cfg"),
                "MonitorJoin.tla",
            ]),
        expected,
    )
}

fn check(root: &Path) -> Result<()> {
    let temporary = Scratch::create()?;
    let directory = &temporary.0;
    let here = root.join(HERE);
    let production = fs::read_to_string(root.join("crates/fleet/src/service/monitor.rs"))?;
    let marker = "pub(super) async fn join_all(";
    require(
        production
            .lines()
            .filter(|line| line.starts_with(marker))
            .count()
            == 1,
        "missing or ambiguous production join_all",
    )?;
    let start = production.find(marker).ok_or("missing join_all")?;
    let source = production.get(start..).ok_or("invalid join_all start")?;
    let (source, _) = source.split_once("\n}\n").ok_or("unterminated join_all")?;
    let exact = format!("{source}\n}}\n");
    fs::write(directory.join("pinned.rs"), &exact)?;
    pin(
        directory,
        &directory.join("pinned.rs"),
        "f32096b1898d9627b573189cf14f845c797e87b77e5b42ed58f75b1b9237f903",
    )?;
    let body = exact
        .strip_prefix("pub(super) ")
        .ok_or("unexpected visibility")?;
    let jar = env_path("TLA2TOOLS_JAR")?;
    let verus = env_path("VERUS_BIN")?;
    let verus_home = env_path("VERUS_RUSTUP_HOME")?;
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
        pin(directory, path, hash)?;
    }
    fs::create_dir(directory.join("src"))?;
    fs::copy(here.join("native.Cargo.toml"), directory.join("Cargo.toml"))?;
    fs::copy(here.join("native.rs"), directory.join("src/main.rs"))?;
    fs::copy(root.join("Cargo.lock"), directory.join("Cargo.lock"))?;
    fs::write(directory.join("src/production.rs"), body)?;
    for name in ["MonitorJoin.tla", "Good.cfg", "Early.cfg"] {
        fs::copy(here.join(name), directory.join(name))?;
    }
    require(
        run(directory, Command::new("rustc").arg("--version"), 0)?.starts_with("rustc 1.100.0 "),
        "native Rust pin mismatch",
    )?;
    cargo(
        directory,
        &["metadata", "--offline", "--format-version", "1"],
    )?;
    let scoped = lock_ids(&directory.join("Cargo.lock"))?;
    require(
        scoped.len() == 2 && scoped.is_subset(&lock_ids(&root.join("Cargo.lock"))?),
        "dependency drift",
    )?;
    let native = rows(&cargo(
        directory,
        &["run", "--offline", "--locked", "--quiet"],
    )?)?;
    fs::write(
        directory.join("src/production.rs"),
        replace_once(
            body,
            "result = ended;",
            "result = ended;\n            if result.is_err() {\n                return result;\n            }",
        )?,
    )?;
    let negative = rows(&cargo(
        directory,
        &["run", "--offline", "--locked", "--quiet"],
    )?)?;
    require(
        negative.contains(&[3, 1, 2, 0, 1, 1]) && native.contains(&[3, 1, 2, 0, 1, 3]),
        "native early-return control missed",
    )?;
    let proof = fs::read_to_string(root.join("specs/verus/fleet_monitor_join_receipts/join.rs"))?;
    fs::write(directory.join("join.rs"), &proof)?;
    let command = |args: &[&str]| {
        let mut cmd = Command::new(&verus);
        cmd.env("RUSTUP_HOME", &verus_home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1")
            .args(args);
        cmd
    };
    let verified = run(
        directory,
        &command(&["--compile", "-o", "join", "join.rs"]),
        0,
    )?;
    require(verified.contains("1 verified, 0 errors"), &verified)?;
    require(
        rows(&run(directory, &Command::new(directory.join("join")), 0)?)? == native,
        "native and compiled Verus differ",
    )?;
    let control = "if len >= 1 && a != 0 { result = a; }";
    fs::write(
        directory.join("mutant.rs"),
        replace_once(&proof, control, "if len >= 1 && a != 0 { return (a, 1); }")?,
    )?;
    let rejected = run(directory, &command(&["mutant.rs"]), 1)?;
    require(rejected.contains("postcondition not satisfied"), &rejected)?;

    let good = tlc(directory, &jar, "Good", 0)?;
    let expected = rows(&good)?;
    let actual_rows: BTreeSet<_> = native.iter().copied().collect();
    let expected_rows: BTreeSet<_> = expected.iter().copied().collect();
    require(
        native.len() == 85
            && actual_rows.len() == 85
            && expected.len() == 85
            && expected_rows.len() == 85
            && actual_rows == expected_rows,
        "terminal results differ",
    )?;
    let early = tlc(directory, &jar, "Early", 12)?;
    require(early.contains("Invariant DrainAll is violated."), &early)?;
    let states = good
        .lines()
        .find_map(|line| {
            let (generated, rest) = line.split_once(" states generated, ")?;
            let (distinct, _) = rest.split_once(" distinct states found")?;
            Some((
                generated.trim().parse::<u64>().ok()?,
                distinct.parse::<u64>().ok()?,
            ))
        })
        .ok_or("missing positive TLC state census")?;
    writeln!(
        io::stdout().lock(),
        "85 exact native Tokio/TLC/Verus receipts; {} states generated, {} distinct; first-error-return controls rejected.",
        states.0,
        states.1
    )?;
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
        let _diagnostic = writeln!(io::stderr().lock(), "{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
