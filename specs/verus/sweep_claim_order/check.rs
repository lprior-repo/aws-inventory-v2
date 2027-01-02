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
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}
type Row = [u64; 6];
type Package = [String; 4];
const SUITE: &str = "specs/verus/sweep_claim_order";
const EXECUTION: &str = "crates/sweep/src/execution";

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
            let path = root.join(format!(
                "sweep-claim-order-{}-{nonce}-{i}",
                std::process::id()
            ));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("could not reserve claim-order scratch directory".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            if let Err(output_error) = writeln!(
                std::io::stderr().lock(),
                "could not clean {}: {e}",
                self.0.display()
            ) {
                panic!("failed printing to stderr: {output_error}");
            }
        }
    }
}

fn timed(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command.args(["--kill-after=5s", "40s"]).arg(program);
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
        return Err(format!("SHA-256 mismatch: {}", path.display()).into());
    }
    Ok(())
}

fn blob(work: &Path, file: &Path, expected: &str) -> Check<String> {
    let hash = run(
        work,
        timed("git")
            .args(["hash-object", "--no-filters", "--"])
            .arg(file),
        0,
        &[],
    )?;
    if hash.trim() != expected {
        return Err(format!("production blob drift: {}", file.display()).into());
    }
    Ok(fs::read_to_string(file)?)
}

fn absolute_env(name: &str) -> Check<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("set {name}"))?;
    Ok(PathBuf::from(value).canonicalize()?)
}

fn lines(text: &str, first: usize, last: usize) -> Check<String> {
    let parts: Vec<_> = text.split_inclusive('\n').collect();
    Ok(parts
        .get(first.checked_sub(1).ok_or("line zero")?..last)
        .ok_or("source lines missing")?
        .concat())
}

fn extract(repo: &Path, work: &Path, native: &Path) -> Check {
    let path = repo.join(EXECUTION);
    let admission = blob(
        work,
        &path.join("draining/admission.rs"),
        "b996d5064f667adf819bb17bdccced5e06e76215",
    )?;
    let draining = blob(
        work,
        &path.join("draining.rs"),
        "b6a489b27f55c80012c693ff8c7c9aaf142c3520",
    )?;
    let shared = blob(
        work,
        &path.join("shared.rs"),
        "a2651bfef7943e4881828d9e9bdec7889ee75cc7",
    )?;
    let claim_capacity = blob(
        work,
        &path.join("scheduler/claim_capacity.rs"),
        "8e1109c34bc22e2a7dae10341c9d642a0a411129",
    )?;
    let scheduler = blob(
        work,
        &path.join("scheduler.rs"),
        "3a0ee19e26bd724fa0d5dd521e5e88c146f0dee7",
    )?;
    fs::write(native.join("src/extract.rs"), [
        lines(&shared,371,380)?, lines(&draining,225,240)?,
        lines(&admission,37,42)?, lines(&admission,66,78)?, lines(&admission,305,308)?,
        "fn stage_claim(owned: &Owned, mut reservation:Reservation, leases:Vec<WorkLease>) -> Result<Vec<Admitted>,SweepError> {assert!(leases.len() <= usize::from(reservation.count));let mut admitted=Vec::new();\n".to_owned(),
        lines(&draining,215,222)?, "}\n".to_owned(),
    ].concat())?;
    fs::write(native.join("src/execution/scheduler.rs"), scheduler)?;
    let scheduler_dir = native.join("src/execution/scheduler");
    fs::create_dir_all(&scheduler_dir)?;
    fs::write(scheduler_dir.join("claim_capacity.rs"), claim_capacity)?;
    Ok(())
}

fn package_scalars(block: &str) -> Check<[Option<&str>; 4]> {
    let mut scalars = [None; 4];
    for line in block.lines().take_while(|line| !line.starts_with('[')) {
        let Some((key, raw)) = line.split_once(" = ") else {
            continue;
        };
        let Some(index) = ["name", "version", "source", "checksum"]
            .iter()
            .position(|v| *v == key)
        else {
            continue;
        };
        let value = raw
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .filter(|value| !value.is_empty() && !value.contains(['"', '\\']))
            .ok_or("noncanonical Cargo.lock scalar")?;
        if scalars[index].replace(value).is_some() {
            return Err(format!("duplicate Cargo.lock package key: {key}").into());
        }
    }
    Ok(scalars)
}

