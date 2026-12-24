use super::{
    Observation, SCHEMA_VERSION, SuiteResult,
    args::Options,
    manifest::{Entry, Manifest},
    stats::Summary,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
};

const MAX_REPORT_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Environment {
    pub os: String,
    pub architecture: String,
    pub kernel: Option<String>,
    pub cpu_model: Option<String>,
    pub available_parallelism: usize,
    pub cpu_quota: Option<String>,
    pub memory_total: Option<String>,
    pub memory_limit: Option<String>,
    pub machine_id_sha256: Option<String>,
    pub compiler: String,
    pub profile: String,
    pub build_options: BTreeMap<String, String>,
    pub target: String,
    pub rustflags: String,
    pub target_features: String,
    pub crate_features: Vec<String>,
    pub database: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Provenance {
    pub observed_git_commit: Option<String>,
    pub worktree_state: String,
    pub worktree_diff_sha256: Option<String>,
    pub binary_sha256: String,
    pub lockfile_sha256: String,
    pub catalog_sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Resources {
    pub scope: String,
    pub peak_rss_bytes: Option<u64>,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
    pub voluntary_context_switches: Option<u64>,
    pub involuntary_context_switches: Option<u64>,
    pub unavailable_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    Passed,
    Failed,
    TimedOut,
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CaseResult {
    pub entry: Entry,
    pub status: Status,
    pub error: Option<String>,
    pub samples: Vec<Observation>,
    pub summary: Option<Summary>,
    pub resources: Resources,
    pub process_wall_ns: u64,
    pub diagnostics: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Counts {
    pub catalogued: usize,
    pub selected: usize,
    pub executed: usize,
    pub passed: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub skipped: usize,
    pub cancelled: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Report {
    pub schema_version: u32,
    pub started_unix_seconds: u64,
    pub options: Options,
    pub environment: Environment,
    pub provenance: Provenance,
    pub counts: Counts,
    pub results: Vec<CaseResult>,
    pub limitations: Vec<String>,
}

pub(super) fn write_json(path: &Path, value: &impl Serialize) -> SuiteResult {
    let parent = path
        .parent()
        .ok_or("report path requires a parent directory")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(temporary.as_file_mut(), value)?;
    temporary.as_file_mut().write_all(b"\n")?;
    temporary.as_file_mut().sync_all()?;
    temporary.persist_noclobber(path)?;
    Ok(())
}

pub(super) fn create_exclusive(path: &Path) -> SuiteResult<std::fs::File> {
    Ok(OpenOptions::new().write(true).create_new(true).open(path)?)
}

pub(super) fn read_json<T: DeserializeOwned>(path: &Path) -> SuiteResult<T> {
    let bytes = read_bounded(path, MAX_REPORT_BYTES)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) fn read_bounded(path: &Path, limit: u64) -> SuiteResult<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len())? > limit {
        return Err("file exceeds benchmark input limit".into());
    }
    Ok(bytes)
}

pub(super) fn fingerprint(path: &Path) -> SuiteResult<String> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > 1_073_741_824 {
        return Err("fingerprint input exceeds 1 GiB".into());
    }
    let mut reader = std::io::BufReader::new(file);
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 65_536];
    for _ in 0..=16_384 {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok(base16ct::lower::encode_string(&hash.finalize()));
        }
        hash.update(
            buffer
                .get(..count)
                .ok_or("fingerprint read exceeds buffer")?,
        );
    }
    Err("fingerprint input grew beyond limit".into())
}

