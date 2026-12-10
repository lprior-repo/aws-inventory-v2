use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use regex::Regex;

use crate::command::{Run, run as command};
use crate::{Tools, digest, digest_file};

const SPEC: &str = "specs/tla/writer_account_barrier";
const PRODUCER: &str = "crates/inventory-writer/src/producer.rs";
const MODEL: &str = "AccountBarrier.tla";
const RUST_VERSION: &str = "rustc 1.100.0";
const BODY_SHA: &str = "34e08b0aab47ff927c8d6e13b74c5a4214b912594b8250194d764f8ab872a8b5";
const TLC_SHA: &str = "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b";
const VERUS_SHA: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

const TLC_OK: &str = "Model checking completed. No error has been found.";
const TLC_CASES: [(&str, i32, &str, &str); 9] = [
    (
        "projection",
        0,
        TLC_OK,
        "7490 distinct states found, 0 states left on queue.",
    ),
    (
        "positive",
        0,
        TLC_OK,
        "7490 distinct states found, 0 states left on queue.",
    ),
    (
        "coupled",
        13,
        "Action property WaitDoesNotSettle is violated.",
        "The depth of the complete state graph search is 5.",
    ),
    (
        "flush",
        12,
        "Invariant PublishPrecedence is violated.",
        "The depth of the complete state graph search is 6.",
    ),
    (
        "forget",
        12,
        "Invariant UnknownSticks is violated.",
        "The depth of the complete state graph search is 3.",
    ),
    (
        "lost",
        12,
        "Invariant NotificationRetained is violated.",
        "The depth of the complete state graph search is 6.",
    ),
    (
        "reach_after_timeout",
        12,
        "Invariant NotReachedBackendAfterTimeout is violated.",
        "The depth of the complete state graph search is 7.",
    ),
    (
        "reach_other",
        12,
        "Invariant NotReachedNonTarget is violated.",
        "The depth of the complete state graph search is 7.",
    ),
    (
        "reach_precedence",
        12,
        "Invariant NotReachedFlushBeatsCollectError is violated.",
        "The depth of the complete state graph search is 6.",
    ),
];

const NATIVE_OK: &str = "exact AccountBarrier: parallel waiters, unrelated account, timeout + fresh wait, drop + sticky unknown verified";
const NATIVE_MUTANTS: [(&str, &str, &str, &str); 3] = [
    (
        "forget",
        "self.uncertain.store(true",
        "self.uncertain.store(false",
        "ambiguity did not latch across remaining known dispatch",
    ),
    (
        "lost",
        "self.settled.notify_waiters();",
        "",
        "same account settled but unrelated work blocked it",
    ),
    (
        "coupled",
        ".map_err(|_| error::unknown())?;",
        ".map_err(|_| { self.accepted.store(0, Ordering::Release); error::unknown() })?;",
        "timeout did not retain an in-flight work obligation",
    ),
];

const VERUS_GUARD: &str = "if target != 0 { return 0; }";
const RECEIPT_ROWS: &str =
    r"(?m)^NATIVE_INSPECT=([0-9]+),(true|false),(true|false),([A-Za-z0-9_]+)$";
const TLC_ROWS: &str =
    r#"<<"BarrierInspect", ([0-9]+), (TRUE|FALSE), (TRUE|FALSE), "([A-Za-z0-9_]+)">>"#;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Inspect {
    Pending,
    Quiet,
    Unknown,
}

type Input = (u32, bool, bool);
type Row = (Input, Inspect);
type Rows = BTreeSet<Row>;
type LockId = (String, String, String, String);

fn unique_split<'a>(text: &'a str, marker: &str, label: &str) -> Result<(&'a str, &'a str)> {
    let (before, after) = text
        .split_once(marker)
        .with_context(|| format!("{label}: missing marker {marker:?}"))?;
    ensure!(
        !after.contains(marker),
        "{label}: nonunique marker {marker:?}"
    );
    Ok((before, after))
}

fn write_mutant(path: &Path, source: &str, from: &str, to: &str) -> Result<()> {
    let (before, after) = unique_split(source, from, &path.display().to_string())?;
    Ok(fs::write(path, format!("{before}{to}{after}"))?)
}

