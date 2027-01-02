use super::{assert_sections, snapshot};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s08::{PublishError, publish_snapshot};
use inventory_fleet_core::Partition;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CHILD_SELECTOR: &str = "ais08::syscalls::syscall_child_entrypoint";
const CHILD_CASE: &str = "AIS08_SYSCALL_CHILD";
const CHILD_DIRECTORY: &str = "AIS08_SYSCALL_DIRECTORY";
const CHILD_PID_FILE: &str = "AIS08_SYSCALL_CHILD_PID_FILE";
const SYSCALL_EVIDENCE_DIR: &str = "AIS08_SYSCALL_EVIDENCE_DIR";
const DESTINATION_NAME: &str = "inventory.snapshot";
const EIO: i32 = 5;
const ENOSPC: i32 = 28;
const STAGE_WRITE_ORDINAL: usize = 16;
const BASELINE_DIGEST: [u8; 32] = [0x51; 32];
const REPLACEMENT_DIGEST: [u8; 32] = [0x61; 32];
const RETRY_DIGEST: [u8; 32] = [0x71; 32];
const FINAL_RETRY_DIGEST: [u8; 32] = [0x91; 32];

fn publish_typed_fixture(
    destination: &Path,
    stream: &[u8],
    directory_length: usize,
    expected_digest: &[u8; 32],
) -> Result<(), PublishError> {
    SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: expected_digest,
    }
    .publish(destination, stream, directory_length)
}

#[test]
fn syscall_injection_children_cover_publication_boundaries() -> Result<(), Box<dyn Error>> {
    run_parent_cases()
}

#[test]
fn syscall_child_entrypoint() -> Result<(), Box<dyn Error>> {
    match std::env::var(CHILD_CASE) {
        Ok(case) => run_child_case(&case),
        Err(std::env::VarError::NotPresent) => run_uninjected_success_case(),
        Err(error) => Err(error.into()),
    }
}

fn run_uninjected_success_case() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join(DESTINATION_NAME);
    let (stream, directory_length) = snapshot(b"accepted", b"verified records")?;
    publish_snapshot(&destination, &stream, directory_length)?;
    assert_sections(&destination, (b"accepted", b"verified records"))?;
    assert_eq!(
        fs::metadata(destination)?.permissions().mode() & 0o777,
        0o600
    );
    Ok(())
}

fn run_parent_cases() -> Result<(), Box<dyn Error>> {
    run_strace_case(
        "write_enospc",
        &format!("write:error=ENOSPC:when={STAGE_WRITE_ORDINAL}"),
        |trace, directory| {
            let failed_write = injected_line(trace, "write(", "ENOSPC");
            assert!(failed_write.contains("(INJECTED)"));
            assert!(failed_write.contains(&format!("{}/", directory.display())));
            assert!(!failed_write.contains(DESTINATION_NAME));
            assert!(failed_write.contains(".tmp") || failed_write.contains(".stage"));
            let failed_stage = failed_write
                .split_once('<')
                .and_then(|(_, path)| path.split_once('>'))
                .map(|(path, _)| path)
                .expect("injected write identifies its stage");
            assert!(!trace.lines().any(|line| {
                (line.contains("fsync(") || line.contains("rename")) && line.contains(failed_stage)
            }));
            let syncs = assert_sync_sequence(
                trace,
                directory,
                &[("stage", "success"), ("directory", "success")],
            );
            let renames = assert_rename_sequence(trace, directory, &["success"]);
            assert_trace_order(trace, &[failed_write, syncs[0], renames[0], syncs[1]]);
        },
    )?;
    run_strace_case(
        "file_sync_eio",
        "fsync:error=EIO:when=1",
        |trace, directory| {
            let syncs = assert_sync_sequence(
                trace,
                directory,
                &[
                    ("stage", "EIO"),
                    ("stage", "success"),
                    ("directory", "success"),
                ],
            );
            let renames = assert_rename_sequence(trace, directory, &["success"]);
            assert_trace_order(trace, &[syncs[0], syncs[1], renames[0], syncs[2]]);
        },
    )?;
    run_strace_case(
        "rename_eio",
        "rename,renameat,renameat2:error=EIO:when=1",
        |trace, directory| {
            let syncs = assert_sync_sequence(
                trace,
                directory,
                &[
                    ("stage", "success"),
                    ("stage", "success"),
                    ("directory", "success"),
                ],
            );
            let renames = assert_rename_sequence(trace, directory, &["EIO", "success"]);
            assert_trace_order(
                trace,
                &[syncs[0], renames[0], syncs[1], renames[1], syncs[2]],
            );
        },
    )?;
    run_strace_case(
        "directory_sync_eio",
        "fsync:error=EIO:when=2",
        |trace, directory| {
            let syncs = assert_sync_sequence(
                trace,
                directory,
                &[
                    ("stage", "success"),
                    ("directory", "EIO"),
                    ("stage", "success"),
                    ("directory", "success"),
                ],
            );
            let renames = assert_rename_sequence(trace, directory, &["success", "success"]);
            assert_trace_order(
                trace,
                &[
                    syncs[0], renames[0], syncs[1], syncs[2], renames[1], syncs[3],
                ],
            );
        },
    )?;
    run_repeated_directory_sync_failure_case()?;
    run_parent_retarget_case()?;
    run_restrictive_umask_case()?;
    Ok(())
}

