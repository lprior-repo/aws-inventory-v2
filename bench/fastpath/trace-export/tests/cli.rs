use std::{
    fs, io, os::unix::fs::PermissionsExt, path::PathBuf, process::Command, time::SystemTime,
};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn exports_exact_rows_and_rejects_incomplete_capture() -> Result<(), Box<dyn std::error::Error>> {
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_nanos();
    let fixture =
        Fixture(std::env::temp_dir().join(format!("inventory-trace-{}-{id}", std::process::id())));
    fs::create_dir(&fixture.0)?;
    let log = fixture.0.join("sweep.log");
    let out = fixture.0.join("events");
    let source = include_str!("fixtures/sweep.log");
    fs::write(&log, source)?;
    let command = || {
        Command::new(env!("CARGO_BIN_EXE_inventory-call-trace"))
            .arg(&log)
            .arg(&out)
            .output()
    };
    let first = command()?;
    if !first.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&first.stderr).into_owned()).into());
    }
    let data = fs::read_to_string(out.join("events.csv"))?;
    assert_eq!(
        data,
        include_str!("fixtures/events.csv.lf").replace('\n', "\r\n")
    );
    let page = fs::read_to_string(out.join("timeline.html"))?;
    assert!(page.contains("[\"attempt\",2,9,\"false\",null,\"ec2\",\"DescribeRegions\",\"us-east-1\",4,1,\"false\",\"unclassified\",null,null,null,null,null,null]"));
    assert!(!page.contains("ancillary text"));
    for (path, mode) in [
        (out.clone(), 0o700),
        (out.join("events.csv"), 0o600),
        (out.join("timeline.html"), 0o600),
    ] {
        assert_eq!(fs::metadata(path)?.permissions().mode() & 0o777, mode);
    }
    assert!(!command()?.status.success());
    assert_eq!(fs::read_to_string(out.join("events.csv"))?, data);
    fs::write(&log, source.replace("api_attempts=2", "api_attempts=3"))?;
    let bad_out = fixture.0.join("bad");
    let bad = Command::new(env!("CARGO_BIN_EXE_inventory-call-trace"))
        .arg(&log)
        .arg(&bad_out)
        .output()?;
    assert!(!bad.status.success());
    assert!(String::from_utf8(bad.stderr)?.contains("event counts disagree"));
    assert!(!bad_out.exists());
    Ok(())
}