fn insert_package(out: &mut BTreeSet<Package>, scalars: [Option<&str>; 4]) -> Check {
    match scalars {
        [Some(name), Some(version), Some(source), Some(hash)] => {
            if hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
                || !out.insert([name, version, source, hash].map(str::to_owned))
            {
                return Err("invalid or duplicated Cargo.lock checksum identity".into());
            }
            Ok(())
        }
        [Some(_), Some(_), _, None] => Ok(()),
        _ => Err("incomplete Cargo.lock package identity".into()),
    }
}

fn packages(path: &Path) -> Check<BTreeSet<Package>> {
    let text = fs::read_to_string(path)?;
    let mut out = BTreeSet::new();
    for block in text.split("\n[[package]]\n").skip(1) {
        let scalars = package_scalars(block)?;
        insert_package(&mut out, scalars)?;
    }
    Ok(out)
}

fn rows(text: &str, tlc: bool) -> Check<Vec<Row>> {
    text.lines()
        .filter_map(|line| {
            if tlc {
                line.strip_prefix("<<")
                    .and_then(|line| line.strip_suffix(">>"))
            } else if line
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b',')
                && line.contains(',')
            {
                Some(line)
            } else {
                None
            }
        })
        .map(|line| {
            let parsed: Vec<u64> = line
                .split(if tlc { ", " } else { "," })
                .map(str::parse)
                .collect::<Result<_, _>>()?;
            parsed
                .try_into()
                .map_err(|_| "invalid receipt width".into())
        })
        .collect()
}

fn replace(source: &str, from: &str, to: &str) -> Check<String> {
    if source.matches(from).count() != 1 {
        return Err(format!("mutation target drift: {from:?}").into());
    }
    Ok(source.replacen(from, to, 1))
}

const CASES: [(&str, Option<Row>); 4] = [
    ("good", None),
    ("start", Some([1, 1, 1, 2, 1, 1])),
    ("order", Some([21, 12, 0, 2, 0, 1])),
    ("collapse", Some([11, 1, 0, 2, 0, 1])),
];

fn fault_mutation(fault: &str, old: &str) -> Check<Option<String>> {
    match fault {
        "start" => Ok(Some(replace(
            old,
            "Ok(_) if state.first_error.is_some() => break,",
            "Ok(_) if false => break,",
        )?)),
        "order" | "collapse" => {
            let anchor = "std::mem::take(&mut *self.leases()).into_values().collect()";
            let suffix = if fault == "order" {
                "v.sort_by_key(|a| a.0);"
            } else {
                "v.dedup();"
            };
            Ok(Some(replace(
                old,
                anchor,
                &format!("let mut v:Vec<_>={anchor}; {suffix} v"),
            )?))
        }
        _ => Ok(None),
    }
}

fn compare_fault(
    fault: &str,
    witness: Option<Row>,
    modeled: &[Row],
    actual: BTreeSet<Row>,
    normal: BTreeSet<Row>,
) -> Check<BTreeSet<Row>> {
    if let Some(witness) = witness {
        if !modeled.contains(&witness) || !actual.contains(&witness) || normal.contains(&witness) {
            return Err(format!("{fault} missed matching TLC and native counterexample").into());
        }
        emit(format_args!("{fault} matched counterexample {witness:?}"));
        return Ok(normal);
    }
    if actual != modeled.iter().copied().collect::<BTreeSet<_>>()
        || actual.iter().map(|row| row[0]).collect::<BTreeSet<_>>()
            != [1, 2, 11, 12, 21, 22].into_iter().collect()
    {
        return Err("native/TLC mismatch".into());
    }
    emit(format_args!("all six native/TLC receipts match {actual:?}"));
    Ok(actual)
}

