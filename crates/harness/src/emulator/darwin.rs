use rustix::process::Pid;
use std::io;
use std::process::{Command, Output, Stdio};

fn observe(selector: &str, pid: i32) -> io::Result<Output> {
    if pid <= 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Command::new("/bin/ps")
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .args([selector, &pid.to_string(), "-o", "pid=,pgid=,state="])
        .output()
}

fn process_rows(output: &Output) -> io::Result<&str> {
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(io::Error::other("could not inspect child process state"));
    }
    std::str::from_utf8(&output.stdout).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn process_row(line: &str) -> io::Result<(i32, i32, bool)> {
    let mut fields = line.split_ascii_whitespace();
    let invalid = io::ErrorKind::InvalidData;
    let pid = fields
        .next()
        .and_then(|id| id.parse().ok())
        .ok_or(invalid)?;
    let group = fields
        .next()
        .and_then(|id| id.parse().ok())
        .ok_or(invalid)?;
    let state = fields.next().ok_or(invalid)?;
    if fields.next().is_some() || pid <= 0 || group <= 0 {
        return Err(invalid.into());
    }
    Ok((pid, group, !state.starts_with('Z')))
}

fn group_live(rows: &str, leader: i32) -> io::Result<bool> {
    let (seen, live) = rows
        .lines()
        .try_fold((false, false), |(seen, live), line| {
            let (pid, group, running) = process_row(line)?;
            if group != leader {
                return Err(io::Error::from(io::ErrorKind::InvalidData));
            }
            Ok((seen || pid == leader, live || running))
        })?;
    seen.then_some(live)
        .ok_or_else(|| io::Error::other("child group leader not observed"))
}

pub(crate) fn has_live_members(leader: Pid) -> io::Result<bool> {
    let id = leader.as_raw_nonzero().get();
    group_live(process_rows(&observe("-g", id)?)?, id)
}

#[cfg(all(test, feature = "runtime"))]
pub(crate) fn process_stopped(pid: i32) -> io::Result<bool> {
    let output = observe("-p", pid)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() && output.stderr.is_empty() {
        return Ok(true);
    }
    let (found, _, live) = process_row(process_rows(&output)?)?;
    if found != pid {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(!live)
}

#[test]
fn inspection_requires_the_owned_group_and_distinguishes_zombies() {
    assert!(matches!(group_live("42 42 Z\n43 42 Z+\n", 42), Ok(false)));
    assert!(matches!(group_live("42 42 Z\n43 42 S+\n", 42), Ok(true)));
    for rows in ["", "42 42", "43 42 S", "42 42 Z\n43 80 S"] {
        assert!(group_live(rows, 42).is_err());
    }
}
