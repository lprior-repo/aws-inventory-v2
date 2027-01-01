use crate::catalog_validation::{compare, read};
use nix::{
    errno::Errno,
    sys::{
        resource::{UsageWho, getrusage},
        signal::{Signal, killpg},
        time::TimeValLike,
    },
    unistd::Pid,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "usage: run_catalog_validation BASELINE CANDIDATE CATALOG OUTPUT [--samples N]";
const LIMIT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(1);
const OUTPUT_BYTES: u64 = 1_048_576;

struct Args {
    baseline: PathBuf,
    candidate: PathBuf,
    catalog: PathBuf,
    output: PathBuf,
    samples: u8,
}

fn args(items: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Args> {
    let mut items_iter = items.into_iter();
    let mut paths = Vec::with_capacity(4);
    let mut samples = 5;
    while let Some(item) = items_iter.next() {
        match item.to_str() {
            Some("--samples") => {
                samples = items_iter
                    .next()
                    .and_then(|arg| arg.into_string().ok())
                    .and_then(|n| n.parse::<u8>().ok())
                    .filter(|n| (3..=31).contains(n))
                    .ok_or("samples must be between 3 and 31")?;
            }
            Some("--") => {
                paths.extend(items_iter.map(PathBuf::from));
                break;
            }
            Some(flag) if flag.starts_with('-') => {
                return Err(format!("unknown option: {flag}").into());
            }
            _ => paths.push(PathBuf::from(item)),
        }
    }
    let [baseline, candidate, catalog, output] = paths.try_into().map_err(|_| USAGE)?;
    Ok(Args {
        baseline,
        candidate,
        catalog,
        output,
        samples,
    })
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {}: {err}", self.0.display());
        }
    }
}

impl Scratch {
    fn new(output: &Path) -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = output.join(format!(".catalog-probe-{}-{stamp}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

#[derive(Clone, Copy)]
struct Cpu {
    user_us: i64,
    system_us: i64,
}

impl Cpu {
    fn children() -> Result<Self> {
        let usage = getrusage(UsageWho::RUSAGE_CHILDREN)?;
        Ok(Self {
            user_us: usage.user_time().num_microseconds(),
            system_us: usage.system_time().num_microseconds(),
        })
    }

    fn since(self, old: Self) -> Result<(f64, f64)> {
        fn seconds(before: i64, after: i64) -> Result<f64> {
            let delta = after
                .checked_sub(before)
                .filter(|&v| v >= 0)
                .ok_or("child CPU counter moved backward")?;
            let converted_delta = u64::try_from(delta)?;
            Ok(Duration::from_micros(converted_delta).as_secs_f64())
        }
        Ok((
            seconds(old.user_us, self.user_us)?,
            seconds(old.system_us, self.system_us)?,
        ))
    }
}

fn stop(child: &mut Child) -> Result<()> {
    let signal = i32::try_from(child.id())
        .map_err(|err| err.to_string())
        .and_then(|pid| match killpg(Pid::from_raw(pid), Signal::SIGKILL) {
            Ok(()) | Err(Errno::ESRCH) => Ok(()),
            Err(err) => Err(err.to_string()),
        });
    let fallback = if signal.is_err() {
        child.kill()
    } else {
        Ok(())
    };
    let reap = child.wait();
    match (signal, fallback, reap) {
        (Ok(()), Ok(()), Ok(_)) => Ok(()),
        (matched_signal, matched_fallback, matched_reap) => Err(format!(
            "probe cleanup: group={matched_signal:?}, leader={matched_fallback:?}, reap={matched_reap:?}"
        )
        .into()),
    }
}

fn wait(child: &mut Child, started: Instant, limit: Duration) -> Result<std::process::ExitStatus> {
    let polls = u64::try_from(limit.as_millis())?.saturating_add(1);
    for _ in 0..polls {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {}
            Err(err) => {
                let reap = child.wait();
                return Err(format!("probe poll failed: {err}; reap={reap:?}").into());
            }
        }
        let remaining = limit.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            break;
        }
        thread::sleep(remaining.min(POLL));
    }
    stop(child)?;
    Err(format!("probe exceeded its {} ms timeout", limit.as_millis()).into())
}

struct Bench<'a> {
    mode: &'static str,
    binary: &'a Path,
    catalog: &'a Path,
    catalog_pin: &'a FilePin,
}
struct RunReceipt {
    stdout: String,
    row: Value,
}

#[derive(PartialEq, Eq)]
struct FilePin {
    bytes: u64,
    sha256: String,
}