fn verify_native(work: &Path, native: &Path, jar: &Path) -> Check<BTreeSet<Row>> {
    let mut normal = BTreeSet::new();
    for (fault, witness) in CASES {
        let source = native.join(if fault == "start" {
            "src/execution/scheduler.rs"
        } else {
            "src/extract.rs"
        });
        let old = fs::read_to_string(&source)?;
        let mutation = fault_mutation(fault, &old)?;
        if let Some(mutated) = mutation {
            fs::write(&source, mutated)?;
        }
        let output = run(
            native,
            timed("cargo").args(["run", "--quiet", "--offline", "--locked"]),
            0,
            &[],
        )?;
        let receipts = rows(&output, false)?;
        let actual: BTreeSet<_> = receipts.iter().copied().collect();
        if receipts.len() != 6 || actual.len() != 6 {
            return Err("invalid native domain".into());
        }
        let tlog = run(
            work,
            timed("java").args(["-Xmx192m", "-cp"]).arg(jar).args([
                "tlc2.TLC",
                "-workers",
                "1",
                "-deadlock",
                "-metadir",
                &format!("verify-{fault}"),
                "-config",
                &format!("order-{fault}.cfg"),
                "SweepClaimOrder",
            ]),
            if witness.is_some() { 12 } else { 0 },
            if witness.is_some() {
                &["Invariant Receipt is violated"][..]
            } else {
                &["30 states generated, 24 distinct states found"][..]
            },
        )?;
        let modeled = rows(&tlog, true)?;
        normal = compare_fault(fault, witness, &modeled, actual, normal)?;
        fs::write(source, old)?;
    }
    Ok(normal)
}

fn scheduler_command(program: &str) -> Command {
    let mut command = timed(program);
    command
        .env("RUSTUP_TOOLCHAIN", "1.100.0")
        .env_remove("RUSTC")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("CARGO_BUILD_RUSTC")
        .env_remove("CARGO_BUILD_RUSTC_WRAPPER")
        .env_remove("CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER");
    command
}

fn check_tool_versions(native: &Path) -> Check {
    for (program, expected) in [
        ("cargo", "cargo 1.100.0 (3acc79c0c 2026-11-05)"),
        ("rustc", "rustc 1.100.0 (0ef1bc386 2026-11-09)"),
    ] {
        let version = run(native, scheduler_command(program).arg("--version"), 0, &[])?;
        if version.trim() != expected {
            return Err(
                format!("wrong native scheduler tool: expected {expected}, got {version}").into(),
            );
        }
        emit(format_args!("{expected}"));
    }
    Ok(())
}

fn prepare_native(repo: &Path, suite: &Path, work: &Path, scheduler_only: bool) -> Check<PathBuf> {
    let native = work.join("native");
    fs::create_dir_all(native.join("src/execution"))?;
    fs::copy(suite.join("Cargo.fixture.toml"), native.join("Cargo.toml"))?;
    fs::copy(repo.join("Cargo.lock"), native.join("Cargo.lock"))?;
    fs::copy(suite.join("probe.rs"), native.join("src/main.rs"))?;
    let mut cargo = if scheduler_only {
        check_tool_versions(&native)?;
        scheduler_command("cargo")
    } else {
        timed("cargo")
    };
    run(
        &native,
        cargo.args(["update", "--offline", "--workspace", "--quiet"]),
        0,
        &[],
    )?;
    let selected = packages(&native.join("Cargo.lock"))?;
    if selected.is_empty() || !selected.is_subset(&packages(&repo.join("Cargo.lock"))?) {
        return Err("lock identity drift".into());
    }
    emit(format_args!(
        "{} exact root lock identities",
        selected.len()
    ));
    extract(repo, work, &native)?;
    Ok(native)
}

