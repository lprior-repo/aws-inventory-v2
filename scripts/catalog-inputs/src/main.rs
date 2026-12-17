use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, linkat, mkdirat, openat, statat, unlinkat};
use rustix::io::Errno;
use sha1::Sha1;
use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const REVISION: &str = "fabcbd702dad135aace124ae477add0685afc99e";
const TREE: &str = "6277fb72dfe8544e3f9135ee0fdf788b2af48f17";
const MANIFEST: &str = "crates/catalog-tool/src/catalog_inputs.txt";
const INPUT_COUNT: usize = 24;
const GENERATED_REPORT: &str = "catalog/aws-relations.report";
const LFS_PREFIX: &str = "version https://git-lfs.github.com/spec/v1";
const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Prepare,
    Check,
}

fn operation(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Operation> {
    match (args.next(), args.next()) {
        (None, None) => Ok(Operation::Prepare),
        (Some(flag), None) if flag == "--check-inputs" => Ok(Operation::Check),
        _ => Err(invalid("Usage: prepare-catalog-inputs [--check-inputs]")),
    }
}

fn main() -> ExitCode {
    let result = operation(std::env::args_os().skip(1)).and_then(|op| prepare(REVISION, TREE, op));
    if let Err(error) = result {
        if let Err(print_error) = writeln!(io::stderr().lock(), "prepare-catalog-inputs: {error}") {
            drop(print_error);
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn invalid(message: impl Into<String>) -> Box<dyn Error> {
    io::Error::new(io::ErrorKind::InvalidData, message.into()).into()
}

fn git_command(args: &[&str], op: Operation) -> Command {
    let mut git = Command::new("git");
    git.arg("--no-replace-objects");
    if op == Operation::Check {
        git.arg("--no-lazy-fetch").env("GIT_TERMINAL_PROMPT", "0");
    }
    git.args(args);
    git
}

fn git(args: &[&str], op: Operation) -> Result<Vec<u8>> {
    let output = git_command(args, op).output()?;
    if !output.status.success() {
        return Err(invalid(String::from_utf8_lossy(&output.stderr)));
    }
    Ok(output.stdout)
}

fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !Path::new(path).is_absolute()
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..") && part.bytes().all(|byte| !byte.is_ascii_control())
        })
}

fn is_lower_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn hex(bytes: &[u8]) -> Result<String> {
    bytes.iter().try_fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}")?;
        Ok(out)
    })
}

fn reviewed_entries(
    tree: &str,
    revision: &str,
    root: &OwnedFd,
    op: Operation,
) -> Result<BTreeMap<String, String>> {
    let source =
        read_local(root, MANIFEST, 8192)?.ok_or_else(|| invalid("Missing input manifest"))?;
    let manifest = std::str::from_utf8(&source)?;
    let paths = manifest.lines().collect::<BTreeSet<_>>();
    if manifest.lines().count() != INPUT_COUNT
        || paths.len() != INPUT_COUNT
        || paths.iter().any(|path| {
            !safe_path(path) || !path.starts_with("catalog/") || *path == GENERATED_REPORT
        })
    {
        return Err(invalid(
            "Catalog input manifest must contain exactly 24 unique source paths",
        ));
    }

    if op == Operation::Check {
        git(&["--version"], op).map_err(|error| {
            invalid(format!(
                "--check-inputs requires Git with --no-lazy-fetch support (upstream 2.45 or newer): {error}"
            ))
        })?;
    }
    let listing = git(&["ls-tree", "-rz", tree], op).map_err(|error| {
        invalid(format!(
            "Missing reviewed sources. Run git fetch --no-tags origin {revision}: {error}"
        ))
    })?;
    let listing = std::str::from_utf8(&listing)?;
    let mut entries = BTreeMap::new();
    let mut report_seen = false;
    for record in listing
        .strip_suffix('\0')
        .ok_or_else(|| invalid("Missing reviewed tree entries"))?
        .split('\0')
    {
        let (header, name) = record
            .split_once('\t')
            .ok_or_else(|| invalid("Malformed tree entry"))?;
        let oid = header.strip_prefix("100644 blob ");
        let path = format!("catalog/{name}");
        let Some(oid) = oid.filter(|oid| is_lower_hex(oid, 40) && safe_path(name)) else {
            return Err(invalid(format!("Unexpected catalog entry {name}")));
        };
        if path == GENERATED_REPORT {
            if report_seen {
                return Err(invalid("Duplicate generated catalog report"));
            }
            report_seen = true;
            reject_symlink(root, &path)?;
            continue;
        }
        if !paths.contains(path.as_str()) || entries.insert(path, oid.to_owned()).is_some() {
            return Err(invalid(format!(
                "Unlisted or duplicate reviewed source {name}"
            )));
        }
    }
    if !report_seen || entries.len() != INPUT_COUNT {
        return Err(invalid(
            "Reviewed tree is missing one or more manifest paths or its generated report",
        ));
    }
    Ok(entries)
}