fn barrier_body(source: &str) -> Result<&str> {
    let start = "pub(crate) struct AccountBarrier";
    let end = "pub(crate) enum Command";
    let (prefix, _) = unique_split(source, start, "AccountBarrier start")?;
    let (before_end, _) = unique_split(source, end, "AccountBarrier end")?;
    let body = before_end
        .get(prefix.len()..)
        .filter(|slice| slice.starts_with(start))
        .context("AccountBarrier boundaries out of order")?;
    let actual = digest(body.as_bytes());
    ensure!(
        actual == BODY_SHA,
        "Rust AccountBarrier changed: {actual}; expected {BODY_SHA}"
    );
    Ok(body)
}

fn generate_receipt(spec: &Path, work: &Path) -> Result<()> {
    let source = fs::read_to_string(spec.join("receipt_verus.rs"))?;
    fs::write(work.join("receipt_verus.rs"), &source)?;
    write_mutant(
        &work.join("receipt_mutant.rs"),
        &source,
        VERUS_GUARD,
        "if target != 0 && !uncertain { return 0; }",
    )
}

fn generate_native(spec: &Path, work: &Path, body: &str) -> Result<()> {
    let driver = fs::read(spec.join("native.rs"))?;
    let manifest = fs::read_to_string(spec.join("native.Cargo.toml"))?;
    // Keep these tiny packages independent even if work lives under a workspace.
    let manifest = format!("{manifest}\n[workspace]\n");
    let prepare = |name: &str| -> Result<_> {
        let dir = work.join(name);
        fs::create_dir_all(dir.join("src"))?;
        fs::write(dir.join("Cargo.toml"), &manifest)?;
        fs::write(dir.join("src/main.rs"), &driver)?;
        Ok(dir.join("src/barrier.rs"))
    };
    fs::write(prepare("exact")?, body)?;
    NATIVE_MUTANTS
        .iter()
        .try_for_each(|(name, from, to, _)| write_mutant(&prepare(name)?, body, from, to))
}

/// Stage every Rust input for review before any tool is invoked.
///
/// # Errors
/// Returns an error on input drift, ambiguous mutation sites, or staging IO failure.
pub fn generate(root: &Path, work: &Path) -> Result<()> {
    let spec = root.join(SPEC);
    let source = fs::read_to_string(root.join(PRODUCER)).context("read writer producer")?;
    generate_native(&spec, &work.join("native"), barrier_body(&source)?)?;
    fs::copy(root.join("Cargo.lock"), work.join("native/owner.lock"))?;
    generate_receipt(&spec, work)?;
    fs::copy(spec.join(MODEL), work.join(MODEL))?;
    TLC_CASES
        .iter()
        .try_for_each(|(name, _, _, _)| -> Result<()> {
            let cfg = format!("{name}.cfg");
            fs::copy(spec.join(&cfg), work.join(cfg))?;
            Ok(())
        })
}

fn checked(
    output: Run,
    label: &str,
    code: i32,
    markers: &[&str],
    log: &mut String,
) -> Result<String> {
    ensure!(
        output.code == code,
        "{label}: expected exit {code}, got {}\n{}",
        output.code,
        output.text
    );
    markers.iter().try_for_each(|marker| -> Result<()> {
        ensure!(
            output.text.contains(marker),
            "{label}: missing {marker:?}\n{}",
            output.text
        );
        Ok(())
    })?;
    writeln!(log, "{label}: exit {code}; {}", markers.join(" | "))?;
    Ok(output.text)
}

fn parse_rows(text: &str, pattern: &str) -> Result<(usize, Rows)> {
    Regex::new(pattern)?.captures_iter(text).try_fold(
        (0_usize, Rows::new()),
        |(count, mut rows), capture| {
            let (_, [pending, uncertain, unrelated, result]) = capture.extract();
            let input = (
                pending.parse()?,
                matches!(uncertain, "TRUE" | "true"),
                matches!(unrelated, "TRUE" | "true"),
            );
            let outcome = match result {
                "Pending" => Inspect::Pending,
                "Quiet" => Inspect::Quiet,
                "Unknown" => Inspect::Unknown,
                _ => anyhow::bail!("unexpected Inspect outcome: {result}"),
            };
            rows.insert((input, outcome));
            Ok((count.saturating_add(1), rows))
        },
    )
}

