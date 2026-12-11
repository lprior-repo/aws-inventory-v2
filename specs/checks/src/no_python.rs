//! Fail the migration gate on tracked Python source and recognized launch hooks.
//! This checks staged/committed content only. Stage release edits before running.
#![forbid(unsafe_code)]
use std::{
    error::Error,
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const SHEBANG_BYTES: u64 = 512;

fn python_source(path: &str) -> bool {
    [".py", ".pyw", ".ipynb"]
        .iter()
        .any(|suffix| path.ends_with(suffix))
}

fn python_bin(word: &str) -> bool {
    word.strip_prefix("python")
        .is_some_and(|version| version.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

fn launch_token(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/')))
        .map(basename)
        .any(|word| python_source(word) || python_bin(word))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Interpreter {
    Python,
    Shell,
    Other,
}

fn interpreter(first: &[u8]) -> Result<Interpreter> {
    if !first.starts_with(b"#!") {
        return Ok(Interpreter::Other);
    }
    if !first.ends_with(b"\n") && u64::try_from(first.len())? == SHEBANG_BYTES {
        return Err("executable shebang exceeds inspection limit".into());
    }
    let text = std::str::from_utf8(first)?;
    let mut parts = text[2..].split_ascii_whitespace();
    let Some(word) = parts.next() else {
        return Ok(Interpreter::Other);
    };
    let mut word = basename(word);
    if word == "env" {
        word = parts
            .find(|part| !part.starts_with('-') && !part.contains('='))
            .map_or("", basename);
    }
    Ok(if python_bin(word) {
        Interpreter::Python
    } else if matches!(word, "sh" | "bash" | "dash") {
        Interpreter::Shell
    } else {
        Interpreter::Other
    })
}

fn tracked_path(record: &[u8]) -> Result<(&str, &str, &str)> {
    let entry = std::str::from_utf8(record)?;
    let (metadata, path) = entry
        .split_once('\t')
        .ok_or("missing Git index record path")?;
    let fields: Vec<_> = metadata.split_ascii_whitespace().collect();
    let [mode, object, "0"] = fields.as_slice() else {
        return Err(format!("invalid or conflicted Git index entry: {path}").into());
    };
    if !matches!(object.len(), 40 | 64) || !object.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid staged object ID".into());
    }
    Ok((mode, object, path))
}

fn scan(
    reader: &mut impl BufRead,
    shell_extension: bool,
    mut hook: impl FnMut(usize),
) -> Result<()> {
    let mut first = Vec::new();
    reader.take(SHEBANG_BYTES).read_until(b'\n', &mut first)?;
    let kind = interpreter(&first)?;
    if kind == Interpreter::Python {
        hook(1);
    }
    if !shell_extension && kind != Interpreter::Shell {
        return Ok(());
    }
    if !first.ends_with(b"\n") && u64::try_from(first.len())? == SHEBANG_BYTES {
        reader.read_until(b'\n', &mut first)?;
    }
    let is_hook = |line: &str| {
        let line = line.trim_start();
        !line.starts_with('#') && launch_token(line)
    };
    if kind == Interpreter::Other && is_hook(std::str::from_utf8(&first)?) {
        hook(1);
    }
    for (offset, line) in reader.lines().enumerate() {
        if is_hook(&line?) {
            hook(offset.saturating_add(2));
        }
    }
    Ok(())
}

// Check the staged blob, not its checkout path: Git never follows symlink
// contents here. Stream bytes rather than buffering an entire executable.
fn with_blob(
    object: &str,
    read: impl FnOnce(&mut BufReader<std::process::ChildStdout>) -> Result<()>,
) -> Result<()> {
    let mut child = Command::new("git")
        .args(["cat-file", "blob", object])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let result: Result<()> = (|| {
        let stdout = child.stdout.take().ok_or("missing Git blob stdout")?;
        let mut stream = BufReader::new(stdout);
        read(&mut stream)?;
        // Consume remaining bytes for non-shell executables without parsing or
        // storing them, so Git's success can still be checked independently.
        std::io::copy(&mut stream, &mut std::io::sink())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(format!("cannot read staged blob {object}").into());
    }
    Ok(())
}

fn main() -> Result<()> {
    let files = Command::new("git")
        .args(["ls-files", "--stage", "-z"])
        .output()?;
    if !files.status.success() {
        return Err("git ls-files failed".into());
    }
    let mut tracked = 0_usize;
    let mut hooks = 0_usize;
    let mut tasks = 0_usize;
    let mut moon_seen = false;
    for bytes in files
        .stdout
        .split(|&byte| byte == 0)
        .filter(|p| !p.is_empty())
    {
        let (mode, object, path) = tracked_path(bytes)?;
        if path == "moon.yml" {
            moon_seen = true;
            if !matches!(mode, "100644" | "100755") {
                return Err("moon.yml is not a staged regular file".into());
            }
            with_blob(object, |stream| {
                for (line, entry) in stream.lines().enumerate() {
                    let entry = entry?;
                    let entry = entry.trim_start();
                    if entry.starts_with("command:") && launch_token(entry) {
                        tasks = tasks.saturating_add(1);
                        println!("Python task: moon.yml:{}: {entry}", line.saturating_add(1));
                    }
                }
                Ok(())
            })?;
        } else if python_source(path) {
            tracked = tracked.saturating_add(1);
            println!("Python source: {path}");
        } else if path.ends_with(".sh") || mode == "100755" {
            if !matches!(mode, "100644" | "100755") {
                return Err(format!("refusing nonregular tracked script: {path}").into());
            }
            with_blob(object, |stream| {
                scan(stream, path.ends_with(".sh"), |line| {
                    hooks = hooks.saturating_add(1);
                    println!("Python shell hook: {path}:{line}");
                })
            })?;
        }
    }
    if !moon_seen {
        return Err("moon.yml is missing from the Git index".into());
    }
    println!(
        "Tracked Python files: {tracked}. Python-backed Moon commands: {tasks}. Python shell hooks: {hooks}."
    );
    if tracked != 0 || tasks != 0 || hooks != 0 {
        return Err("AWS Inventory's Python migration is not complete".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_interpreters_without_false_alternatives() {
        for entry in [
            "command: [python3, specs/check.py]",
            "port=$(python -c '...')",
            "./specs/check.pyw",
            "env PYTHONPATH=unused /usr/bin/python2.7 -V",
        ] {
            assert!(launch_token(entry), "{entry}");
        }
        for entry in [
            "command: [cargo, run, --bin, no-python]",
            "cargo run --bin python-free-probe",
            "export PYTHONHOME=/dev/null",
        ] {
            assert!(!launch_token(entry), "{entry}");
        }
    }

    #[test]
    fn extensionless_shebang_and_comments() -> Result<()> {
        let hits = |bytes: &[u8], extension| -> Result<Vec<usize>> {
            let mut hits = Vec::new();
            scan(&mut std::io::Cursor::new(bytes), extension, |line| {
                hits.push(line)
            })?;
            Ok(hits)
        };
        assert_eq!(hits(b"#!/usr/bin/env -S python3.12 -I\n", false)?, [1]);
        assert_eq!(hits(b"#!/usr/bin/python3\n", false)?, [1]);
        assert_eq!(
            hits(
                b"#!/usr/bin/env bash\n # python3 is not called\n/usr/bin/python3 -V\n",
                false
            )?,
            [3]
        );
        assert_eq!(hits(b"python -V\n", true)?, [1]);
        assert_eq!(hits(b"\x7fELF\xffpython3", false)?, []);
        assert_eq!(hits(b"#!/bin/sh\n  # python3\n", false)?, []);
        assert!(hits(&[b"#!".as_slice(), &[b'x'; 510]].concat(), false).is_err());
        Ok(())
    }

    #[test]
    fn preserves_index_modes_and_rejects_unmerged_paths() -> Result<()> {
        assert_eq!(
            tracked_path(b"100755 deadbeefdeadbeefdeadbeefdeadbeefdeadbeef 0\tmy executable")?,
            (
                "100755",
                "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
                "my executable"
            )
        );
        assert!(
            tracked_path(b"100755 deadbeefdeadbeefdeadbeefdeadbeefdeadbeef 1\tunmerged").is_err()
        );
        Ok(())
    }
}
