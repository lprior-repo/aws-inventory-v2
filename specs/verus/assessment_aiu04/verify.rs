use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;

const VERUS_SHA256: &str = "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8";
const VERIFY_SHA256: &str = "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900";

fn verify_tool(tool: &Path) -> io::Result<()> {
    for (path, digest) in [
        (tool, VERUS_SHA256),
        (tool.with_file_name("rust_verify").as_path(), VERIFY_SHA256),
    ] {
        let output = match Command::new("sha256sum").arg(path).output() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Command::new("shasum")
                .args(["-a", "256"])
                .arg(path)
                .output()?,
            result => result?,
        };
        if !output.status.success()
            || String::from_utf8_lossy(&output.stdout)
                .split_whitespace()
                .next()
                != Some(digest)
        {
            return Err(io::Error::other("Verus executable hash mismatch"));
        }
    }
    Ok(())
}

struct PrivateTempDir(PathBuf);

impl PrivateTempDir {
    fn create() -> io::Result<Self> {
        #[cfg(unix)]
        {
            let mut random = File::open("/dev/urandom")?;
            for _ in 0..16 {
                let mut bytes = [0_u8; 32];
                random.read_exact(&mut bytes)?;
                let mut name = String::with_capacity(64);
                for byte in bytes {
                    use std::fmt::Write as _;
                    write!(name, "{byte:02x}").map_err(io::Error::other)?;
                }
                let path = env::temp_dir().join(format!("assessment-aiu04-verus-{name}"));
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                match builder.create(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not allocate private Verus temporary directory",
            ))
        }
        #[cfg(not(unix))]
        {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "private Verus temporary directories require Unix permissions",
            ))
        }
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn gnu_timeout() -> io::Result<OsString> {
    for candidate in ["timeout", "gtimeout"] {
        match Command::new(candidate).arg("--version").output() {
            Ok(output)
                if output.status.success()
                    && String::from_utf8_lossy(&output.stdout)
                        .lines()
                        .next()
                        .is_some_and(|line| line.contains("GNU coreutils")) =>
            {
                return Ok(candidate.into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "GNU timeout or gtimeout is required",
    ))
}

fn timed_command(timeout: &OsString, seconds: u8, command: &mut Command) -> io::Result<Output> {
    let mut timed = Command::new(timeout);
    timed
        .arg("--kill-after=5s")
        .arg(format!("{seconds}s"))
        .arg(command.get_program())
        .args(command.get_args())
        .current_dir(command.get_current_dir().unwrap_or_else(|| Path::new(".")));
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => {
                timed.env(key, value);
            }
            None => {
                timed.env_remove(key);
            }
        }
    }
    timed.output()
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?;
    let source = root.join("aiu04_verus.rs");
    let tool = PathBuf::from(
        env::var_os("VERUS_BIN").ok_or_else(|| io::Error::other("VERUS_BIN required"))?,
    );
    verify_tool(&tool)?;
    let rustup_home = PathBuf::from(
        env::var_os("VERUS_RUSTUP_HOME")
            .ok_or_else(|| io::Error::other("VERUS_RUSTUP_HOME required"))?,
    );
    let private_dir = PrivateTempDir::create()?;
    let output = private_dir.0.join("proof");
    let timeout = gnu_timeout()?;
    let mut verifier = Command::new(&tool);
    verifier
        .args([
            "--edition=2024",
            "--cfg",
            "inventory_verus",
            "--compile",
            "-o",
        ])
        .arg(&output)
        .arg(&source)
        .env("RUSTUP_HOME", rustup_home)
        .env(
            "RUSTUP_TOOLCHAIN",
            env::var_os("RUSTUP_TOOLCHAIN").unwrap_or_else(|| "1.100.1".into()),
        )
        .current_dir(&root);
    let result = timed_command(&timeout, 90, &mut verifier)?;
    let mut log = String::from_utf8_lossy(&result.stdout).into_owned();
    log.push_str(&String::from_utf8_lossy(&result.stderr));
    print!("{log}");
    if !result.status.success()
        || !log.lines().any(|line| {
            line.split_once("verification results:: ")
                .and_then(|(_, details)| details.strip_suffix(" verified, 0 errors"))
                .and_then(|count| count.parse::<u32>().ok())
                .is_some_and(|count| count > 0)
        })
    {
        return Err(io::Error::other(
            "production-linked U04 Verus proofs did not verify",
        ));
    }
    let mut executable = Command::new(&output);
    executable.current_dir(&root);
    let run = timed_command(&timeout, 15, &mut executable)?.status;
    if run.success() {
        Ok(())
    } else {
        Err(io::Error::other("U04 Verus proof executable failed"))
    }
}