pub(super) fn environment() -> Environment {
    let cpu = optional_file("/proc/cpuinfo");
    let memory = optional_file("/proc/meminfo");
    let machine = std::env::var("CMDB_BENCH_MACHINE_ID")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| optional_file("/etc/machine-id").filter(|value| !value.is_empty()))
        .or_else(|| {
            std::env::var("COMPUTERNAME")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| command("sysctl", &["-n", "kern.hostuuid"]).filter(|value| !value.is_empty()));
    Environment {
        os: std::env::consts::OS.into(),
        architecture: std::env::consts::ARCH.into(),
        kernel: optional_file("/proc/sys/kernel/osrelease").or_else(|| command("uname", &["-r"])),
        cpu_model: cpu
            .as_deref()
            .and_then(|value| field(value, "model name"))
            .or_else(|| command("sysctl", &["-n", "machdep.cpu.brand_string"]))
            .or_else(|| std::env::var("PROCESSOR_IDENTIFIER").ok()),
        available_parallelism: std::thread::available_parallelism()
            .map_or(0, std::num::NonZero::get),
        cpu_quota: optional_file("/sys/fs/cgroup/cpu.max"),
        memory_total: memory.as_deref().and_then(|value| field(value, "MemTotal")),
        memory_limit: optional_file("/sys/fs/cgroup/memory.max"),
        machine_id_sha256: machine.map(|value| super::manifest::digest(value.trim().as_bytes())),
        compiler: env!("CMDB_BENCH_RUSTC").into(),
        profile: env!("CMDB_BENCH_PROFILE").into(),
        build_options: [
            ("opt_level", env!("CMDB_BENCH_OPT_LEVEL").into()),
            ("debug", env!("CMDB_BENCH_DEBUG").into()),
            ("debug_assertions", cfg!(debug_assertions).to_string()),
            (
                "profile_environment_overrides",
                env!("CMDB_BENCH_PROFILE_OVERRIDES").into(),
            ),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect(),
        target: env!("CMDB_BENCH_TARGET").into(),
        rustflags: env!("CMDB_BENCH_CARGO_ENCODED_RUSTFLAGS").into(),
        target_features: env!("CMDB_BENCH_CARGO_CFG_TARGET_FEATURE").into(),
        crate_features: features(),
        database: BTreeMap::new(),
    }
}

fn features() -> Vec<String> {
    [
        ("collector", cfg!(feature = "collector")),
        ("desktop", cfg!(feature = "desktop")),
    ]
    .into_iter()
    .filter(|(_, enabled)| *enabled)
    .map(|(name, _)| name.to_owned())
    .collect()
}

const COMMAND_OUTPUT_LIMIT: usize = 1_048_576;

#[derive(Debug)]
struct CommandOutput {
    stdout: Vec<u8>,
    success: bool,
    overflow: bool,
}

fn command(program: &str, args: &[&str]) -> Option<String> {
    let output = command_output(program, args)?;
    if !output.success || output.overflow || output.stdout.len() > COMMAND_OUTPUT_LIMIT {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|value| value.trim().to_owned())
}

// Bound the pipe before draining it: `.output()` buffers the whole stdout in
// memory and waits for EOF, so an unbounded producer can exhaust the collector
// and a child that never closes the pipe can block forever. Read at most one
// byte past the cap, then kill the child once the cap is reached.
fn command_output(program: &str, args: &[&str]) -> Option<CommandOutput> {
    use std::process::Stdio;
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let mut reader = std::io::BufReader::new(stdout);
    let mut stdout_bytes = Vec::new();
    let read = reader
        .by_ref()
        .take(u64::try_from(COMMAND_OUTPUT_LIMIT).ok()?.saturating_add(1))
        .read_to_end(&mut stdout_bytes);
    let overflow = read.is_err() || stdout_bytes.len() > COMMAND_OUTPUT_LIMIT;
    if overflow {
        let _kill = child.kill();
        let _wait = child.wait();
        return Some(CommandOutput {
            stdout: stdout_bytes,
            success: false,
            overflow: true,
        });
    }
    let status = child.wait().ok()?;
    Some(CommandOutput {
        stdout: stdout_bytes,
        success: status.success(),
        overflow: false,
    })
}

fn optional_file(path: &str) -> Option<String> {
    read_bounded(Path::new(path), 1_048_576)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|value| value.trim().to_owned())
}

fn field(text: &str, name: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.trim() == name)
        .map(|(_, value)| value.trim().to_owned())
}

pub(super) fn provenance(catalog: &Path) -> SuiteResult<Provenance> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = root.to_str().ok_or("workspace path is not UTF-8")?;
    let status = command(
        "git",
        &[
            "-C",
            directory,
            "status",
            "--porcelain",
            "--untracked-files=normal",
        ],
    );
    let diff = command("git", &["-C", directory, "diff", "--binary", "HEAD"]);
    Ok(Provenance {
        observed_git_commit: command("git", &["-C", directory, "rev-parse", "HEAD"]),
        worktree_state: status.map_or_else(
            || "unavailable".into(),
            |text| {
                if text.is_empty() {
                    "clean".into()
                } else {
                    "dirty".into()
                }
            },
        ),
        worktree_diff_sha256: diff.map(|value| super::manifest::digest(value.as_bytes())),
        binary_sha256: fingerprint(&std::env::current_exe()?)?,
        lockfile_sha256: env!("CMDB_BENCH_LOCKFILE_SHA256").into(),
        catalog_sha256: fingerprint(catalog)?,
    })
}

