use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, mkdirat, openat, statat};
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

fn main() -> ExitCode {
    if let Err(error) = prepare(REVISION, TREE) {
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

fn git(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .arg("--no-replace-objects")
        .args(args)
        .output()?;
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

    let listing = git(&["ls-tree", "-rz", tree]).map_err(|error| {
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

fn blob(oid: &str) -> Result<Vec<u8>> {
    let data = git(&["cat-file", "blob", oid])?;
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

fn input(root: &OwnedFd, path: &str, oid: &str, revision: &str) -> Result<Option<Vec<u8>>> {
    let data = blob(oid)?;
    if let Some((digest, size)) = lfs_pointer(&data)? {
        let (value, missing) = match read_local(root, path, size)? {
            Some(existing) => (existing, false),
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
        None => Ok(Some(data)),
    }
}

fn prepare(revision: &str, tree: &str) -> Result<()> {
    let root = rustix::fs::open(".", DIR_FLAGS, Mode::empty())?;
    let entries = reviewed_entries(tree, revision, &root)?;
    let mut pending = Vec::new();
    for (path, oid) in entries {
        let candidate = input(&root, &path, &oid, revision)
            .map_err(|error| invalid(format!("{path}: {error}")))?;
        if let Some(data) = candidate {
            pending.push((path, data));
        }
    }
    let count = pending.len();
    for (path, data) in pending {
        let (dir, name) =
            open_parent(&root, &path, true)?.ok_or_else(|| invalid("Missing parent"))?;
        let flags =
            OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
        let mode = Mode::RUSR | Mode::WUSR | Mode::RGRP | Mode::ROTH;
        File::from(openat(&dir, name, flags, mode)?).write_all(&data)?;
    }
    writeln!(
        io::stdout().lock(),
        "Verified catalog tree {tree}, restored {count} files"
    )?;
    Ok(())
}
