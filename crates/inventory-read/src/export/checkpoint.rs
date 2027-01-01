#[path = "checkpoint_shape.rs"]
mod shape;

#[cfg(test)]
#[path = "checkpoint_shape_tests.rs"]
mod shape_tests;

use serde::{Deserialize, Serialize};
use std::io::{Cursor as IoCursor, Write};
use std::path::Path;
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

fn checkpoint_size_allowed(bytes: u64) -> bool {
    bytes <= MAX_CHECKPOINT_BYTES
}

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
        if !metadata.is_file() || !checkpoint_size_allowed(metadata.len()) {
            return Err(ReadError::Checkpoint);
        }
        let file = File::open(&paths.checkpoint).await?;
        let mut bytes = Vec::new();
        file.take(MAX_CHECKPOINT_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .await?;
        if !checkpoint_size_allowed(u64::try_from(bytes.len()).map_err(|_| ReadError::Checkpoint)?)
        {
            return Err(ReadError::Checkpoint);
        }
        let mut input = IoCursor::new(bytes.as_slice());
        let checkpoint: Self =
            ciborium::de::from_reader(&mut input).map_err(|_| ReadError::Checkpoint)?;
        if input.position() != u64::try_from(bytes.len()).map_err(|_| ReadError::Checkpoint)?
            || encode_checkpoint(&checkpoint)?.as_slice() != bytes
        {
            return Err(ReadError::Checkpoint);
        }
        Ok(checkpoint)
    }

    pub fn validate(
        &self,
        paths: &Paths,
        query: &Query,
        contract: &str,
        projection: ExportProjection,
    ) -> Result<Option<Cursor>, ReadError> {
        if self.version != 2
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
        if let Some(present_cursor) = &cursor {
            present_cursor.after(query, contract, None)?;
        }
        Ok(cursor)
    }

    pub async fn persist(&self, paths: &Paths) -> Result<(), ReadError> {
        let bytes = encode_checkpoint(self)?;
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
        finish_checkpoint_write(result, &temporary).await
    }
}

async fn finish_checkpoint_write(
    result: std::io::Result<()>,
    temporary: &Path,
) -> Result<(), ReadError> {
    let Err(cause) = result else {
        return Ok(());
    };
    let converted_cause = ReadError::from(cause);
    match remove_if_present(temporary).await {
        Ok(()) => Err(converted_cause),
        Err(cleanup) => Err(ReadError::Cleanup {
            cause: Box::new(converted_cause),
            cleanup,
        }),
    }
}

fn encode_checkpoint(checkpoint: &Checkpoint) -> Result<Vec<u8>, ReadError> {
    let mut bytes = Vec::with_capacity(512);
    let mut bounded = CheckpointBuffer {
        bytes: &mut bytes,
        exceeded: false,
    };
    ciborium::ser::into_writer(checkpoint, &mut bounded).map_err(|_| ReadError::Checkpoint)?;
    if bounded.exceeded {
        return Err(ReadError::Checkpoint);
    }
    Ok(bytes)
}

struct CheckpointBuffer<'a> {
    bytes: &'a mut Vec<u8>,
    exceeded: bool,
}

impl Write for CheckpointBuffer<'_> {
    fn write(&mut self, chunk: &[u8]) -> Result<usize, std::io::Error> {
        if !super::byte_budget::chunk_fits(
            self.bytes.len(),
            chunk.len(),
            usize::try_from(MAX_CHECKPOINT_BYTES).map_err(std::io::Error::other)?,
        ) {
            self.exceeded = true;
            return Err(std::io::Error::other("checkpoint exceeded its byte limit"));
        }
        self.bytes
            .try_reserve(chunk.len())
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> Result<(), std::io::Error> {
        Ok(())
    }
}

async fn write_durable(file: &mut File, bytes: &[u8]) -> Result<(), std::io::Error> {
    file.write_all(bytes).await?;
    file.flush().await?;
    file.sync_all().await
}

#[cfg(test)]
mod checkpoint_size_tests {
    use super::*;

    #[test]
    fn checkpoint_size_limit_accepts_exact_raw_boundary() {
        assert!(checkpoint_size_allowed(MAX_CHECKPOINT_BYTES));
        assert!(!checkpoint_size_allowed(
            MAX_CHECKPOINT_BYTES.saturating_add(1)
        ));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn checkpoint_failure_reports_a_second_cleanup_error() -> std::io::Result<()> {
        let mut file = File::options().write(true).open("/dev/full").await?;
        let directory = tempfile::tempdir()?;
        let result = write_durable(&mut file, b"checkpoint").await;
        let outcome = finish_checkpoint_write(result, directory.path()).await;
        assert!(matches!(outcome, Err(ReadError::Cleanup { cause, cleanup })
            if matches!(cause.as_ref(), ReadError::Io(error) if error.kind() == std::io::ErrorKind::StorageFull)
                && cleanup.kind() == std::io::ErrorKind::IsADirectory));
        Ok(())
    }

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

#[cfg(test)]
mod invariant_tests;
