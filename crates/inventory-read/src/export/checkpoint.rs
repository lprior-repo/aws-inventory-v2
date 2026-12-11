#[path = "checkpoint_shape.rs"]
mod shape;

#[cfg(test)]
#[path = "checkpoint_shape_tests.rs"]
mod shape_tests;

use serde::{Deserialize, Serialize};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncWriteExt},
};

use super::{
    ExportProjection,
    files::{Paths, remove_if_present, suffix},
};
use crate::{Cursor, Query, ReadError};

const MAX_CHECKPOINT_BYTES: u64 = 65_536;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Checkpoint {
    pub version: u8,
    pub output: String,
    pub query: String,
    pub contract: String,
    pub catalog_digest: String,
    pub projection: ExportProjection,
    pub bytes: u64,
    pub rows: u64,
    pub sha256: String,
    pub next: Option<String>,
    pub complete: bool,
}

impl Checkpoint {
    pub async fn read(paths: &Paths) -> Result<Self, ReadError> {
        let metadata = tokio::fs::symlink_metadata(&paths.checkpoint).await?;
        if !metadata.is_file() || metadata.len() > MAX_CHECKPOINT_BYTES {
            return Err(ReadError::Checkpoint);
        }
        let file = File::open(&paths.checkpoint).await?;
        let mut bytes = Vec::new();
        file.take(MAX_CHECKPOINT_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .await?;
        if u64::try_from(bytes.len()).map_err(|_| ReadError::Checkpoint)? > MAX_CHECKPOINT_BYTES {
            return Err(ReadError::Checkpoint);
        }
        serde_json::from_slice(&bytes).map_err(|_| ReadError::Checkpoint)
    }

    pub fn validate(
        &self,
        paths: &Paths,
        query: &Query,
        contract: &str,
        projection: ExportProjection,
    ) -> Result<Option<Cursor>, ReadError> {
        if self.version != 1
            || self.output != paths.identity
            || self.query != query.fingerprint()
            || self.contract != contract
            || self.projection != projection
            || self.bytes == 0
            || self.sha256.len() != 64
            || self.catalog_digest.len() != 64
            || !shape::cursor_shape_valid(self.complete, self.rows, self.next.is_some())
        {
            return Err(ReadError::Checkpoint);
        }
        let cursor = self.next.as_deref().map(Cursor::parse).transpose()?;
        if let Some(cursor) = &cursor {
            cursor.after(query, contract, None)?;
        }
        Ok(cursor)
    }

    pub async fn persist(&self, paths: &Paths) -> Result<(), ReadError> {
        let bytes = serde_json::to_vec(self)?;
        if u64::try_from(bytes.len()).map_err(|_| ReadError::Checkpoint)? > MAX_CHECKPOINT_BYTES {
            return Err(ReadError::Checkpoint);
        }
        let temporary = suffix(&paths.checkpoint, &format!(".{}.tmp", uuid::Uuid::new_v4()));
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&temporary).await?;
        let result = async {
            write_durable(&mut file, &bytes).await?;
            tokio::fs::rename(&temporary, &paths.checkpoint).await?;
            paths.sync_directory().await?;
            Ok::<_, std::io::Error>(())
        }
        .await;
        if result.is_err() {
            remove_if_present(&temporary).await?;
        }
        result.map_err(ReadError::from)
    }
}

async fn write_durable(file: &mut File, bytes: &[u8]) -> Result<(), std::io::Error> {
    file.write_all(bytes).await?;
    // Tokio File defers writes; sync_all alone does not surface their errors.
    file.flush().await?;
    file.sync_all().await
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn deferred_write_failure_prevents_checkpoint_publication() -> std::io::Result<()> {
        let mut file = File::options().write(true).open("/dev/full").await?;
        let Err(error) = write_durable(&mut file, b"replacement checkpoint").await else {
            return Err(std::io::Error::other(
                "deferred checkpoint write error lost",
            ));
        };
        assert_eq!(error.kind(), std::io::ErrorKind::StorageFull);
        Ok(())
    }
}
