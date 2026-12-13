use anyhow::{bail, ensure, Context, Result};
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
    for key in ["PATH", "HOME", "CARGO_HOME", "RUSTUP_HOME"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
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
    let until = Instant::now() + Duration::from_secs(timeout_secs);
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
        std::thread::sleep(Duration::from_millis(20));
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
    use super::decode_output;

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
