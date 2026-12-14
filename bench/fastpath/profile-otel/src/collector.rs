use std::{
    ffi::OsStr,
    io::{self, Write},
    num::NonZeroU16,
    process::{Command, Stdio},
};

pub(crate) const PORT_ENV: &str = "AWS_INVENTORY_PROFILE_OTLP_PORT";

pub(crate) fn port(value: Option<&OsStr>) -> io::Result<Option<NonZeroU16>> {
    let Some(value) = value else {
        return Ok(None);
    };
    value
        .to_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse().ok())
        .map(Some)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid collector port"))
}

pub(crate) fn submit(port: NonZeroU16, data: &[u8]) -> io::Result<()> {
    let url = format!("http://127.0.0.1:{port}/v1/traces");
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "--disable",
            "--silent",
            "--noproxy",
            "*",
            "--proto",
            "=http",
            "--connect-timeout",
            "2",
            "--max-time",
            "2",
            "--fail",
            "--output",
            "/dev/null",
            "--write-out",
            "%{http_code}",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "--",
        ])
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let sent = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("collector request pipe missing"))
        .and_then(|mut pipe| pipe.write_all(data));
    let response = child.wait_with_output()?;
    sent?;
    if response.status.success() && response.stdout == b"200" {
        Ok(())
    } else {
        Err(io::Error::other(
            "collector did not acknowledge HTTP request",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_selection_defaults_off_and_only_accepts_numeric_nonzero_port() -> io::Result<()> {
        assert_eq!(port(None)?, None);
        assert_eq!(
            port(Some(OsStr::new("4318")))?.map(NonZeroU16::get),
            Some(4318)
        );
        for bad in [
            "",
            "0",
            "65536",
            "-1",
            "+1",
            "localhost:4318",
            "1/path",
            " 1",
        ] {
            assert!(port(Some(OsStr::new(bad))).is_err());
        }
        Ok(())
    }
}