fn tlc_run(work: &Path, tools: &Tools, log: &mut String) -> Result<Rows> {
    let jar = tools.jar.to_str().context("TLC jar path is not UTF-8")?;
    let states =
        TLC_CASES
            .iter()
            .try_fold(Rows::new(), |states, &(name, code, receipt, count)| {
                let text = checked(
                    command(
                        log,
                        work,
                        &tools.java,
                        &[
                            "-Xmx192m",
                            "-cp",
                            jar,
                            "tlc2.TLC",
                            "-workers",
                            "1",
                            "-metadir",
                            &format!("states-{name}"),
                            "-config",
                            &format!("{name}.cfg"),
                            MODEL,
                        ],
                        &[],
                        40,
                    )?,
                    &format!("TLC {name}"),
                    code,
                    &[receipt, count],
                    log,
                )?;
                // A substring alone would also accept, e.g., 17490 states or depth 50.
                ensure!(
                    text.lines().any(|line| tlc_summary(line, code, count)),
                    "TLC {name}: expected exact summary {count:?}\n{text}"
                );
                if name == "projection" {
                    // TLC prints a row per explored transition, so duplicates are expected.
                    return Ok(parse_rows(&text, TLC_ROWS)?.1);
                }
                Ok(states)
            })?;
    let expected: BTreeSet<Input> = (0..=2)
        .flat_map(|n| {
            [false, true]
                .into_iter()
                .flat_map(move |u| [false, true].map(|o| (n, u, o)))
        })
        .collect();
    let inputs: BTreeSet<Input> = states.iter().map(|(input, _)| *input).collect();
    ensure!(
        states.len() == 12 && inputs == expected,
        "TLC Inspect input coverage mismatch: {states:?}"
    );
    Ok(states)
}

fn tlc_summary(line: &str, code: i32, count: &str) -> bool {
    if code == 0 {
        line.split_once(" states generated, ")
            .is_some_and(|(generated, summary)| {
                generated.parse::<u64>().is_ok() && summary == count
            })
    } else {
        line == count
    }
}

fn lock_ids(path: &Path) -> Result<BTreeSet<LockId>> {
    let value: toml::Table = toml::from_str(&fs::read_to_string(path)?)
        .with_context(|| format!("parsing lockfile {}", path.display()))?;
    let packages = value
        .get("package")
        .and_then(toml::Value::as_array)
        .context("missing lock packages")?;
    packages
        .iter()
        .filter(|package| package.get("checksum").is_some())
        .map(|package| {
            let field = |key| {
                package
                    .get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned)
                    .with_context(|| {
                        format!("{}: missing lock package field {key}", path.display())
                    })
            };
            Ok((
                field("name")?,
                field("version")?,
                field("source")?,
                field("checksum")?,
            ))
        })
        .collect()
}

fn check_receipts(text: &str, label: &str, states: &Rows) -> Result<()> {
    let (count, actual) = parse_rows(text, RECEIPT_ROWS)?;
    ensure!(
        count == 12 && actual == *states,
        "{label} Inspect receipt parity mismatch ({count} rows): TLC-only {:?}, {label}-only {:?}",
        states.difference(&actual).collect::<Vec<_>>(),
        actual.difference(states).collect::<Vec<_>>()
    );
    Ok(())
}

