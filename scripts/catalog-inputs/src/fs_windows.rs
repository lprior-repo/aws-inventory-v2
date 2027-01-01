use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use super::{Result, invalid};

use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Root {
    path: PathBuf,
    handles: Vec<Arc<File>>,
}

const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const REPARSE_POINT: u32 = 0x400;

pub(super) fn open_root(path: &Path) -> Result<Root> {
    let pinned = require_directory(path)?;
    Ok(Root {
        path: path.canonicalize()?,
        handles: vec![pinned],
    })
}

fn require_directory(path: &Path) -> Result<Arc<File>> {
    let handle = File::options()
        .access_mode(0x80)
        .share_mode(1)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
        .open(path)?;
    let meta = handle.metadata()?;
    if !meta.is_dir() || meta.file_attributes() & REPARSE_POINT != 0 {
        return Err(invalid(format!("Refusing directory {}", path.display())));
    }
    Ok(Arc::new(handle))
}

pub(super) fn open_parent<'a>(
    root: &Root,
    path: &'a str,
    create: bool,
) -> Result<Option<(Root, &'a str)>> {
    let mut dir = root.clone();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return Ok(Some((dir, part)));
        }
        dir.path.push(part);
        match require_directory(&dir.path) {
            Ok(handle) => dir.handles.push(handle),
            Err(error) if is_not_found(error.as_ref()) && create => {
                match fs::create_dir(&dir.path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error.into()),
                }
                dir.handles.push(require_directory(&dir.path)?);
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
    match fs::symlink_metadata(dir.path.join(name)) {
        Ok(metadata) if metadata.file_attributes() & REPARSE_POINT != 0 => {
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
    let target = dir.path.join(name);
    let file = match File::options()
        .read(true)
        .share_mode(1)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(&target)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & REPARSE_POINT != 0 {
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
    dir: &Root,
    name: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let thread = std::thread::current().id();
    let staged = dir.path.join(format!(
        ".catalog-input-{}-{thread:?}-{nonce}.tmp",
        std::process::id()
    ));
    let mut file = File::options()
        .create_new(true)
        .write(true)
        .share_mode(3)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(&staged)?;
    let install = (|| -> Result<()> {
        write(&mut file)?;
        file.sync_all()?;
        fs::hard_link(&staged, dir.path.join(name))?;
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