fn run_strace_case(
    case: &str,
    injection: &str,
    verify_trace: impl FnOnce(&str, &Path),
) -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join(DESTINATION_NAME);
    let (baseline, baseline_length) = super::restart::typed_fixture(200, BASELINE_DIGEST)?;
    publish_typed_fixture(&destination, &baseline, baseline_length, &BASELINE_DIGEST)?;
    super::restart::verify_restart(
        &fs::read(&destination)?,
        baseline_length,
        &BASELINE_DIGEST,
        200,
    )?;
    let trace = run_straced_child(case, injection, directory.path())?;
    verify_trace(&trace, directory.path());
    let expected_length = super::restart::typed_fixture(400, RETRY_DIGEST)?.0.len();
    assert_leaf_reopened_after_directory_sync(
        &trace,
        directory.path(),
        u64::try_from(expected_length)?,
    );
    let reopened = fs::read(&destination)?;
    let (expected, resolved_expected_length) = super::restart::typed_fixture(400, RETRY_DIGEST)?;
    assert_eq!(reopened, expected);
    super::restart::verify_restart(&reopened, resolved_expected_length, &RETRY_DIGEST, 400)?;
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

fn run_straced_child(
    case: &str,
    injection: &str,
    directory: &Path,
) -> Result<String, Box<dyn Error>> {
    let trace_directory = tempfile::tempdir()?;
    let trace_path = trace_directory.path().join("strace.log");
    let executable = std::env::current_exe()?;
    let mut tracer = Command::new("/usr/bin/strace");
    let mut args = tracer.args([
        "-f",
        "-qq",
        "-yy",
        "-s",
        "512",
        "-o",
        trace_path.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "trace path is not UTF-8")
        })?,
        "-e",
        "trace=read,write,fsync,rename,renameat,renameat2,open,openat,openat2,newfstatat,statx",
    ]);
    if !injection.is_empty() {
        args = args.args(["-e", &format!("inject={injection}")]);
    }
    let command = args.arg("--");
    if case == "restrictive_umask" {
        command.args(["/bin/sh", "-c", "umask 0400; exec \"$@\"", "ais08-umask"]);
    }
    let status = command
        .arg(executable)
        .args(["--exact", CHILD_SELECTOR, "--nocapture", "--quiet"])
        .env(CHILD_CASE, case)
        .env(CHILD_DIRECTORY, directory)
        .env(CHILD_PID_FILE, directory.join(".tracee.pid"))
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()?;
    let trace = fs::read_to_string(&trace_path)?;
    if let Some(evidence_directory) = std::env::var_os(SYSCALL_EVIDENCE_DIR) {
        let converted_evidence_directory = PathBuf::from(evidence_directory);
        fs::create_dir_all(&converted_evidence_directory)?;
        let evidence_path = converted_evidence_directory.join(format!("{case}.strace.log"));
        let mut evidence = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(evidence_path)?;
        evidence.write_all(trace.as_bytes())?;
        evidence.sync_all()?;
    }
    assert!(
        status.success(),
        "straced child failed ({status}):\n{trace}"
    );
    Ok(trace)
}