fn typed_receipt(stdout: &str, pin: &FilePin) -> Result<[Value; 3]> {
    let mut lines = stdout.lines();
    let header: Value = serde_json::from_str(lines.next().ok_or("missing metadata row")?)?;
    if header.get("catalog_bytes").and_then(Value::as_u64) != Some(pin.bytes)
        || header.get("catalog_sha256").and_then(Value::as_str) != Some(pin.sha256.as_str())
        || header.get("file_io_excluded").and_then(Value::as_bool) != Some(true)
        || header.get("samples").and_then(Value::as_u64) != Some(1)
        || header.get("warmups").and_then(Value::as_u64) != Some(0)
        || header.get("phase").is_some()
    {
        return Err("probe metadata does not match the pinned catalog or invocation".into());
    }
    let [service, runtime] = super::catalog_validation::PHASES.map(|(name, counts)| {
        let row: Value = serde_json::from_str(lines.next().ok_or("missing phase row")?)?;
        if row.get("phase").and_then(Value::as_str) != Some(name)
            || row.get("sample").and_then(Value::as_u64) != Some(0)
            || !row
                .get("elapsed_ns")
                .and_then(Value::as_u64)
                .is_some_and(|ns| ns > 0)
            || row.get("catalog_bytes").is_some()
            || counts
                .iter()
                .any(|field| row.get(field).and_then(Value::as_u64).is_none())
        {
            return Err(format!("invalid {name} receipt").into());
        }
        Ok::<_, Box<dyn std::error::Error>>(row)
    });
    if lines.next().is_some() {
        return Err("probe emitted extra rows".into());
    }
    Ok([header, service?, runtime?])
}

fn probe(bench: &Bench<'_>, scratch: &Scratch, pair: u8, limit: Duration) -> Result<RunReceipt> {
    let capture = scratch.0.join(format!("{pair}-{}", bench.mode));
    fs::create_dir(&capture)?;
    let stdout = capture.join("stdout");
    let stderr = capture.join("stderr");
    let mut command = Command::new(bench.binary);
    command
        .arg(bench.catalog)
        .args(["1", "0"])
        .stdin(Stdio::null())
        .stdout(File::create(&stdout)?)
        .stderr(File::create(&stderr)?)
        .process_group(0);
    let before = Cpu::children()?;
    let started = Instant::now();
    let mut child = command.spawn()?;
    let status = wait(&mut child, started, limit)?;
    let elapsed = u64::try_from(started.elapsed().as_nanos())?;
    let (user, system) = Cpu::children()?.since(before)?;
    if !status.success() {
        return Err(format!(
            "{} exited {status}: {}",
            bench.binary.display(),
            read_capture(&stderr)?
        )
        .into());
    }
    let resolved_stdout = read_capture(&stdout)?;
    let rows = typed_receipt(&resolved_stdout, bench.catalog_pin)?;
    let phase_rows: Vec<Value> = rows
        .iter()
        .filter_map(|row| Some(json!([row.get("phase")?, row.get("elapsed_ns")?])))
        .collect();
    writeln!(
        io::stdout(),
        "{pair} {} {}",
        bench.mode,
        Value::Array(phase_rows)
    )?;
    io::stdout().flush()?;
    let row = json!({
        "pair": pair,
        "mode": bench.mode,
        "command": [bench.binary.to_string_lossy(), bench.catalog.to_string_lossy(), "1", "0"],
        "rows": rows,
        "process_wall_ns": elapsed,
        "user_s": user,
        "system_s": system
    });
    Ok(RunReceipt {
        stdout: resolved_stdout,
        row,
    })
}

fn read_capture(path: &Path) -> Result<String> {
    let mut text = String::new();
    File::open(path)?
        .take(OUTPUT_BYTES.saturating_add(1))
        .read_to_string(&mut text)?;
    if u64::try_from(text.len())? > OUTPUT_BYTES {
        return Err(format!("{} exceeds probe output limit", path.display()).into());
    }
    Ok(text)
}

fn digest(path: &Path) -> Result<FilePin> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = vec![0; 65_536];
    loop {
        let bytes = file.read(&mut buffer)?;
        if bytes == 0 {
            break;
        }
        total = total
            .checked_add(u64::try_from(bytes)?)
            .ok_or("file size overflow")?;
        hasher.update(buffer.get(..bytes).ok_or("file read size exceeds buffer")?);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        std::fmt::Write::write_fmt(&mut hex, format_args!("{byte:02x}"))?;
    }
    Ok(FilePin {
        bytes: total,
        sha256: hex,
    })
}

