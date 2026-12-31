use std::error::Error;
use std::fs::File;
use std::io::{self, Read as _};

use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, linkat, mkdirat, openat, statat, unlinkat};
use rustix::io::Errno;

use super::{Result, invalid};

pub(super) type Root = OwnedFd;

const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

pub(super) fn open_root(path: &std::path::Path) -> Result<Root> {
    Ok(rustix::fs::open(path, DIR_FLAGS, Mode::empty())?)
}

pub(super) fn open_parent<'a>(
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

pub(super) fn reject_symlink(root: &OwnedFd, path: &str) -> Result<()> {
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

pub(super) fn read_local(root: &OwnedFd, path: &str, limit: u64) -> Result<Option<Vec<u8>>> {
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

pub(super) fn install_input(
    dir: &OwnedFd,
    name: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut retries = 16_usize;
    let staged = loop {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            ".catalog-input-{}-{nonce}-{sequence}.tmp",
            std::process::id()
        );
        match mkdirat(dir, name.as_str(), Mode::RWXU) {
            Ok(()) => break name,
            Err(Errno::EXIST) if retries > 0 => retries = retries.saturating_sub(1),
            Err(error) => return Err(error.into()),
        }
    };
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