fn native_run(work: &Path, tools: &Tools, states: &Rows, log: &mut String) -> Result<()> {
    let work = work.join("native");
    let exact = work.join("exact");
    let native_env = [
        ("CARGO_BUILD_JOBS", OsStr::new("1")),
        ("CARGO_INCREMENTAL", OsStr::new("0")),
        ("CARGO_PROFILE_DEV_DEBUG", OsStr::new("0")),
        ("CARGO_TARGET_DIR", OsStr::new("target")),
        ("CARGO_TERM_COLOR", OsStr::new("never")),
        ("RUSTC", tools.rustc.as_os_str()),
    ];
    let owner_lock = work.join("owner.lock");
    let reduced_lock = exact.join("Cargo.lock");
    fs::copy(&owner_lock, &reduced_lock)?;
    checked(
        command(
            log,
            &exact,
            &tools.cargo,
            &["metadata", "--offline", "--format-version", "1"],
            &native_env,
            40,
        )?,
        "Native metadata",
        0,
        &[],
        log,
    )?;
    let used = lock_ids(&reduced_lock)?;
    ensure!(
        used.len() == 2 && used.is_subset(&lock_ids(&owner_lock)?),
        "reduced native lock provenance mismatch: {used:?}"
    );
    let args = ["run", "--locked", "--offline"];
    let text = checked(
        command(log, &exact, &tools.cargo, &args, &native_env, 75)?,
        "Native exact",
        0,
        &[NATIVE_OK],
        log,
    )?;
    check_receipts(&text, "native", states)?;
    NATIVE_MUTANTS
        .iter()
        .try_for_each(|(name, _, _, message)| -> Result<()> {
            let dir = work.join(name);
            fs::copy(&reduced_lock, dir.join("Cargo.lock"))?;
            let error = format!("Error: {message:?}");
            let text = checked(
                command(log, &dir, &tools.cargo, &args, &native_env, 25)?,
                &format!("Native {name}"),
                1,
                &["Running `", &error],
                log,
            )?;
            ensure!(
                text.lines().any(|line| line == error),
                "Native {name}: expected exact scenario failure\n{text}"
            );
            Ok(())
        })
}

fn verus_run(work: &Path, tools: &Tools, states: &Rows, log: &mut String) -> Result<()> {
    let env = [
        ("RUSTUP_HOME", tools.verus_rustup.as_os_str()),
        ("RUSTUP_TOOLCHAIN", OsStr::new("1.100.1")),
    ];
    checked(
        command(
            log,
            work,
            &tools.verus,
            &[
                "--no-cheating",
                "--compile",
                "-o",
                "receipt",
                "receipt_verus.rs",
            ],
            &env,
            60,
        )?,
        "Verus exact",
        0,
        &["1 verified, 0 errors"],
        log,
    )?;
    let text = checked(
        command(log, work, "./receipt", &[], &[], 10)?,
        "Compiled Verus Inspect",
        0,
        &[],
        log,
    )?;
    check_receipts(&text, "Verus", states)?;
    // For a pending target with sticky uncertainty, the mutation violates the
    // Pending and Unknown equivalences. Require a diagnostic on those clauses.
    let text = checked(
        command(
            log,
            work,
            &tools.verus,
            &["--no-cheating", "receipt_mutant.rs"],
            &env,
            60,
        )?,
        "Verus mutant",
        1,
        &["error: postcondition not satisfied", "0 verified, 1 errors"],
        log,
    )?;
    ensure!(
        text.contains("receipt_mutant.rs:")
            && (text.contains("(code == 0) <==> (target > 0)")
                || text.contains("(code == 2) <==> (target == 0 && uncertain)")),
        "Verus mutant: expected failing Inspect postcondition\n{text}"
    );
    writeln!(
        log,
        "Exact Rust, TLC and compiled Verus Inspect: all 12 projected tuples match both directions (first poll only)."
    )?;
    Ok(())
}

fn check_pin(path: &Path, expected: &str) -> Result<()> {
    let actual = digest_file(path)?;
    ensure!(
        actual == expected,
        "{} changed: {actual}; expected {expected}",
        path.display()
    );
    Ok(())
}

/// Run the bounded model, native frozen-clock scenarios and Inspect receipt proof.
///
/// # Errors
/// Returns an error if tool pins, execution, control outcomes or receipt parity fail.
pub fn run(_root: &Path, work: &Path, tools: &Tools, log: &mut String) -> Result<()> {
    check_pin(&tools.jar, TLC_SHA)?;
    check_pin(&tools.verus, VERUS_SHA)?;
    check_pin(&tools.verus.with_file_name("rust_verify"), VERIFY_SHA)?;
    let work = work
        .canonicalize()
        .context("resolve writer work directory")?;
    let version = command(log, &work, &tools.rustc, &["--version"], &[], 10)?;
    ensure!(
        version
            .text
            .split_whitespace()
            .take(2)
            .eq(RUST_VERSION.split_whitespace()),
        "unexpected native rustc version: {}",
        version.text
    );
    checked(version, "Pinned native rustc", 0, &[RUST_VERSION], log)?;
    let states = tlc_run(&work, tools, log)?;
    native_run(&work, tools, &states, log)?;
    verus_run(&work, tools, &states, log)
}