fn open_parent<'a>(
    root: &OwnedFd,
    path: &'a str,
    create: bool,
) -> Result<Option<(OwnedFd, &'a str)>> {
    let mut dir = openat(root, ".", DIR_FLAGS, Mode::empty())?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return Ok(Some((dir, part)));
        }
        dir = match openat(&dir, part, DIR_FLAGS, Mode::empty()) {
            Ok(next) => next,
            Err(Errno::NOENT) if create => {
                match mkdirat(
                    &dir,
                    part,
                    Mode::RWXU | Mode::RGRP | Mode::XGRP | Mode::ROTH | Mode::XOTH,
                ) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(error) => return Err(error.into()),
                }
                openat(&dir, part, DIR_FLAGS, Mode::empty())?
            }
            Err(Errno::NOENT) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
    }
    Err(invalid("Missing catalog filename"))
}

fn reject_symlink(root: &OwnedFd, path: &str) -> Result<()> {
    let Some((dir, name)) = open_parent(root, path, false)? else {
        return Ok(());
    };
    match statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink => {
            Err(invalid(format!("Refusing symlink at {path}")))
        }
        Ok(_) | Err(Errno::NOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn read_local(root: &OwnedFd, path: &str, limit: u64) -> Result<Option<Vec<u8>>> {
    let Some((dir, name)) = open_parent(root, path, false)? else {
        return Ok(None);
    };
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let file = match openat(&dir, name, flags, Mode::empty()) {
        Ok(fd) => File::from(fd),
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !file.metadata()?.is_file() {
        return Err(invalid(format!("Refusing non-regular file {path}")));
    }
    let mut data = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut data)?;
    if u64::try_from(data.len())? > limit {
        return Err(invalid(format!("Oversized local source {path}")));
    }
    Ok(Some(data))
}

fn blob(oid: &str, op: Operation) -> Result<Vec<u8>> {
    let data = git(&["cat-file", "blob", oid], op)?;
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", data.len()));
    hash.update(&data);
    if hex(&hash.finalize())? != oid {
        return Err(invalid(format!("Invalid Git object {oid}")));
    }
    Ok(data)
}

fn lfs_pointer(data: &[u8]) -> Result<Option<(&str, u64)>> {
    if !data.starts_with(b"version https://git-lfs.github.com/spec/v1\n") {
        return Ok(None);
    }
    let mut lines = std::str::from_utf8(data)?.lines();
    let (Some(LFS_PREFIX), Some(oid), Some(size), None) =
        (lines.next(), lines.next(), lines.next(), lines.next())
    else {
        return Err(invalid("Malformed reviewed LFS pointer"));
    };
    let digest = oid
        .strip_prefix("oid sha256:")
        .filter(|value| is_lower_hex(value, 64));
    let size = size
        .strip_prefix("size ")
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()));
    match (digest, size) {
        (Some(digest), Some(size)) => Ok(Some((digest, size.parse()?))),
        _ => Err(invalid("Malformed reviewed LFS pointer")),
    }
}

fn smudge(path: &str, data: &[u8], limit: u64) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .args(["lfs", "smudge", path])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut raw = Vec::new();
    let transfer = (|| -> Result<()> {
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| invalid("Missing LFS input pipe"))?;
        input.write_all(data)?;
        drop(input);
        let output = child
            .stdout
            .take()
            .ok_or_else(|| invalid("Missing LFS output pipe"))?;
        output.take(limit.saturating_add(1)).read_to_end(&mut raw)?;
        if u64::try_from(raw.len())? > limit {
            return Err(invalid(format!(
                "LFS output exceeded reviewed size for {path}"
            )));
        }
        Ok(())
    })();
    if let Err(error) = transfer {
        if child.try_wait()?.is_none() {
            child.kill()?;
            child.wait()?;
        }
        return Err(error);
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(invalid(format!("Git LFS could not restore {path}")));
    }
    Ok(raw)
}

