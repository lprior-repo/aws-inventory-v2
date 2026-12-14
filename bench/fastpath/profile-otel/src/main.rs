#![forbid(unsafe_code)]
mod collector;
use std::{
    env,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{fs::OpenOptionsExt, process::ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "usage: inventory-profile-otel cpu|counters|cold|calls|microbench NEW_OTLP_JSON -- COMMAND [ARGS...]";

#[derive(Clone, Copy)]
enum Mode {
    Cpu,
    Counters,
    Cold,
    Calls,
    Microbench,
}

impl Mode {
    fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "cpu" => Self::Cpu,
            "counters" => Self::Counters,
            "cold" => Self::Cold,
            "calls" => Self::Calls,
            "microbench" => Self::Microbench,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Counters => "counters",
            Self::Cold => "cold",
            Self::Calls => "calls",
            Self::Microbench => "microbench",
        }
    }
}

struct Trace {
    trace: String,
    span: String,
}

impl Trace {
    fn new() -> io::Result<Self> {
        let mut ids = File::open("/dev/urandom")?;
        Ok(Self {
            trace: random_hex::<16>(&mut ids)?,
            span: random_hex::<8>(&mut ids)?,
        })
    }

    fn traceparent(&self) -> String {
        format!("00-{}-{}-01", self.trace, self.span)
    }

    fn json(&self, mode: Mode, started: u64, elapsed: u64, outcome: Outcome) -> io::Result<String> {
        let ended = started
            .checked_add(elapsed)
            .ok_or_else(|| io::Error::other("profiling time out of range"))?;
        let status = if matches!(outcome, Outcome::Success) {
            1
        } else {
            2
        };
        Ok(format!(
            concat!(
                "{{\"resourceSpans\":[{{\"resource\":{{\"attributes\":[",
                "{{\"key\":\"service.name\",\"value\":{{\"stringValue\":\"aws-inventory-profiler\"}}}}]}},",
                "\"scopeSpans\":[{{\"scope\":{{\"name\":\"aws_inventory.profiler\"}},\"spans\":[{{",
                "\"traceId\":\"{}\",\"spanId\":\"{}\",\"name\":\"inventory.profile.run\",\"kind\":1,",
                "\"startTimeUnixNano\":\"{}\",\"endTimeUnixNano\":\"{}\",",
                "\"attributes\":[{{\"key\":\"inventory.profile.mode\",\"value\":{{\"stringValue\":\"{}\"}}}},",
                "{{\"key\":\"inventory.profile.outcome\",\"value\":{{\"stringValue\":\"{}\"}}}}],",
                "\"status\":{{\"code\":{}}}}}]}}]}}]}}\n"
            ),
            self.trace,
            self.span,
            started,
            ended,
            mode.name(),
            outcome.name(),
            status
        ))
    }
}

fn random_hex<const N: usize>(input: &mut impl Read) -> io::Result<String> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    if bytes == [0; N] {
        return Err(io::Error::other("invalid profiling trace identity"));
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

enum Outcome {
    Success,
    Exit,
    Signal,
    Launch,
}
impl Outcome {
    fn name(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Exit => "nonzero_exit",
            Self::Signal => "signal",
            Self::Launch => "launch_error",
        }
    }
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        drop(fs::remove_file(&self.0));
    }
}

fn publish(path: &Path, suffix: &str, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stage_path = parent.join(format!(".inventory-profile-otel-{suffix}.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .mode(0o600)
        .create_new(true)
        .open(&stage_path)?;
    let stage = Stage(stage_path);
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::hard_link(&stage.0, path)
}

struct Args {
    mode: Mode,
    path: PathBuf,
    command: OsString,
    args: Vec<OsString>,
}

fn args() -> Option<Args> {
    let mut args = env::args_os().skip(1);
    let mode = Mode::parse(args.next()?.to_str()?)?;
    let path = PathBuf::from(args.next()?);
    if path.file_name().is_none() || args.next()? != "--" {
        return None;
    }
    let command = args.next()?;
    if command.is_empty() {
        return None;
    }
    let args = args.take(4097).collect::<Vec<_>>();
    if args.len() > 4096 {
        return None;
    }
    Some(Args {
        mode,
        path,
        command,
        args,
    })
}

fn run(args: Args) -> io::Result<u8> {
    match fs::symlink_metadata(&args.path) {
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "profiling trace already exists",
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let trace = Trace::new()?;
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let wall = u64::try_from(wall).map_err(io::Error::other)?;
    let clock = Instant::now();
    let status = Command::new(args.command)
        .args(args.args)
        .env("AWS_INVENTORY_PROFILE_TRACEPARENT", trace.traceparent())
        .status();
    let (code, outcome) = match status {
        Ok(status) if status.success() => (0, Outcome::Success),
        Ok(status) => match status.code() {
            Some(code) => (u8::try_from(code).map_err(io::Error::other)?, Outcome::Exit),
            None => {
                let code = status
                    .signal()
                    .and_then(|n| u8::try_from(n).ok())
                    .and_then(|n| n.checked_add(128))
                    .ok_or_else(|| io::Error::other("unknown child status"))?;
                (code, Outcome::Signal)
            }
        },
        Err(_) => (125, Outcome::Launch),
    };
    let span = u64::try_from(clock.elapsed().as_nanos())
        .map_err(io::Error::other)
        .and_then(|elapsed| trace.json(args.mode, wall, elapsed, outcome));
    if span
        .and_then(|json| {
            publish(&args.path, &trace.trace, json.as_bytes())?;
            let port = env::var_os(collector::PORT_ENV);
            let sent = collector::port(port.as_deref()).and_then(|port| match port {
                Some(port) => collector::submit(port, json.as_bytes()),
                None => Ok(()),
            });
            if sent.is_err() {
                eprintln!("profile trace collector delivery failed");
            }
            Ok(())
        })
        .is_err()
    {
        eprintln!("profile trace publication failed");
    }
    Ok(code)
}

fn main() -> ExitCode {
    if env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--help" || x == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let Some(args) = args() else {
        eprintln!("{USAGE}");
        return ExitCode::from(64);
    };
    match run(args) {
        Ok(code) => ExitCode::from(code),
        Err(_) => {
            eprintln!("profile trace initialization failed");
            ExitCode::from(125)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_zero_identity_and_timestamp_overflow() -> io::Result<()> {
        assert!(random_hex::<8>(&mut [0; 8].as_slice()).is_err());
        let trace = Trace {
            trace: "12".repeat(16),
            span: "34".repeat(8),
        };
        assert_eq!(
            trace.traceparent(),
            format!("00-{}-{}-01", trace.trace, trace.span)
        );
        assert!(
            trace
                .json(Mode::Cpu, u64::MAX, 1, Outcome::Success)
                .is_err()
        );
        Ok(())
    }
}