fn assert_leaf_reopened_after_directory_sync(trace: &str, directory: &Path, expected_length: u64) {
    let lines: Vec<_> = trace.lines().collect();
    let directory_path = format!("<{}>", directory.display());
    let (directory_sync_index, directory_sync) = lines
        .iter()
        .enumerate()
        .rev()
        .find(|(_, line)| {
            line.contains("fsync(")
                && line.contains(&directory_path)
                && syscall_return(line) == Some(0)
        })
        .unwrap_or_else(|| panic!("missing successful directory fsync: {trace}"));
    let (rename_index, rename) = lines
        .iter()
        .enumerate()
        .rev()
        .find(|(_, line)| {
            line.contains("rename")
                && line.contains(DESTINATION_NAME)
                && syscall_return(line) == Some(0)
        })
        .unwrap_or_else(|| panic!("missing successful snapshot rename: {trace}"));
    let directory_descriptor = syscall_descriptor(directory_sync, "fsync")
        .unwrap_or_else(|| panic!("directory fsync has no descriptor: {directory_sync}"));
    let (parent_open_index, parent_open) = lines
        .iter()
        .enumerate()
        .skip(directory_sync_index + 1)
        .find(|(_, line)| {
            line.contains("openat(")
                && line.contains("O_DIRECTORY")
                && line.contains(&directory.display().to_string())
                && syscall_return(line).is_some_and(|descriptor| descriptor >= 0)
        })
        .unwrap_or_else(|| panic!("missing final successful parent open: {trace}"));
    let (leaf_open_index, leaf_open) = lines
        .iter()
        .enumerate()
        .skip(parent_open_index + 1)
        .find(|(_, line)| {
            line.contains(&format!(
                "openat({directory_descriptor}{directory_path}, \"{DESTINATION_NAME}\""
            )) && line.contains("O_RDONLY")
                && line.contains("O_NONBLOCK")
                && line.contains("O_NOFOLLOW")
                && line.contains("O_CLOEXEC")
                && syscall_return(line).is_some_and(|descriptor| descriptor >= 0)
        })
        .unwrap_or_else(|| panic!("missing successful locked-directory leaf open: {trace}"));
    let leaf_descriptor = syscall_return(leaf_open)
        .unwrap_or_else(|| panic!("leaf open has no descriptor: {leaf_open}"));
    let (leaf_read_index, leaf_read) = lines
        .iter()
        .enumerate()
        .skip(leaf_open_index + 1)
        .find(|(_, line)| {
            syscall_descriptor(line, "read") == Some(leaf_descriptor)
                && syscall_return(line).is_some_and(|bytes| bytes > 0)
        })
        .unwrap_or_else(|| panic!("missing successful read from reopened leaf: {trace}"));
    let (leaf_eof_index, leaf_eof) = lines
        .iter()
        .enumerate()
        .skip(leaf_read_index + 1)
        .find(|(_, line)| {
            syscall_descriptor(line, "read") == Some(leaf_descriptor)
                && syscall_return(line) == Some(0)
        })
        .unwrap_or_else(|| panic!("missing EOF read from reopened leaf: {trace}"));
    let bytes_read = lines[leaf_open_index + 1..=leaf_eof_index]
        .iter()
        .filter_map(|line| {
            (syscall_descriptor(line, "read") == Some(leaf_descriptor))
                .then(|| syscall_return(line))
                .flatten()
        })
        .filter(|bytes| *bytes > 0)
        .try_fold(0_u64, |total, bytes| {
            total.checked_add(u64::try_from(bytes).ok()?)
        });
    assert_eq!(bytes_read, Some(expected_length));
    let (_, final_stat) = lines
        .iter()
        .enumerate()
        .skip(leaf_eof_index + 1)
        .find(|(_, line)| {
            let syscall = if line.contains("newfstatat(") {
                "newfstatat"
            } else if line.contains("statx(") {
                "statx"
            } else {
                return false;
            };
            syscall_descriptor(line, syscall) == Some(directory_descriptor)
                && line.contains(&format!("\"{DESTINATION_NAME}\""))
                && syscall_return(line) == Some(0)
        })
        .unwrap_or_else(|| panic!("missing final locked-directory leaf stat: {trace}"));
    assert!(rename_index < directory_sync_index);
    assert_trace_order(
        trace,
        &[
            rename,
            directory_sync,
            parent_open,
            leaf_open,
            leaf_read,
            leaf_eof,
            final_stat,
        ],
    );
}

fn syscall_descriptor(line: &str, syscall: &str) -> Option<i64> {
    let call = line.split_once(&format!("{syscall}("))?.1;
    call.split_once(',')
        .map_or(call, |(first_argument, _)| first_argument)
        .split('<')
        .next()?
        .trim()
        .parse()
        .ok()
}