fn verify_native_scheduler(repo: &Path, work: &Path, native: &Path) -> Check {
    let path = native.join("src/execution");
    let scheduler = path.join("scheduler");
    for (name, object) in [
        ("benchmarks.rs", "9d35835bfc2abadc738b9dd478b8b6eb2be3a736"),
        ("ready.rs", "e4dcf320e0317e2cdc8f20b4c0a5b51026e65481"),
        ("tests.rs", "23821d864a5d8e8d858716209d45354b330944ec"),
        (
            "writer_handoff.rs",
            "41221b56452d1756553b3988f5538f6e221b1e45",
        ),
    ] {
        let source = repo.join(EXECUTION).join("scheduler").join(name);
        fs::write(scheduler.join(name), blob(work, &source, object)?)?;
    }
    let cargo_test = || {
        let mut command = scheduler_command("cargo");
        command.args([
            "test",
            "--offline",
            "--locked",
            "--features",
            "scheduler-tests",
        ]);
        command
    };
    run(
        native,
        &mut cargo_test(),
        0,
        &[
            "21 passed; 0 failed; 1 ignored",
            "exact_requested_claim_caps_through_scheduler ... ok",
            "full_admission_never_claims_then_one_free_slot_refills_once_and_cancel_drains ... ok",
            "disabled_admission_never_invokes_the_claim_callback ... ok",
        ],
    )?;
    emit(format_args!(
        "21 native scheduler tests passed; wall-clock benchmark ignored"
    ));
    for (file, filter, from, to, assertion) in [
        (
            scheduler.join("claim_capacity.rs"),
            "exact_requested_claim_caps_through_scheduler",
            "    } else {\n        256\n",
            "    } else {\n        255\n",
            "wrong native cap at concurrency=257",
        ),
        (
            path.join("scheduler.rs"),
            "full_admission_never_claims_then_one_free_slot_refills_once_and_cancel_drains",
            "&& has_claim_capacity(concurrency, in_flight.len())",
            "&& (has_claim_capacity(concurrency, in_flight.len()) || concurrency == in_flight.len())",
            "full scheduler issued extra claim",
        ),
    ] {
        let original = fs::read_to_string(&file)?;
        fs::write(&file, replace(&original, from, to)?)?;
        let result = run(
            native,
            cargo_test().arg(filter),
            101,
            &["test result: FAILED. 0 passed; 1 failed", assertion],
        );
        fs::write(file, original)?;
        result?;
        emit(format_args!("native control rejected: {assertion}"));
    }
    Ok(())
}

fn main() -> Check {
    let repo = env::current_dir()?.canonicalize()?;
    let suite = repo.join(SUITE);
    let mut args = env::args().skip(1);
    if let Some(mode) = args.next() {
        if mode != "--native-scheduler" || args.next().is_some() {
            return Err("usage: sweep-claim-order [--native-scheduler]".into());
        }
        let scratch = Scratch::new()?;
        let work = &scratch.0;
        let native = prepare_native(&repo, &suite, work, true)?;
        return verify_native_scheduler(&repo, work, &native);
    }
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
    for name in [
        "SweepClaimOrder.tla",
        "order-good.cfg",
        "order-start.cfg",
        "order-order.cfg",
        "order-collapse.cfg",
        "claim_verus.rs",
    ] {
        fs::copy(suite.join(name), work.join(name))?;
    }
    let native = prepare_native(&repo, &suite, work, false)?;
    let normal = verify_native(work, &native, &jar)?;

    let verifier = || {
        let mut command = timed(&verus);
        command
            .env("RUSTUP_HOME", &verus_home)
            .env_remove("RUSTUP_TOOLCHAIN");
        command
    };
    let proof = work.join("claim_verus.rs");
    let binary = work.join("claim-verus");
    run(
        work,
        verifier()
            .args(["--compile", "-o"])
            .arg(&binary)
            .arg(&proof),
        0,
        &["1 verified, 0 errors"],
    )?;
    if rows(&run(work, &mut timed(binary), 0, &[])?, false)?
        .into_iter()
        .collect::<BTreeSet<_>>()
        != normal
    {
        return Err("Verus/native/TLC mismatch".into());
    }
    emit(format_args!(
        "Verus projection proves and matches all six receipts"
    ));
    let source = fs::read_to_string(proof)?;
    for (label, from, to) in [
        ("start", "let started = 0u8;", "let started = attached;"),
        (
            "order",
            "local_ledger = 10 * local_ledger + next;",
            "local_ledger = if local_ledger > next { 10 * next + local_ledger } else { 10 * local_ledger + next };",
        ),
        (
            "collapse",
            "local_ledger = 10 * local_ledger + next;",
            "if next != local_ledger { local_ledger = 10 * local_ledger + next; }",
        ),
    ] {
        let mutant = work.join(format!("{label}_verus.rs"));
        fs::write(&mutant, replace(&source, from, to)?)?;
        run(
            work,
            verifier().arg(mutant),
            1,
            &["postcondition not satisfied", "0 verified, 1 errors"],
        )?;
        emit(format_args!(
            "{label} Verus postcondition failed as expected"
        ));
    }
    Ok(())
}