fn json_file(path: &Path, value: &Value) -> Result<()> {
    let mut file = File::create(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    Ok(())
}

fn order(pair: u8) -> [bool; 2] {
    let baseline_first = pair.is_multiple_of(2);
    [baseline_first, !baseline_first]
}

fn prepare_output(output: &Path) -> Result<()> {
    fs::create_dir_all(output)?;
    if fs::read_dir(output)?.next().transpose()?.is_some() {
        return Err(format!("output directory is not empty: {}", output.display()).into());
    }
    Ok(())
}

fn execute(args: &Args) -> Result<bool> {
    let catalog = args.catalog.canonicalize()?;
    let baseline = args.baseline.canonicalize()?;
    let candidate = args.candidate.canonicalize()?;
    prepare_output(&args.output)?;
    let catalog_pin = digest(&catalog)?;
    let scratch = Scratch::new(&args.output)?;
    let old_path = args.output.join("baseline.jsonl");
    let new_path = args.output.join("candidate.jsonl");
    let mut old_log = File::create(&old_path)?;
    let mut new_log = File::create(&new_path)?;
    let mut receipts = Vec::with_capacity(usize::from(args.samples).saturating_mul(2));
    for pair in 0..args.samples {
        for old in order(pair) {
            let (mode, binary, log) = if old {
                ("baseline", &baseline, &mut old_log)
            } else {
                ("candidate", &candidate, &mut new_log)
            };
            let outcome = probe(
                &Bench {
                    mode,
                    binary,
                    catalog: &catalog,
                    catalog_pin: &catalog_pin,
                },
                &scratch,
                pair,
                LIMIT,
            )?;
            log.write_all(outcome.stdout.as_bytes())?;
            if !outcome.stdout.ends_with('\n') {
                log.write_all(b"\n")?;
            }
            log.flush()?;
            receipts.push(outcome.row);
        }
    }
    if digest(&catalog)? != catalog_pin {
        return Err("catalog changed during benchmark run".into());
    }
    json_file(&args.output.join("paired-runs.json"), &json!(receipts))?;
    json_file(
        &args.output.join("run-environment.json"),
        &json!({
            "catalog_sha256": catalog_pin.sha256,
            "binary_sha256": {"baseline": digest(&baseline)?.sha256, "candidate": digest(&candidate)?.sha256},
            "samples_per_mode": args.samples,
            "processes": "fresh process per sample",
            "order": "alternating AB/BA",
            "warmups": 0,
            "logical_cpus": thread::available_parallelism().ok().map(std::num::NonZeroUsize::get),
            "file_io_and_hashing_excluded_from_phase_timers": true
        }),
    )?;
    let result = compare(&read(&old_path)?, &read(&new_path)?, [0.5, 0.8])?;
    json_file(&args.output.join("comparison.json"), &result)?;
    println!(
        "{}",
        serde_json::to_string_pretty(result.get("phases").ok_or("missing report phases")?)?
    );
    Ok(result.get("passed") == Some(&Value::Bool(true)))
}

pub fn main() -> ExitCode {
    let mut items = env::args_os().skip(1).peekable();
    if items
        .peek()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match args(items) {
        Err(err) => {
            eprintln!("{USAGE}\n{err}");
            ExitCode::from(2)
        }
        Ok(args) => match execute(&args) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_and_mismatched_child_receipts_fail_before_acceptance() -> Result<()> {
        let pin = FilePin {
            bytes: 4,
            sha256: "a".repeat(64),
        };
        let text = [
            json!({"catalog_bytes":4,"catalog_sha256":pin.sha256,"file_io_excluded":true,"samples":1,"warmups":0}),
            json!({"phase":"service_validation","sample":0,"elapsed_ns":1,"services":1,"shapes":2}),
            json!({"phase":"runtime_catalog","sample":0,"elapsed_ns":1,"plans":3,"schemas":4,"relations":5}),
        ].map(|row| row.to_string()).join("\n");
        typed_receipt(&text, &pin)?;
        for invalid in [
            text.replacen(&pin.sha256, &"b".repeat(64), 1),
            text.replace("\"samples\":1", "\"samples\":2"),
            text.replace("\"sample\":0", "\"sample\":1"),
            text.replace("\"elapsed_ns\":1", "\"elapsed_ns\":true"),
            text.replace("\"plans\":3", "\"plans\":-1"),
            text.replace("runtime_catalog", "service_validation"),
            format!("{text}\n{{}}"),
        ] {
            assert!(typed_receipt(&invalid, &pin).is_err());
        }
        Ok(())
    }

    #[test]
    fn stale_output_is_rejected_without_touching_existing_files() -> Result<()> {
        let scratch = Scratch::new(&env::temp_dir())?;
        prepare_output(&scratch.0)?;
        let stale = scratch.0.join("comparison.json");
        fs::write(&stale, "preserve me")?;
        assert!(prepare_output(&scratch.0).is_err());
        assert_eq!(fs::read_to_string(stale)?, "preserve me");
        Ok(())
    }

    #[test]
    fn alternation_and_sample_bounds() {
        assert_eq!(order(0), [true, false]);
        assert_eq!(order(1), [false, true]);
        assert_eq!(order(2), [true, false]);
        for (value, accepted) in [("2", false), ("3", true), ("31", true), ("32", false)] {
            assert_eq!(
                args(["a", "b", "c", "out", "--samples", value].map(Into::into)).is_ok(),
                accepted
            );
        }
    }

    #[test]
    fn process_group_timeout_reaps_leader_and_stops_descendant() -> Result<()> {
        let scratch = Scratch::new(&env::temp_dir())?;
        let late = scratch.0.join("late");
        let mut child = Command::new("sh")
            .args(["-c", "(sleep 0.35; touch \"$1\") & wait", "fixture"])
            .arg(&late)
            .process_group(0)
            .spawn()?;
        let deadline = Instant::now();
        assert!(wait(&mut child, deadline, Duration::from_millis(45)).is_err());
        assert!(child.try_wait()?.is_some());
        thread::sleep(Duration::from_millis(400));
        assert!(!late.exists());
        Ok(())
    }
}
