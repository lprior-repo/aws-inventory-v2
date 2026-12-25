//! Publication on Windows. The approved parent is held open without delete
//! sharing, which pins it and every ancestor, so paths under it stay bound to
//! the approved directory. Files are created owner-only. There is no directory
//! fsync; renames are written through instead.

use super::{
    Clobber, DeliveryError, FileIdentity, PathError, PublishedReport, staging_name,
};
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Junctions and other reparse points redirect like symbolic links.
fn is_link(metadata: &fs::Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn pin_directory(path: &Path) -> Result<File, PathError> {
    let directory = inventory_windows::open_pinned(path)?;
    let metadata = directory.metadata()?;
    if is_link(&metadata) {
        return Err(PathError::SymlinkComponent);
    }
    if !metadata.is_dir() {
        return Err(PathError::NonDirectoryParent);
    }
    Ok(directory)
}

/// `root` is canonical. Returns the pinned parent of `requested`, its path and
/// the file name.
pub(super) fn open_requested_parent(
    root: &Path,
    requested: &str,
) -> Result<(File, PathBuf, String), PathError> {
    let mut parent = root.to_path_buf();
    let mut components = requested.split(['/', '\\']).peekable();
    while let Some(component) = components.next() {
        let path = parent.join(component);
        if components.peek().is_some() {
            let metadata = fs::symlink_metadata(&path)?;
            if is_link(&metadata) {
                return Err(PathError::SymlinkComponent);
            }
            if !metadata.is_dir() {
                return Err(PathError::NonDirectoryParent);
            }
            parent = path;
            continue;
        }
        let directory = pin_directory(&parent)?;
        // A component swapped for a link before the pin resolves elsewhere.
        if fs::canonicalize(&parent)? != parent {
            return Err(PathError::ApprovedParentChanged);
        }
        match fs::symlink_metadata(&path) {
            Ok(metadata) if is_link(&metadata) => return Err(PathError::SymlinkComponent),
            Ok(metadata) if !metadata.is_file() => return Err(PathError::NonFileTarget),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        return Ok((directory, parent, component.to_owned()));
    }
    Err(PathError::InvalidComponent)
}

pub(super) fn file_identity(file: &File) -> Result<FileIdentity, DeliveryError> {
    let id = inventory_windows::file_id(file).map_err(DeliveryError::Io)?;
    Ok(FileIdentity {
        device: id.volume,
        inode: id.index,
    })
}

/// The identity of the entry at `path` itself, which must be of the expected type.
fn entry_identity(path: &Path, directory: bool) -> Result<FileIdentity, DeliveryError> {
    let entry =
        inventory_windows::open_entry(path).map_err(DeliveryError::PublicationIndeterminate)?;
    let metadata = entry
        .metadata()
        .map_err(DeliveryError::PublicationIndeterminate)?;
    if is_link(&metadata) || metadata.is_dir() != directory {
        return Err(DeliveryError::Path(PathError::NonFileTarget));
    }
    file_identity(&entry)
}

fn confirm(path: &Path, directory: bool, staged: FileIdentity) -> Result<(), DeliveryError> {
    let published = entry_identity(path, directory).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report target could not be confirmed",
        ))
    })?;
    if published != staged {
        return Err(DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report target no longer has the staged file identity",
        )));
    }
    Ok(())
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<File> {
    let user = inventory_windows::current_user_sid()?;
    let owner = inventory_windows::OwnerOnly::new(&user)?;
    let mut file = inventory_windows::create_owner_only_file(path, &owner)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(file)
}

fn rename_new(from: &Path, to: &Path) -> Result<(), DeliveryError> {
    inventory_windows::rename_new(from, to).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            DeliveryError::TargetExists
        } else {
            DeliveryError::Io(error)
        }
    })
}

pub(super) fn publish_handle_relative(
    parent_path: &Path,
    _parent: &File,
    target: &str,
    bytes: &[u8],
    clobber: Clobber,
) -> Result<FileIdentity, DeliveryError> {
    let staged = parent_path.join(staging_name("tmp")?);
    let target = parent_path.join(target);
    let published = (|| {
        let identity = {
            let file = write_private(&staged, bytes).map_err(DeliveryError::Io)?;
            file_identity(&file)?
        };
        match clobber {
            Clobber::Never => rename_new(&staged, &target)?,
            Clobber::Replace => {
                match fs::symlink_metadata(&target) {
                    Ok(metadata) if is_link(&metadata) || !metadata.is_file() => {
                        return Err(DeliveryError::Path(PathError::NonFileTarget));
                    }
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(DeliveryError::Io(error)),
                }
                fs::rename(&staged, &target).map_err(DeliveryError::Io)?;
            }
        }
        Ok(identity)
    })();
    match published {
        Ok(identity) => {
            confirm(&target, false, identity)?;
            Ok(identity)
        }
        Err(error) => match fs::remove_file(&staged) {
            Ok(()) => Err(error),
            Err(cleanup) if cleanup.kind() == io::ErrorKind::NotFound => Err(error),
            Err(cleanup) => Err(DeliveryError::Io(io::Error::other(format!(
                "{error}; report staging cleanup failed: {cleanup}"
            )))),
        },
    }
}

pub(super) fn open_published_file(
    parent_path: &Path,
    target: &str,
    expected: FileIdentity,
) -> Result<File, DeliveryError> {
    let file = inventory_windows::open_entry(&parent_path.join(target))
        .map_err(DeliveryError::PublicationIndeterminate)?;
    if file_identity(&file)? != expected {
        return Err(DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report was replaced before it could be opened",
        )));
    }
    Ok(file)
}

pub(super) fn publish_bundle(
    root: &Path,
    dir_name: &str,
    names: &[&str],
    files: &[&[u8]],
    byte_len: usize,
) -> Result<PublishedReport, DeliveryError> {
    let parent = pin_directory(root)?;
    let target = root.join(dir_name);
    match fs::symlink_metadata(&target) {
        Ok(_) => return Err(DeliveryError::TargetExists),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(DeliveryError::Io(error)),
    }
    let staged = root.join(staging_name("dir")?);
    fs::create_dir(&staged).map_err(DeliveryError::Io)?;
    let published = (|| {
        for (name, bytes) in names.iter().zip(files) {
            write_private(&staged.join(name), bytes).map_err(DeliveryError::Io)?;
        }
        // Closed again before the rename, which an open pinned handle refuses.
        let identity = entry_identity(&staged, true)?;
        rename_new(&staged, &target)?;
        Ok(identity)
    })();
    let identity = match published {
        Ok(identity) => identity,
        Err(error) => {
            return Err(match fs::remove_dir_all(&staged) {
                Ok(()) => error,
                Err(cleanup) if cleanup.kind() == io::ErrorKind::NotFound => error,
                Err(cleanup) => DeliveryError::Io(io::Error::other(format!(
                    "{error}; report staging cleanup failed: {cleanup}"
                ))),
            });
        }
    };
    confirm(&target, true, identity)?;
    let parent_identity = file_identity(&parent).map_err(|_| {
        DeliveryError::PublicationIndeterminate(io::Error::other(
            "published report parent identity could not be confirmed",
        ))
    })?;
    Ok(PublishedReport {
        file_name: dir_name.to_owned(),
        parent,
        parent_path: root.to_path_buf(),
        parent_identity,
        file_identity: identity,
        byte_len,
    })
}