fn missing_local(path: &str) -> Box<dyn Error> {
    invalid(format!(
        "Missing local input at {path}. Run moon run :catalog-bootstrap"
    ))
}

fn input(
    root: &OwnedFd,
    path: &str,
    data: Vec<u8>,
    revision: &str,
    op: Operation,
) -> Result<Option<Vec<u8>>> {
    if let Some((digest, size)) = lfs_pointer(&data)? {
        let (value, missing) = match read_local(root, path, size)? {
            Some(existing) => (existing, false),
            None if op == Operation::Check => return Err(missing_local(path)),
            None => (smudge(path, &data, size)?, true),
        };
        if u64::try_from(value.len())? != size || hex(&Sha256::digest(&value))? != digest {
            return Err(invalid(format!(
                "Missing or modified LFS input at {path}. Verify git lfs fetch origin {revision}"
            )));
        }
        return Ok(missing.then_some(value));
    }
    match read_local(root, path, u64::try_from(data.len())?)? {
        Some(existing) if existing == data => Ok(None),
        Some(_) => Err(invalid(format!(
            "Local source differs from reviewed input at {path}"
        ))),
        None if op == Operation::Check => Err(missing_local(path)),
        None => Ok(Some(data)),
    }
}

fn install_input(
    dir: &OwnedFd,
    name: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let staged = format!(".catalog-input-{}-{nonce}.tmp", std::process::id());
    mkdirat(dir, staged.as_str(), Mode::RWXU)?;
    let install = openat(dir, staged.as_str(), DIR_FLAGS, Mode::empty())
        .map_err(Box::<dyn Error>::from)
        .and_then(|staging| write_staged_input(&staging, dir, name, write));
    let cleanup = unlinkat(dir, staged.as_str(), AtFlags::REMOVEDIR);
    finish_install(install, cleanup)
}

fn write_staged_input(
    staging: &OwnedFd,
    destination: &OwnedFd,
    name: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    const PAYLOAD: &str = "input";
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
    let mode = Mode::RUSR | Mode::WUSR | Mode::RGRP | Mode::ROTH;
    let mut file = File::from(openat(staging, PAYLOAD, flags, mode)?);
    let install = (|| -> Result<()> {
        write(&mut file)?;
        file.sync_all()?;
        linkat(staging, PAYLOAD, destination, name, AtFlags::empty())?;
        Ok(())
    })();
    finish_install(install, unlinkat(staging, PAYLOAD, AtFlags::empty()))
}

fn finish_install(install: Result<()>, cleanup: std::result::Result<(), Errno>) -> Result<()> {
    match (install, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(cause), Ok(())) => Err(cause),
        (Ok(()), Err(cleanup)) => Err(cleanup.into()),
        (Err(cause), Err(cleanup)) => Err(invalid(format!(
            "{cause}; could not remove catalog staging entry: {cleanup}"
        ))),
    }
}

fn prepare(revision: &str, tree: &str, op: Operation) -> Result<()> {
    let root = rustix::fs::open(".", DIR_FLAGS, Mode::empty())?;
    let entries = reviewed_entries(tree, revision, &root, op)?;
    let mut pending = Vec::new();
    for (path, oid) in entries {
        let candidate = blob(&oid, op)
            .and_then(|data| input(&root, &path, data, revision, op))
            .map_err(|error| invalid(format!("{path}: {error}")))?;
        if let Some(data) = candidate {
            pending.push((path, data));
        }
    }
    if op == Operation::Check {
        writeln!(
            io::stdout().lock(),
            "Verified local inputs for catalog tree {tree}"
        )?;
        return Ok(());
    }
    let count = pending.len();
    for (path, data) in pending {
        let (dir, name) =
            open_parent(&root, &path, true)?.ok_or_else(|| invalid("Missing parent"))?;
        install_input(&dir, name, |file| file.write_all(&data))?;
    }
    writeln!(
        io::stdout().lock(),
        "Verified catalog tree {tree}, restored {count} files"
    )?;
    Ok(())
}

