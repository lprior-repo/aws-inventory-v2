//! Check the bounded child-budget receipts and all strict-cap controls.
use std::{
    collections::BTreeSet,
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Check<T = ()> = Result<T, Box<dyn Error>>;
type Row = [u64; 6];
const SUITE: &str = "specs/verus/sweep_child_budget_receipts";
const SOURCE: &str = "crates/sweep/src/execution/page/child/context_budget.rs";
const MODEL: &str = "ChildBudgetReceipt.tla";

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
            let path = root.join(format!("child-budget-{}-{nonce}-{i}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("could not reserve child-budget scratch directory".into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not clean {}: {e}", self.0.display());
        }
    }
}

fn required_env(name: &str) -> Check<OsString> {
    env::var_os(name).ok_or_else(|| format!("set {name}").into())
}

fn run(work: &Path, command: &mut Command, want: i32, markers: &[&str]) -> Check<String> {
    let output = command.current_dir(work).output()?;
    let out = [
        String::from_utf8(output.stdout)?,
        String::from_utf8(output.stderr)?,
    ]
    .concat();
    if output.status.code() != Some(want) || markers.iter().any(|marker| !out.contains(marker)) {
        return Err(format!(
            "{command:?}: expected exit {want} and {markers:?}; got {}\n{out}",
            output.status
        )
        .into());
    }
    Ok(out)
}

fn timed(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command.args(["--kill-after=5s", "65s"]).arg(program);
    command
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

fn once(source: &str, from: &str, to: &str) -> Check<String> {
    if source.matches(from).count() != 1 {
        return Err(format!("mutation anchor drift: {from:?}").into());
    }
    Ok(source.replacen(from, to, 1))
}

fn receipt(line: &str) -> Check<Row> {
    let fields: Vec<u64> = line
        .split(',')
        .map(|field| field.trim().parse())
        .collect::<Result<_, _>>()?;
    fields
        .try_into()
        .map_err(|_| "invalid receipt width".into())
}

fn receipts(lines: impl Iterator<Item = impl AsRef<str>>) -> Check<BTreeSet<Row>> {
    let mut set = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for line in lines {
        let row = receipt(line.as_ref())?;
        if row[0] > 5 || row[1] > 5 || !keys.insert((row[0], row[1])) || !set.insert(row) {
            return Err("duplicate or out-of-domain receipt axes".into());
        }
    }
    if set.len() != 36 {
        return Err(format!("expected 36 distinct receipts, found {}", set.len()).into());
    }
    Ok(set)
}

fn main() -> Check {
    let repo = env::current_dir()?.canonicalize()?;
    let suite = repo.join(SUITE);
    let source = repo.join(SOURCE);
    let jar = PathBuf::from(required_env("TLA2TOOLS_JAR")?).canonicalize()?;
    let verus = PathBuf::from(required_env("VERUS_BIN")?).canonicalize()?;
    let home = PathBuf::from(required_env("VERUS_RUSTUP_HOME")?).canonicalize()?;
    let scratch = Scratch::new()?;
    let work = &scratch.0;
    for (path, hash) in [
        (
            source.as_path(),
            "475330e543bac23c2de56a193076c4c41359bb35770eabd10206fb473aa9a6a7",
        ),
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
        pin(work, path, hash)?;
    }
    if !run(work, timed("rustc").arg("--version"), 0, &[])?.starts_with("rustc 1.100.0 ") {
        return Err("unexpected native Rust version".into());
    }
    for name in [MODEL, "positive.cfg", "strict.cfg", "verifier.rs"] {
        fs::copy(suite.join(name), work.join(name))?;
    }
    let tlc = |name: &str| {
        let mut command = timed("java");
        command.args(["-Xmx192m", "-cp"]).arg(&jar).args([
            "tlc2.TLC",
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
    let positive = run(
        work,
        &mut tlc("positive"),
        0,
        &["108 distinct states found"],
    )?;
    let model = receipts(positive.lines().filter_map(|line| {
        line.trim()
            .strip_prefix("<<\"child-budget\",")
            .and_then(|row| row.strip_suffix(">>"))
    }))?;
    run(
        work,
        &mut tlc("strict"),
        12,
        &["Invariant Exact is violated"],
    )?;

    let source = fs::read_to_string(source)?;
    let (_, methods) = source
        .split_once("    pub(crate) fn charge(")
        .ok_or("charge anchor missing")?;
    let (charge, _) = methods
        .split_once("    pub(crate) fn skip_request(")
        .ok_or("skip anchor missing")?;
    let charge = format!("    pub(crate) fn charge({charge}");
    let mut caps = source.lines().filter(|line| {
        line.starts_with("pub(crate) const MAX_PAGE_CONTEXT_BYTES: usize = ") && line.ends_with(';')
    });
    let cap = caps.next().ok_or("production cap missing")?;
    if caps.next().is_some() {
        return Err("multiple production caps".into());
    }
    fs::write(work.join("cap.rs"), format!("{cap}\n"))?;
    let native = fs::read_to_string(suite.join("native.rs"))?;
    for (body, mutant) in [
        (charge.clone(), false),
        (
            once(
                &charge,
                "*total <= MAX_PAGE_CONTEXT_BYTES",
                "*total < MAX_PAGE_CONTEXT_BYTES",
            )?,
            true,
        ),
    ] {
        fs::write(
            work.join("native.rs"),
            once(&native, "include!(\"charge.rs\");", &body)?,
        )?;
        run(
            work,
            timed("rustc").args(["--edition=2024", "-o", "native", "native.rs"]),
            0,
            &[],
        )?;
        let native_out = run(work, &mut timed(work.join("native")), 0, &[])?;
        let actual = receipts(native_out.lines())?;
        if mutant {
            if actual == model || !actual.contains(&[3, 0, 0, 0, 0, 1]) {
                return Err("native strict-cap control missed the exact-fill receipt".into());
            }
        } else if actual != model {
            return Err("native/TLC discrepancy".into());
        }
    }

    let verifier = || {
        let mut command = timed(&verus);
        command
            .env("RUSTUP_HOME", &home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        command
    };
    let verified = run(
        work,
        verifier().args(["--compile", "-o", "verified", "verifier.rs"]),
        0,
        &["2 verified, 0 errors"],
    )?;
    if !verified.contains("verification results::") {
        return Err("missing Verus result".into());
    }
    let verified_out = run(work, &mut timed(work.join("verified")), 0, &[])?;
    if receipts(verified_out.lines())? != model {
        return Err("compiled Verus/TLC discrepancy".into());
    }
    let verifier_src = fs::read_to_string(work.join("verifier.rs"))?;
    fs::write(
        work.join("mutant.rs"),
        once(
            &verifier_src,
            "if bytes <= CAP - used",
            "if bytes < CAP - used",
        )?,
    )?;
    run(
        work,
        verifier().arg("mutant.rs"),
        1,
        &["postcondition not satisfied"],
    )?;
    println!("36 two-charge native/TLC/compiled-Verus receipts agree; TLC 108 distinct.");
    println!("Strict-cap mutation rejected across the three checks.");
    Ok(())
}