pub(super) fn resources() -> Resources {
    let status = optional_file("/proc/self/status");
    let io = optional_file("/proc/self/io");
    let number = |text: Option<&str>, key| {
        text.and_then(|value| field(value, key)).and_then(|value| {
            value
                .split_whitespace()
                .next()
                .and_then(|word| word.parse::<u64>().ok())
        })
    };
    Resources {
        scope: "worker lifetime including fixture setup, warmup, measured samples and cleanup; PostgreSQL server excluded".into(),
        peak_rss_bytes: number(status.as_deref(), "VmHWM").and_then(|value| value.checked_mul(1024)),
        read_bytes: number(io.as_deref(), "read_bytes"), write_bytes: number(io.as_deref(), "write_bytes"),
        voluntary_context_switches: number(status.as_deref(), "voluntary_ctxt_switches"),
        involuntary_context_switches: number(status.as_deref(), "nonvoluntary_ctxt_switches"),
        unavailable_reason: status.is_none().then(|| "Linux /proc process metrics unavailable on this platform".into()),
    }
}

pub(super) fn counts(manifest: &Manifest, results: &[CaseResult]) -> SuiteResult<Counts> {
    let count = |status| {
        results
            .iter()
            .filter(|result| result.status == status)
            .count()
    };
    let passed = count(Status::Passed);
    let failed = count(Status::Failed);
    let timed_out = count(Status::TimedOut);
    // Include a cancelled worker that actually started, while excluding a
    // scenario refused before spawn and pending scenarios after cancellation.
    let executed = results
        .iter()
        .filter(|result| result.process_wall_ns > 0)
        .count();
    Ok(Counts {
        catalogued: manifest.catalogued,
        selected: manifest.selected,
        executed,
        passed,
        failed,
        timed_out,
        skipped: count(Status::Skipped),
        cancelled: count(Status::Cancelled),
    })
}

pub(super) fn finish(report: &Report) -> SuiteResult {
    write_json(&report.options.out.join("report.json"), report)?;
    let mut output = create_exclusive(&report.options.out.join("summary.md"))?;
    writeln!(
        output,
        "# Inventory performance suite\n\nSchema: {SCHEMA_VERSION}. Profile: {:?}.\n\nCatalogued: {}. Selected: {}. Executed: {}. Passed: {}. Failed: {}. Timed out: {}. Skipped: {}. Cancelled: {}.\n",
        report.options.profile,
        report.counts.catalogued,
        report.counts.selected,
        report.counts.executed,
        report.counts.passed,
        report.counts.failed,
        report.counts.timed_out,
        report.counts.skipped,
        report.counts.cancelled
    )?;
    writeln!(
        output,
        "| Scenario | Status | Batch median (ns) | Work units/s | Operation p99 (ns) |\n|---|---|---:|---:|---:|"
    )?;
    for result in &report.results {
        let median = result
            .summary
            .as_ref()
            .map(|value| value.batch_wall_time.median_ns.to_string())
            .unwrap_or_default();
        let rate = result
            .summary
            .as_ref()
            .map(|value| value.operations_per_second.to_string())
            .unwrap_or_default();
        let p99 = result
            .summary
            .as_ref()
            .and_then(|value| value.operation_latency.as_ref())
            .and_then(|value| value.p99_ns)
            .map(|value| value.to_string())
            .unwrap_or_else(|| "unavailable".into());
        writeln!(
            output,
            "| {} | {:?} | {median} | {rate} | {p99} |",
            result.entry.metadata.id, result.status
        )?;
    }
    writeln!(output, "\n## Measurement limits\n")?;
    for limitation in &report.limitations {
        writeln!(output, "- {limitation}")?;
    }
    output.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite::check;

    #[test]
    fn oversized_child_output_is_rejected_after_bounded_read() -> SuiteResult {
        let output = command_output("sh", &["-c", "head -c 3145728 /dev/zero"])
            .ok_or("child failed to run")?;
        check(output.overflow, "3 MiB child must overflow the cap")?;
        check(
            output.stdout.len() <= COMMAND_OUTPUT_LIMIT.saturating_add(1),
            "bounded read must stop at the cap plus one byte",
        )?;
        check(
            command("sh", &["-c", "head -c 3145728 /dev/zero"]).is_none(),
            "oversized child output must be rejected",
        )?;
        Ok(())
    }

    #[test]
    fn small_successful_child_output_is_trimmed() -> SuiteResult {
        check(
            command("sh", &["-c", "printf hello"]).as_deref() == Some("hello"),
            "small successful output must be returned trimmed",
        )?;
        Ok(())
    }

    #[test]
    fn failing_child_output_is_rejected() -> SuiteResult {
        check(
            command("sh", &["-c", "exit 3"]).is_none(),
            "failing child output must be rejected",
        )?;
        Ok(())
    }
}