#[cfg(test)]
mod local_check_tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Result<Self> {
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let path = std::env::temp_dir()
                .join(format!("catalog-read-check-{}-{now}", std::process::id()));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn failed_catalog_write_never_installs_partial_input() -> Result<()> {
        let work = Fixture::new()?;
        let root = rustix::fs::open(&work.0, DIR_FLAGS, Mode::empty())?;
        let result = install_input(&root, "input", |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("injected write failure"))
        });
        assert!(result.is_err());
        assert!(read_local(&root, "input", 32)?.is_none());
        assert_eq!(fs::read_dir(&work.0)?.count(), 0);
        install_input(&root, "input", |file| file.write_all(b"complete"))?;
        assert!(install_input(&root, "input", |file| file.write_all(b"replacement")).is_err());
        assert_eq!(fs::read(work.0.join("input"))?, b"complete");
        assert_eq!(fs::read_dir(&work.0)?.count(), 1);
        Ok(())
    }

    #[test]
    fn concurrent_catalog_publication_has_one_complete_winner() -> Result<()> {
        let work = Fixture::new()?;
        let root = rustix::fs::open(&work.0, DIR_FLAGS, Mode::empty())?;
        let barrier = std::sync::Barrier::new(2);
        let first = b"complete first";
        let second = b"complete second";
        let (one, two) = std::thread::scope(|scope| {
            let one = scope.spawn(|| {
                barrier.wait();
                install_input(&root, "input", |file| file.write_all(first)).is_ok()
            });
            let two = scope.spawn(|| {
                barrier.wait();
                install_input(&root, "input", |file| file.write_all(second)).is_ok()
            });
            (one.join().ok(), two.join().ok())
        });
        let expected: &[u8] = match (one, two) {
            (Some(true), Some(false)) => first,
            (Some(false), Some(true)) => second,
            _ => return Err(invalid("Expected exactly one publisher")),
        };
        assert_eq!(fs::read(work.0.join("input"))?, expected);
        assert_eq!(fs::read_dir(&work.0)?.count(), 1);
        Ok(())
    }

    #[test]
    fn only_check_mode_requires_git_to_parse_the_no_fetch_option() {
        for (op, expected) in [
            (
                Operation::Check,
                [
                    "--no-replace-objects",
                    "--no-lazy-fetch",
                    "cat-file",
                    "blob",
                ]
                .as_slice(),
            ),
            (
                Operation::Prepare,
                ["--no-replace-objects", "cat-file", "blob"].as_slice(),
            ),
        ] {
            let command = git_command(&["cat-file", "blob"], op);
            assert!(command.get_args().eq(expected.iter().copied()));
        }
    }

    #[test]
    fn check_accepts_exact_local_plain_and_lfs_inputs() -> Result<()> {
        let work = Fixture::new()?;
        let root = rustix::fs::open(&work.0, DIR_FLAGS, Mode::empty())?;
        let bytes = b"catalog input";
        fs::write(work.0.join("plain"), bytes)?;
        fs::write(work.0.join("hydrated"), bytes)?;
        let pointer = format!(
            "{LFS_PREFIX}\noid sha256:{}\nsize {}\n",
            hex(&Sha256::digest(bytes))?,
            bytes.len()
        );
        assert!(input(&root, "plain", bytes.to_vec(), REVISION, Operation::Check)?.is_none());
        assert!(
            input(
                &root,
                "hydrated",
                pointer.into_bytes(),
                REVISION,
                Operation::Check
            )?
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn missing_inputs_are_not_restored_and_symlinks_are_not_followed() -> Result<()> {
        let work = Fixture::new()?;
        let root = rustix::fs::open(&work.0, DIR_FLAGS, Mode::empty())?;
        let pointer = format!("{LFS_PREFIX}\noid sha256:{}\nsize 1\n", "0".repeat(64));
        for (path, data) in [("plain", vec![0]), ("lfs", pointer.into_bytes())] {
            let err = input(&root, path, data, REVISION, Operation::Check)
                .err()
                .ok_or_else(|| invalid("missing input passed"))?;
            assert!(err.to_string().contains("moon run :catalog-bootstrap"));
            assert!(!work.0.join(path).exists());
        }
        fs::write(work.0.join("target"), b"x")?;
        symlink("target", work.0.join("link"))?;
        assert!(input(&root, "link", b"x".to_vec(), REVISION, Operation::Check).is_err());
        assert_eq!(fs::read(work.0.join("target"))?, b"x");
        assert!(work.0.join("link").is_symlink());
        Ok(())
    }
}
