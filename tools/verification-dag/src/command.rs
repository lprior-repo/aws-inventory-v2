use anyhow::{Context, Result, bail, ensure};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io::{Read, Seek};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Run {
    pub code: i32,
    pub text: String,
}

pub fn run(
    log: &mut String,
    cwd: &Path,
    program: impl AsRef<OsStr>,
    args: &[&str],
    env: &[(&str, &OsStr)],
    timeout_secs: u64,
) -> Result<Run> {
    let program = program.as_ref();
    writeln!(log, "cwd={} {program:?} {args:?}", cwd.display())?;
    let mut output = tempfile::tempfile()?;
    let mut command = Command::new(program);
    command.env_clear();
    let search = std::env::var_os("PATH").context("missing PATH")?;
    let absolute = std::env::split_paths(&search)
        .filter(|path| path.is_absolute())
        .collect::<Vec<_>>();
    ensure!(
        !absolute.is_empty(),
        "PATH contains no absolute directories"
    );
    command.env("PATH", std::env::join_paths(absolute)?);
    for key in ["HOME", "CARGO_HOME", "RUSTUP_HOME"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let until = Instant::now()
        .checked_add(Duration::from_secs(timeout_secs))
        .context("timeout overflow")?;
    let mut child = command
        .args(args)
        .current_dir(cwd)
        .env("LC_ALL", "C")
        .env("RUSTUP_TOOLCHAIN", "1.100.0")
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output.try_clone()?)
        .process_group(0)
        .spawn()
        .with_context(|| format!("starting {program:?}"))?;
    #[cfg(target_os = "linux")]
    let completion = {
        use rustix::process::{Pid, PidfdFlags, pidfd_open};
        pidfd_open(Pid::from_child(&child), PidfdFlags::empty()).ok()
    };
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= until || output.metadata()?.len() > 32 * 1024 * 1024 {
            let group = format!("-{}", child.id());
            let killed = Command::new("/usr/bin/kill")
                .args(["-KILL", "--", &group])
                .status()?;
            ensure!(
                killed.success() || child.try_wait()?.is_some(),
                "failed to stop {program:?}"
            );
            child.wait()?;
            bail!("{program:?} exceeded time or output bound");
        }
        let interval = until
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(20));
        #[cfg(target_os = "linux")]
        if let Some(fd) = &completion {
            use rustix::event::{PollFd, PollFlags, Timespec, poll};
            let timeout = Timespec {
                tv_sec: 0,
                tv_nsec: interval.subsec_nanos().into(),
            };
            if poll(&mut [PollFd::new(fd, PollFlags::IN)], Some(&timeout)).is_ok() {
                continue;
            }
        }
        std::thread::sleep(interval);
    };
    output.rewind()?;
    let mut data = Vec::new();
    output.take(32 * 1024 * 1024 + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= 32 * 1024 * 1024, "tool output exceeds 32 MiB");
    let text = decode_output(data);
    writeln!(log, "exit={status}\n{text}")?;
    let code = status.code().context("tool terminated by signal")?;
    Ok(Run { code, text })
}

fn decode_output(data: Vec<u8>) -> String {
    match String::from_utf8(data) {
        Ok(text) => text,
        Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_output, run};
    use std::path::Path;

    #[test]
    fn short_child_preserves_exit_code_and_output() -> anyhow::Result<()> {
        let result = run(
            &mut String::new(),
            Path::new("."),
            "/bin/sh",
            &["-c", "printf done; exit 7"],
            &[],
            5,
        )?;
        assert_eq!(result.code, 7);
        assert_eq!(result.text, "done");
        Ok(())
    }

    #[test]
    fn watchdog_reaps_timed_out_group() {
        let result = run(
            &mut String::new(),
            Path::new("."),
            "/bin/sh",
            &["-c", "sleep 5 & wait"],
            &[],
            0,
        );
        assert!(result.is_err_and(|e| e.to_string().contains("exceeded time or output bound")));
    }

    #[test]
    fn watchdog_rejects_oversized_output() {
        let result = run(
            &mut String::new(),
            Path::new("."),
            "/bin/sh",
            &[
                "-c",
                "dd if=/dev/zero bs=1048576 count=33 2>/dev/null && sleep 5",
            ],
            &[],
            3,
        );
        assert!(result.is_err_and(|e| e.to_string().contains("exceeded time or output bound")));
    }

    #[test]
    fn output_decoding_preserves_valid_utf8() {
        let text = String::from("tool output: café\n");
        assert_eq!(decode_output(text.clone().into_bytes()), text);
    }

    #[test]
    fn output_decoding_replaces_invalid_utf8_lossily() {
        let data = b"before\xffafter".to_vec();
        assert_eq!(decode_output(data), "before�after");
    }
}