fn run_repeated_directory_sync_failure_case() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join(DESTINATION_NAME);
    let (baseline, baseline_length) = super::restart::typed_fixture(200, BASELINE_DIGEST)?;
    publish_snapshot(&destination, &baseline, baseline_length)?;

    for case in [
        "directory_sync_eio_unknown",
        "directory_sync_eio_retry_unknown",
    ] {
        let trace = run_straced_child(case, "fsync:error=EIO:when=2", directory.path())?;
        let syncs = assert_sync_sequence(
            &trace,
            directory.path(),
            &[("stage", "success"), ("directory", "EIO")],
        );
        let renames = assert_rename_sequence(&trace, directory.path(), &["success"]);
        assert_trace_order(&trace, &[syncs[0], renames[0], syncs[1]]);
    }

    let trace = run_straced_child("directory_sync_eio_retry_success", "", directory.path())?;
    let expected_length = super::restart::typed_fixture(500, FINAL_RETRY_DIGEST)?
        .0
        .len();
    assert_leaf_reopened_after_directory_sync(
        &trace,
        directory.path(),
        u64::try_from(expected_length)?,
    );
    let syncs = assert_sync_sequence(
        &trace,
        directory.path(),
        &[("stage", "success"), ("directory", "success")],
    );
    let renames = assert_rename_sequence(&trace, directory.path(), &["success"]);
    assert_trace_order(&trace, &[syncs[0], renames[0], syncs[1]]);

    let (expected, resolved_expected_length) =
        super::restart::typed_fixture(500, FINAL_RETRY_DIGEST)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, expected);
    super::restart::verify_restart(
        &reopened,
        resolved_expected_length,
        &FINAL_RETRY_DIGEST,
        500,
    )?;
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

fn run_parent_retarget_case() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::{MetadataExt, symlink};
    use std::time::{Duration, Instant};

    let directory = tempfile::tempdir()?;
    let original = directory.path().join("original");
    let other = directory.path().join("other");
    let link = directory.path().join("link");
    let replacement_link = directory.path().join("replacement-link");
    fs::create_dir(&original)?;
    fs::create_dir(&other)?;
    symlink(&original, &link)?;
    symlink(&other, &replacement_link)?;
    let destination = link.join(DESTINATION_NAME);
    let (baseline, baseline_length) = super::restart::typed_fixture(200, BASELINE_DIGEST)?;
    publish_typed_fixture(&destination, &baseline, baseline_length, &BASELINE_DIGEST)?;

    let baseline_identity = fs::metadata(&original.join(DESTINATION_NAME))?;
    let watched_target = original.join(DESTINATION_NAME);
    let watched_directory = directory.path().to_path_buf();
    let watched_link = link.clone();
    let watched_replacement_link = replacement_link.clone();
    let retarget = std::thread::spawn(move || -> io::Result<()> {
        let pid_file = watched_directory.join(".tracee.pid");
        let deadline = Instant::now() + Duration::from_secs(120);
        let pid = loop {
            if let Ok(contents) = fs::read_to_string(&pid_file) {
                if let Ok(pid) = contents.trim().parse::<u32>() {
                    break pid;
                }
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "tracee pid handshake timed out",
                ));
            }
            std::thread::yield_now();
        };
        let status_path = format!("/proc/{pid}/status");
        loop {
            let current = fs::metadata(&watched_target)?;
            let replaced = (current.dev(), current.ino())
                != (baseline_identity.dev(), baseline_identity.ino());
            if let Ok(status) = fs::read_to_string(&status_path) {
                let stopped = status
                    .lines()
                    .find_map(|line| line.strip_prefix("State:"))
                    .is_some_and(|state| {
                        state.trim_start().starts_with('T') || state.trim_start().starts_with('t')
                    });
                if replaced && stopped {
                    fs::rename(&watched_replacement_link, &watched_link)?;
                    signal_tracee(pid, "-CONT")?;
                    return Ok(());
                }
            }
            if Instant::now() >= deadline {
                signal_tracee(pid, "-KILL")?;
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "tracee did not reach injected fsync stop",
                ));
            }
            std::thread::yield_now();
        }
    });
    let trace = run_straced_child(
        "parent_retarget",
        "fsync:signal=SIGSTOP:when=2",
        directory.path(),
    )?;
    retarget
        .join()
        .map_err(|_| io::Error::other("retarget handshake panicked"))??;
    fs::remove_file(directory.path().join(".tracee.pid"))?;
    let rename = trace
        .lines()
        .find(|line| {
            line.contains("rename") && line.contains(DESTINATION_NAME) && line.contains("= 0")
        })
        .unwrap_or_else(|| panic!("missing successful publication rename: {trace}"));
    let retargeted_open = trace
        .lines()
        .find(|line| {
            line.contains("openat(")
                && line.contains(&format!("\"{}\"", link.display()))
                && line.contains("O_DIRECTORY")
                && line.contains(&format!("<{}/other>", directory.path().display()))
                && line
                    .rsplit_once(" = ")
                    .and_then(|(_, result)| result.split('<').next())
                    .and_then(|result| result.trim().parse::<i64>().ok())
                    .is_some_and(|descriptor| descriptor >= 0)
        })
        .unwrap_or_else(|| panic!("missing full-path open through retargeted parent: {trace}"));
    let directory_sync = trace
        .lines()
        .find(|line| {
            line.contains("fsync(")
                && line.contains(&format!("<{}>", original.display()))
                && syscall_return(line) == Some(0)
        })
        .unwrap_or_else(|| panic!("missing successful locked-directory fsync: {trace}"));
    let retargeted_descriptor = syscall_return(retargeted_open)
        .filter(|descriptor| *descriptor >= 0)
        .unwrap_or_else(|| panic!("retargeted parent has no descriptor: {retargeted_open}"));
    assert!(
        !trace.lines().any(|line| {
            line.contains(&format!("openat({retargeted_descriptor}<"))
                && line.contains(&format!("\"{DESTINATION_NAME}\""))
                && line.contains("O_RDONLY")
        }),
        "snapshot leaf was opened through retargeted parent: {trace}"
    );
    assert_trace_order(&trace, &[rename, directory_sync, retargeted_open]);

    assert_eq!(fs::read_link(&link)?, other);
    assert!(matches!(
        fs::read(&destination),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    ));
    let replacement = super::restart::typed_fixture(300, REPLACEMENT_DIGEST)?.0;
    assert_eq!(fs::read(&original.join(DESTINATION_NAME))?, replacement);
    symlink(&original, &replacement_link)?;
    fs::rename(&replacement_link, &link)?;
    let (retry, retry_length) = super::restart::typed_fixture(400, RETRY_DIGEST)?;
    assert_eq!(fs::read_link(&link)?, original);
    assert_eq!(fs::read_dir(&original)?.count(), 1);
    assert_eq!(fs::read_dir(&other)?.count(), 0);
    publish_typed_fixture(&destination, &retry, retry_length, &RETRY_DIGEST)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, retry);
    super::restart::verify_restart(&reopened, retry_length, &RETRY_DIGEST, 400)?;
    Ok(())
}

