//! Windows has no `openat`, so each path component is checked for reparse points
//! before use. Publication still goes through a no-clobber hard link.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use super::{Result, invalid};

pub(super) type Root = PathBuf;

pub(super) fn open_root(path: &Path) -> Result<Root> {
    require_directory(path)?;
    Ok(path.to_path_buf())
}

fn require_directory(path: &Path) -> Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        Ok(())
    } else {
        Err(invalid(format!(
            "Refusing non-directory {}",
            path.display()
        )))
    }
}

pub(super) fn open_parent<'a>(
    root: &Root,
    path: &'a str,
    create: bool,
) -> Result<Option<(PathBuf, &'a str)>> {
    let mut dir = root.clone();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return Ok(Some((dir, part)));
        }
        dir.push(part);
        match require_directory(&dir) {
            Ok(()) => {}
            Err(error) if is_not_found(error.as_ref()) && create => {
                match fs::create_dir(&dir) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error.into()),
                }
                require_directory(&dir)?;
            }
            Err(error) if is_not_found(error.as_ref()) => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    Err(invalid("Missing catalog filename"))
}

fn is_not_found(error: &(dyn std::error::Error + 'static)) -> bool {
    error
        .downcast_ref::<io::Error>()
        .is_some_and(|error| error.kind() == io::ErrorKind::NotFound)
}

pub(super) fn reject_symlink(root: &Root, path: &str) -> Result<()> {
    let Some((dir, name)) = open_parent(root, path, false)? else {
        return Ok(());
    };
    match fs::symlink_metadata(dir.join(name)) {
        Ok(metadata) if metadata.is_symlink() => {
            Err(invalid(format!("Refusing symlink at {path}")))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn read_local(root: &Root, path: &str, limit: u64) -> Result<Option<Vec<u8>>> {
    let Some((dir, name)) = open_parent(root, path, false)? else {
        return Ok(None);
    };
    let target = dir.join(name);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Err(invalid(format!("Refusing non-regular file {path}"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let mut data = Vec::new();
    File::open(&target)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)?;
    if u64::try_from(data.len())? > limit {
        return Err(invalid(format!("Oversized local source {path}")));
    }
    Ok(Some(data))
}

pub(super) fn install_input(
    dir: &Path,
    name: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let thread = std::thread::current().id();
    let staged = dir.join(format!(
        ".catalog-input-{}-{thread:?}-{nonce}.tmp",
        std::process::id()
    ));
    let mut file = File::create_new(&staged)?;
    let install = (|| -> Result<()> {
        write(&mut file)?;
        file.sync_all()?;
        fs::hard_link(&staged, dir.join(name))?;
        Ok(())
    })();
    drop(file);
    match (install, fs::remove_file(&staged)) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(cause), Ok(())) => Err(cause),
        (Ok(()), Err(cleanup)) => Err(cleanup.into()),
        (Err(cause), Err(cleanup)) => Err(invalid(format!(
            "{cause}; could not remove catalog staging entry: {cleanup}"
        ))),
    }
}
