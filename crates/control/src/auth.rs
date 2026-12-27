use sha2::{Digest, Sha256};
use std::{
    fmt,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};
use subtle::ConstantTimeEq;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{Error, Result};

const MAGIC: &[u8; 8] = b"IWCAUTH1";

/// An opaque local-control secret. Debug never reveals it. It is not accepted
/// in an environment variable or command-line value by the CLI.
#[derive(Clone)]
pub struct AuthToken(Arc<[u8; 32]>);

impl fmt::Debug for AuthToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthToken([REDACTED])")
    }
}

impl AuthToken {
    pub fn generate() -> Self {
        let mut digest = Sha256::new();
        for _ in 0..3 {
            digest.update(uuid::Uuid::new_v4().as_bytes());
        }
        Self(Arc::new(digest.finalize().into()))
    }

    pub fn parse(value: &str) -> Result<Self> {
        let value = value.strip_suffix('\n').unwrap_or(value);
        if value.len() != 64 {
            return Err(Error::Invalid(
                "control token must be 64 lowercase hexadecimal characters",
            ));
        }
        let mut token = [0_u8; 32];
        for (out, [high, low]) in token.iter_mut().zip(value.as_bytes().as_chunks::<2>().0) {
            *out = nibble(*high)?
                .checked_mul(16)
                .and_then(|v| v.checked_add(nibble(*low).ok()?))
                .ok_or(Error::Invalid("control token"))?;
        }
        if bool::from(token.ct_eq(&[0_u8; 32])) {
            return Err(Error::Invalid("zero control token"));
        }
        Ok(Self(Arc::new(token)))
    }

    /// Reads at most 66 bytes; mode and inode checks occur before secret bytes
    /// are read. Same-user processes are within the local control trust boundary.
    #[cfg(unix)]
    pub fn load(path: &Path) -> Result<Self> {
        use std::os::unix::fs::MetadataExt;
        let before = std::fs::symlink_metadata(path)?;
        if !before.is_file() {
            return Err(Error::Invalid("control token must be a regular file"));
        }
        let file = std::fs::File::open(path)?;
        let metadata = file.metadata()?;
        if metadata.dev() != before.dev()
            || metadata.ino() != before.ino()
            || metadata.mode() & 0o077 != 0
            || !metadata.is_file()
        {
            return Err(Error::Invalid(
                "control token must be a private unchanged file",
            ));
        }
        let mut bytes = Vec::new();
        file.take(66).read_to_end(&mut bytes)?;
        Self::parse(
            std::str::from_utf8(&bytes).map_err(|_| Error::Invalid("control token encoding"))?,
        )
    }

    #[cfg(unix)]
    pub fn create_file(path: &Path) -> Result<()> {
        Self::create_file_with(path, |parent| std::fs::File::open(parent)?.sync_all())
    }

    /// Writes a fresh token to `path` (which must not exist). If any step after
    /// the file is created fails, the file is removed so a secret is never left
    /// behind on a path the caller was told was not created.
    #[cfg(unix)]
    fn create_file_with(
        path: &Path,
        sync_parent: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        Self::write_new(path, file, sync_parent)
    }