fn run_directory_sync_failure_child(case: &str) -> Result<(), Box<dyn Error>> {
    let (prior_generation, prior_digest, replacement_generation, replacement_digest) = match case {
        "directory_sync_eio_unknown" => (200, BASELINE_DIGEST, 300, REPLACEMENT_DIGEST),
        "directory_sync_eio_retry_unknown" => (300, REPLACEMENT_DIGEST, 400, RETRY_DIGEST),
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown retry case").into()),
    };
    let directory = child_directory()?;
    let destination = directory.join(DESTINATION_NAME);
    let before = fs::read(&destination)?;
    super::restart::verify_restart(
        &before,
        super::directory_length(&before)?,
        &prior_digest,
        prior_generation,
    )?;
    let (replacement, replacement_length) =
        super::restart::typed_fixture(replacement_generation, replacement_digest)?;
    let Err(error) = publish_typed_fixture(
        &destination,
        &replacement,
        replacement_length,
        &replacement_digest,
    ) else {
        return Err(io::Error::other("publication succeeded despite injected failure").into());
    };
    assert!(matches!(
        error,
        PublishError::DurabilityUnknown(e) if e.raw_os_error() == Some(EIO)
    ));
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, replacement);
    super::restart::verify_restart(
        &reopened,
        replacement_length,
        &replacement_digest,
        replacement_generation,
    )?;
    assert_eq!(fs::read_dir(&directory)?.count(), 1);
    Ok(())
}

fn run_restrictive_umask_case() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let destination = directory.path().join(DESTINATION_NAME);
    let (baseline, baseline_length) = snapshot(b"baseline", b"records")?;
    publish_snapshot(&destination, &baseline, baseline_length)?;
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o644))?;
    let trace = run_straced_child("restrictive_umask", "", directory.path())?;
    assert_private_stage_creation(&trace, directory.path());
    assert_eq!(
        fs::metadata(&destination)?.permissions().mode() & 0o777,
        0o600
    );
    assert_sections(&destination, (b"restricted", b"umask"))?;
    assert_eq!(fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

fn run_directory_sync_success_child() -> Result<(), Box<dyn Error>> {
    let directory = child_directory()?;
    let destination = directory.join(DESTINATION_NAME);
    let before = fs::read(&destination)?;
    super::restart::verify_restart(
        &before,
        super::directory_length(&before)?,
        &RETRY_DIGEST,
        400,
    )?;
    let (replacement, replacement_length) = super::restart::typed_fixture(500, FINAL_RETRY_DIGEST)?;
    publish_typed_fixture(
        &destination,
        &replacement,
        replacement_length,
        &FINAL_RETRY_DIGEST,
    )?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, replacement);
    super::restart::verify_restart(&reopened, replacement_length, &FINAL_RETRY_DIGEST, 500)?;
    assert_eq!(fs::read_dir(&directory)?.count(), 1);
    Ok(())
}

