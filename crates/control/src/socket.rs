use std::{
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio::net::{UnixListener, UnixStream};

use crate::{Error, Result};

pub(super) struct SocketGuard {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl Drop for SocketGuard {
    fn drop(&mut self) {
        if let Ok(metadata) = std::fs::symlink_metadata(&self.path)
            && metadata.file_type().is_socket()
            && metadata.dev() == self.device
            && metadata.ino() == self.inode
            && let Err(error) = std::fs::remove_file(&self.path)
        {
            tracing::warn!(%error,"removing owned control socket failed");
        }
    }
}

/// Requires a private pre-existing directory; never changes a user's directory
/// permissions. Only a same-owner, refused, unchanged stale socket is removed.
pub(super) async fn bind(path: &Path) -> Result<(UnixListener, SocketGuard, u32)> {
    if path.as_os_str().len() > 100 {
        return Err(Error::Invalid("Unix socket path exceeds 100 bytes"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or(Error::Invalid("socket parent"))?;
    let parent_meta = std::fs::symlink_metadata(parent)?;
    if !parent_meta.is_dir() || parent_meta.permissions().mode() & 0o077 != 0 {
        return Err(Error::Invalid(
            "socket directory must be a private directory (mode 0700)",
        ));
    }
    require_socket_directory_owner(parent_meta.uid(), rustix::process::geteuid().as_raw())?;
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => remove_stale(path, &metadata, parent_meta.uid()).await?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let listener = UnixListener::bind(path)?;
    let metadata = std::fs::symlink_metadata(path)?;
    let guard = SocketGuard {
        path: path.to_owned(),
        device: metadata.dev(),
        inode: metadata.ino(),
    };
    if metadata.uid() != parent_meta.uid() {
        return Err(Error::Invalid("socket directory owner"));
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok((listener, guard, metadata.uid()))
}

fn require_socket_directory_owner(owner: u32, effective_uid: u32) -> Result<()> {
    if owner != effective_uid {
        return Err(Error::Invalid("socket directory owner"));
    }
    Ok(())
}

async fn remove_stale(path: &Path, metadata: &std::fs::Metadata, uid: u32) -> Result<()> {
    if !metadata.file_type().is_socket() || metadata.uid() != uid {
        return Err(Error::Invalid("existing path is not an owned socket"));
    }
    let result =
        tokio::time::timeout(std::time::Duration::from_secs(1), UnixStream::connect(path)).await;
    match result {
        Ok(Err(error)) if error.kind() == std::io::ErrorKind::ConnectionRefused => {}
        _ => return Err(Error::Busy),
    }
    let current = std::fs::symlink_metadata(path)?;
    if current.dev() != metadata.dev()
        || current.ino() != metadata.ino()
        || !current.file_type().is_socket()
    {
        return Err(Error::Invalid("socket changed while checking it"));
    }
    std::fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Error, require_socket_directory_owner};

    #[test]
    fn private_directory_must_belong_to_the_effective_uid() {
        assert!(require_socket_directory_owner(1_000, 1_000).is_ok());
        assert!(matches!(
            require_socket_directory_owner(1_000, 1_001),
            Err(Error::Invalid("socket directory owner"))
        ));
    }
}