    fn write_new(
        path: &Path,
        mut file: std::fs::File,
        sync_parent: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<()> {
        let written = (|| -> std::io::Result<()> {
            let secret = Self::generate();
            file.write_all(crate::model::hex(secret.0.as_ref()).as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            sync_parent(parent)
        })();
        if let Err(error) = written {
            drop(file);
            if let Err(cleanup) = std::fs::remove_file(path) {
                tracing::warn!(%cleanup, "failed to remove partially created control token");
            }
            return Err(error.into());
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn load(path: &Path) -> Result<Self> {
        let before = std::fs::symlink_metadata(path)?;
        if !before.is_file() {
            return Err(Error::Invalid("control token must be a regular file"));
        }
        let file = std::fs::File::open(path)?;
        let sid = inventory_windows::current_user_sid()?;
        if !file.metadata()?.is_file() || !inventory_windows::is_owner_only(&file, &sid)? {
            return Err(Error::Invalid(
                "control token must be a private file owned by the current user",
            ));
        }
        let mut bytes = Vec::new();
        file.take(66).read_to_end(&mut bytes)?;
        Self::parse(
            std::str::from_utf8(&bytes).map_err(|_| Error::Invalid("control token encoding"))?,
        )
    }

    #[cfg(windows)]
    pub fn create_file(path: &Path) -> Result<()> {
        let sid = inventory_windows::current_user_sid()?;
        let owner = inventory_windows::OwnerOnly::new(&sid)?;
        let file = inventory_windows::create_owner_only_file(path, &owner)?;
        Self::write_new(path, file, |_| Ok(()))
    }

    pub(crate) async fn offer(
        &self,
        stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ) -> Result<()> {
        stream.write_all(MAGIC).await?;
        stream.write_all(self.0.as_ref()).await?;
        stream.write_all(&[crate::PROTOCOL_VERSION_BYTE]).await?;
        let acknowledgement = stream.read_u8().await?;
        if acknowledgement != crate::PROTOCOL_VERSION_BYTE {
            return Err(Error::Unauthorized);
        }
        Ok(())
    }

    pub(crate) async fn accept(
        &self,
        stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ) -> Result<()> {
        let mut magic = [0_u8; 8];
        let mut token = [0_u8; 32];
        stream.read_exact(&mut magic).await?;
        stream.read_exact(&mut token).await?;
        let acknowledgement = stream.read_u8().await?;
        let valid = magic.ct_eq(MAGIC) & token.ct_eq(self.0.as_ref());
        if !bool::from(valid) || acknowledgement != crate::PROTOCOL_VERSION_BYTE {
            return Err(Error::Unauthorized);
        }
        stream.write_all(&[crate::PROTOCOL_VERSION_BYTE]).await?;
        Ok(())
    }
}

fn nibble(value: u8) -> Result<u8> {
    match value {
        b'0'..=b'9' => value
            .checked_sub(b'0')
            .ok_or(Error::Invalid("control token")),
        b'a'..=b'f' => value
            .checked_sub(b'a')
            .and_then(|v| v.checked_add(10))
            .ok_or(Error::Invalid("control token")),
        _ => Err(Error::Invalid(
            "control token must be lowercase hexadecimal",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    #[cfg(unix)]
    #[test]
    fn create_file_removes_the_secret_when_parent_sync_fails() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("control.token");
        let failed = AuthToken::create_file_with(&path, |_| {
            Err(std::io::Error::other("injected parent fsync failure"))
        });
        if failed.is_ok() {
            return Err(Error::Invalid("injected parent fsync failure was ignored"));
        }
        if path.exists() {
            return Err(Error::Invalid("secret file left behind after failure"));
        }

        AuthToken::create_file(&path)?;
        AuthToken::load(&path)?;
        Ok(())
    }

    #[test]
    fn generated_tokens_have_no_fixed_bits() {
        let (mut ones, mut zeros) = ([0_u8; 32], [0_u8; 32]);
        for _ in 0..256 {
            let token = AuthToken::generate();
            for ((one, zero), byte) in ones.iter_mut().zip(&mut zeros).zip(token.0.iter()) {
                *one |= byte;
                *zero |= !byte;
            }
        }
        assert_eq!(ones, [u8::MAX; 32]);
        assert_eq!(zeros, [u8::MAX; 32]);
    }

    #[tokio::test]
    async fn accept_rejects_old_protocol_version() -> Result<()> {
        let token = AuthToken::generate();
        let (mut client_stream, mut server_stream) = duplex(256);
        client_stream.write_all(MAGIC).await?;
        client_stream.write_all(token.0.as_ref()).await?;
        client_stream.write_all(&[1]).await?;
        client_stream.shutdown().await?;
        assert!(matches!(
            token.accept(&mut server_stream).await,
            Err(Error::Unauthorized)
        ));
        Ok(())
    }

    #[tokio::test]
    async fn accept_succeeds_on_current_protocol_version() -> Result<()> {
        let token = AuthToken::generate();
        let (mut client_stream, mut server_stream) = duplex(256);
        client_stream.write_all(MAGIC).await?;
        client_stream.write_all(token.0.as_ref()).await?;
        client_stream.write_all(&[2]).await?;
        client_stream.shutdown().await?;
        token.accept(&mut server_stream).await?;
        server_stream.shutdown().await?;
        assert_eq!(client_stream.read_u8().await?, 2);
        Ok(())
    }
}