fn signal_tracee(pid: u32, signal: &str) -> io::Result<()> {
    let status = Command::new("/bin/kill")
        .args([signal, &pid.to_string()])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("failed to send {signal} to tracee")))
    }
}

fn run_parent_retarget_error_child() -> Result<(), Box<dyn Error>> {
    let directory = child_directory()?;
    let original = directory.join("original");
    let other = directory.join("other");
    let link = directory.join("link");
    let destination = link.join(DESTINATION_NAME);
    let target = original.join(DESTINATION_NAME);
    let before = fs::read(&destination)?;
    super::restart::verify_restart(
        &before,
        super::directory_length(&before)?,
        &BASELINE_DIGEST,
        200,
    )?;
    fs::write(
        std::env::var_os(CHILD_PID_FILE)
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "tracee pid file is missing"))?,
        std::process::id().to_string(),
    )?;
    let (replacement, replacement_length) = super::restart::typed_fixture(300, REPLACEMENT_DIGEST)?;
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &REPLACEMENT_DIGEST,
    };
    let result = expected.publish(&destination, &replacement, replacement_length);
    assert!(matches!(
        result,
        Err(PublishError::DurabilityUnknown(error)) if error.kind() == io::ErrorKind::Other
    ));
    assert_eq!(fs::read_link(&link)?, other);
    assert!(matches!(
        fs::read(&destination),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    ));
    let published = fs::read(&target)?;
    assert_eq!(published, replacement);
    super::restart::verify_restart(&published, replacement_length, &REPLACEMENT_DIGEST, 300)?;
    assert_eq!(fs::read_dir(&original)?.count(), 1);
    assert_eq!(fs::read_dir(&other)?.count(), 0);

    Ok(())
}

fn run_child_case(case: &str) -> Result<(), Box<dyn Error>> {
    match case {
        "write_enospc" | "file_sync_eio" | "rename_eio" | "directory_sync_eio" => {
            run_fault_case(case)
        }
        "directory_sync_eio_unknown" | "directory_sync_eio_retry_unknown" => {
            run_directory_sync_failure_child(case)
        }
        "directory_sync_eio_retry_success" => run_directory_sync_success_child(),
        "parent_retarget" => run_parent_retarget_error_child(),
        "restrictive_umask" => run_restrictive_umask_child(),
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown syscall child case").into()),
    }
}

fn run_fault_case(case: &str) -> Result<(), Box<dyn Error>> {
    let directory = child_directory()?;
    let destination = directory.join(DESTINATION_NAME);
    let (replacement, replacement_length) = super::restart::typed_fixture(300, REPLACEMENT_DIGEST)?;
    let expected = SnapshotIdentity {
        partition: Partition::AwsCn,
        catalog_digest: &REPLACEMENT_DIGEST,
    };
    let before = fs::read(&destination)?;
    super::restart::verify_restart(
        &before,
        super::directory_length(&before)?,
        &BASELINE_DIGEST,
        200,
    )?;

    if case == "write_enospc" {
        let mut sink = fs::File::options().write(true).open("/dev/null")?;
        for _ in 1..STAGE_WRITE_ORDINAL {
            sink.write_all(&[0])?;
        }
    }
    let Err(error) = expected.publish(&destination, &replacement, replacement_length) else {
        return Err(io::Error::other("publication succeeded despite injected failure").into());
    };
    match case {
        "write_enospc" | "file_sync_eio" | "rename_eio" => {
            let next_expected = if case == "write_enospc" { ENOSPC } else { EIO };
            assert!(
                matches!(error, PublishError::BeforeRename(e) if e.raw_os_error() == Some(next_expected))
            );
            let reopened = fs::read(&destination)?;
            assert_eq!(reopened, before);
            super::restart::verify_restart(
                &reopened,
                super::directory_length(&reopened)?,
                &BASELINE_DIGEST,
                200,
            )?;
        }
        "directory_sync_eio" => {
            assert!(
                matches!(error, PublishError::DurabilityUnknown(e) if e.raw_os_error() == Some(EIO))
            );
            let reopened = fs::read(&destination)?;
            assert_eq!(reopened, replacement);
            super::restart::verify_restart(
                &reopened,
                replacement_length,
                &REPLACEMENT_DIGEST,
                300,
            )?;
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown fault case").into()),
    }
    assert_eq!(fs::read_dir(&directory)?.count(), 1);
    let (retry, retry_length) = super::restart::typed_fixture(400, RETRY_DIGEST)?;
    publish_typed_fixture(&destination, &retry, retry_length, &RETRY_DIGEST)?;
    let reopened = fs::read(&destination)?;
    assert_eq!(reopened, retry);
    super::restart::verify_restart(&reopened, retry_length, &RETRY_DIGEST, 400)?;
    assert_eq!(fs::read_dir(&directory)?.count(), 1);
    Ok(())
}

fn assert_private_stage_creation(trace: &str, directory: &Path) {
    let owned_directory = directory.display().to_string();
    let creations: Vec<_> = trace
        .lines()
        .filter(|line| {
            (line.contains("open(") || line.contains("openat(") || line.contains("openat2("))
                && line.contains(&owned_directory)
                && (line.contains(".tmp") || line.contains(".stage"))
                && line.contains("O_CREAT")
        })
        .filter_map(|line| {
            let returned_fd = line
                .rsplit_once(" = ")?
                .1
                .split('<')
                .next()?
                .trim()
                .parse::<i64>()
                .ok()?;
            (returned_fd >= 0).then_some(line)
        })
        .collect();
    assert_eq!(
        creations.len(),
        1,
        "expected one successful private-stage creation: {trace}"
    );
    let creation = creations[0];
    assert!(
        creation.contains("O_EXCL"),
        "stage creation is not exclusive: {creation}"
    );
    let call = creation
        .split_once(" = ")
        .map(|(call, _)| call)
        .unwrap_or_default();
    let mode = if call.contains("openat2(") {
        call.split_once("mode=")
            .and_then(|(_, mode)| mode.split([',', '}']).next())
    } else {
        call.rsplit_once(", ")
            .map(|(_, mode)| mode.trim_end_matches(')'))
    }
    .and_then(|mode| u32::from_str_radix(mode, 8).ok());
    assert_eq!(
        mode,
        Some(0o600),
        "stage creation mode is not private: {creation}"
    );
}

fn run_restrictive_umask_child() -> Result<(), Box<dyn Error>> {
    let directory = child_directory()?;
    let destination = directory.join(DESTINATION_NAME);
    let (replacement, replacement_length) = snapshot(b"restricted", b"umask")?;
    publish_snapshot(&destination, &replacement, replacement_length)?;
    assert_eq!(
        fs::metadata(&destination)?.permissions().mode() & 0o777,
        0o600
    );
    assert_sections(&destination, (b"restricted", b"umask"))?;
    assert_eq!(fs::read_dir(&directory)?.count(), 1);
    Ok(())
}

fn child_directory() -> Result<PathBuf, Box<dyn Error>> {
    std::env::var_os(CHILD_DIRECTORY)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "child directory is missing").into())
}

fn assert_sync_sequence<'a>(
    trace: &'a str,
    directory: &Path,
    expected: &[(&str, &str)],
) -> Vec<&'a str> {
    let syncs = sync_lines(trace);
    assert_eq!(
        syncs.len(),
        expected.len(),
        "unexpected fsync sequence: {trace}"
    );
    for (line, (location, result)) in syncs.iter().zip(expected) {
        match *location {
            "stage" => {
                assert!(line.contains(&format!("{}/", directory.display())));
                assert!(!line.contains(&format!("<{}>", directory.display())));
                assert!(!line.contains(DESTINATION_NAME));
            }
            "directory" => assert!(line.contains(&format!("<{}>", directory.display()))),
            _ => panic!("unknown sync location"),
        }
        match *result {
            "success" => assert!(line.contains("= 0"), "unexpected fsync result: {line}"),
            errno => assert!(
                line.contains(&format!("= -1 {errno}")),
                "unexpected fsync result: {line}"
            ),
        }
    }
    syncs
}

fn assert_rename_sequence<'a>(trace: &'a str, directory: &Path, expected: &[&str]) -> Vec<&'a str> {
    let renames: Vec<_> = trace
        .lines()
        .filter(|line| line.contains("rename") && line.contains(DESTINATION_NAME))
        .collect();
    assert_eq!(
        renames.len(),
        expected.len(),
        "unexpected rename sequence: {trace}"
    );
    let directory_path = format!("<{}>", directory.display());
    let descriptor = sync_lines(trace)
        .into_iter()
        .find_map(|line| {
            line.split_once("fsync(")?
                .1
                .split_once(&directory_path)
                .map(|(fd, _)| fd)
        })
        .unwrap_or_else(|| panic!("missing sync of {directory_path}: {trace}"));
    let anchor = format!("\"/proc/self/fd/{descriptor}/");
    for (line, result) in renames.iter().zip(expected) {
        assert_eq!(
            line.matches(&anchor).count(),
            2,
            "wrong rename anchor: {line}"
        );
        assert!(line.contains(&format!("{anchor}{DESTINATION_NAME}\"")));
        match *result {
            "success" => {
                assert!(line.contains("= 0"), "unexpected rename result: {line}");
                assert_renamed_stage_was_written_and_synced(trace, directory, line, &anchor);
            }
            errno => assert!(
                line.contains(&format!("= -1 {errno}")),
                "unexpected rename result: {line}"
            ),
        }
    }
    renames
}

fn assert_renamed_stage_was_written_and_synced(
    trace: &str,
    directory: &Path,
    rename: &str,
    anchor: &str,
) {
    let source = rename
        .split_once(anchor)
        .map(|(_, source)| source.split('"').next().unwrap_or_default())
        .unwrap_or_else(|| panic!("rename source is not anchored: {rename}"));
    let stage_name = source
        .rsplit('/')
        .next()
        .filter(|name| name.starts_with(".tmp") || name.starts_with(".stage"))
        .unwrap_or_else(|| panic!("rename source is not a staging file: {rename}"));
    let stage_path = format!("{}/{stage_name}", directory.display());
    let stage_writes: Vec<_> = trace
        .lines()
        .filter_map(|line| {
            descriptor_for_stage(line, "write", &stage_path).map(|descriptor| (line, descriptor))
        })
        .collect();
    assert!(
        stage_writes
            .iter()
            .any(|(line, _)| matches!(syscall_return(line), Some(bytes) if bytes > 0)),
        "no successful write to renamed stage {stage_path}: {trace}"
    );
    let (sync, sync_descriptor) = trace
        .lines()
        .find_map(|line| {
            let descriptor = descriptor_for_stage(line, "fsync", &stage_path)?;
            (syscall_return(line) == Some(0)).then_some((line, descriptor))
        })
        .unwrap_or_else(|| {
            panic!("no successful file sync for renamed stage {stage_path}: {trace}")
        });
    for (write, write_descriptor) in stage_writes {
        assert_eq!(
            write_descriptor, sync_descriptor,
            "stage fd changed: {trace}"
        );
        assert_trace_order(trace, &[write, sync, rename]);
    }
}

fn descriptor_for_stage<'a>(line: &'a str, syscall: &str, stage_path: &str) -> Option<&'a str> {
    let call_start = line.find(syscall)? + syscall.len() + 1;
    let call = &line[call_start..];
    let path_start = call.find('<')?;
    let descriptor = call[..path_start].trim();
    let annotated_path = &call[path_start + 1..];
    if !annotated_path.starts_with(stage_path)
        || annotated_path.as_bytes().get(stage_path.len()) != Some(&b'>')
    {
        return None;
    }
    Some(descriptor)
}

fn syscall_return(line: &str) -> Option<i64> {
    line.rsplit_once(" = ")?
        .1
        .split([' ', '<'])
        .next()?
        .parse()
        .ok()
}

fn assert_trace_order(trace: &str, events: &[&str]) {
    let mut offset = 0;
    let positions: Vec<_> = events
        .iter()
        .map(|event| {
            let position = trace[offset..]
                .find(event)
                .map(|relative| offset + relative)
                .unwrap_or_else(|| panic!("trace event missing: {event}\n{trace}"));
            offset = position + event.len();
            position
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "syscall order differs from expected: {trace}"
    );
}

fn injected_line<'a>(trace: &'a str, syscall: &str, errno: &str) -> &'a str {
    let matches: Vec<_> = trace
        .lines()
        .filter(|line| line.contains(syscall) && line.contains(&format!("= -1 {errno}")))
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "unexpected injected syscall trace:\n{trace}"
    );
    matches[0]
}

fn sync_lines(trace: &str) -> Vec<&str> {
    trace
        .lines()
        .filter(|line| line.contains("fsync("))
        .collect()
}
