use std::io::Write;

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufWriter},
};
use tokio_util::sync::CancellationToken;

use super::{
    ExportOptions,
    checkpoint::Checkpoint,
    files::{Paths, lock_file},
};
use crate::{ReadError, error::check_cancel};

pub(super) struct Writer {
    pub file: BufWriter<File>,
    _data_lock: std::fs::File,
    pub rows: u64,
    pub bytes: u64,
    hash: Sha256,
    options: ExportOptions,
    buffer: Vec<u8>,
}

impl Writer {
    pub async fn create(paths: &mut Paths, options: ExportOptions) -> Result<Self, ReadError> {
        if options.mode == super::ExportMode::Snapshot {
            return Self::with_file(paths.create_snapshot_partial().await?, options).await;
        }
        let mut open = File::options();
        open.read(true).write(true).create_new(true);
        #[cfg(unix)]
        open.mode(0o600);
        let file = open.open(paths.partial()).await.map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                ReadError::OutputExists
            } else {
                ReadError::from(error)
            }
        })?;
        Self::with_file(file, options).await
    }

    async fn with_file(file: File, options: ExportOptions) -> Result<Self, ReadError> {
        let data_lock = file.try_clone().await?.into_std().await;
        lock_file(&data_lock)?;
        Ok(Self {
            file: BufWriter::with_capacity(262_144, file),
            _data_lock: data_lock,
            rows: 0,
            bytes: 0,
            hash: Sha256::new(),
            options,
            buffer: Vec::with_capacity(1_024),
        })
    }

    pub async fn resume(
        paths: &Paths,
        checkpoint: &Checkpoint,
        options: ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<Self, ReadError> {
        if checkpoint.rows > options.max_rows || checkpoint.bytes > options.max_bytes {
            return Err(ReadError::ExportBudget("resume"));
        }
        let metadata = tokio::fs::symlink_metadata(paths.partial()).await?;
        if !metadata.is_file() || metadata.len() < checkpoint.bytes {
            return Err(ReadError::Checkpoint);
        }
        let file = File::options()
            .read(true)
            .write(true)
            .open(paths.partial())
            .await?;
        let mut writer = Self::with_file(file, options).await?;
        let mut remaining = checkpoint.bytes;
        let mut buffer = vec![0_u8; 65_536];
        while remaining > 0 {
            check_cancel(cancel)?;
            let limit =
                usize::try_from(remaining.min(65_536)).map_err(|_| ReadError::Checkpoint)?;
            let part = buffer.get_mut(..limit).ok_or(ReadError::Checkpoint)?;
            writer
                .file
                .get_mut()
                .read_exact(part)
                .await
                .map_err(|_| ReadError::Checkpoint)?;
            writer.hash.update(&*part);
            remaining = remaining
                .checked_sub(u64::try_from(limit).map_err(|_| ReadError::Checkpoint)?)
                .ok_or(ReadError::Checkpoint)?;
        }
        if writer.sha256() != checkpoint.sha256 {
            return Err(ReadError::Checkpoint);
        }
        writer.file.get_mut().set_len(checkpoint.bytes).await?;
        writer
            .file
            .get_mut()
            .seek(std::io::SeekFrom::Start(checkpoint.bytes))
            .await?;
        writer.rows = checkpoint.rows;
        writer.bytes = checkpoint.bytes;
        Ok(writer)
    }

    pub fn sha256(&self) -> String {
        base16ct::lower::encode_string(&self.hash.clone().finalize())
    }

    pub async fn item(
        &mut self,
        value: &impl Serialize,
        row: bool,
        cancel: &CancellationToken,
    ) -> Result<(), ReadError> {
        check_cancel(cancel)?;
        if row && self.rows >= self.options.max_rows {
            return Err(ReadError::ExportBudget("row"));
        }
        let remaining = self
            .options
            .max_bytes
            .checked_sub(self.bytes)
            .ok_or(ReadError::ExportBudget("byte"))?;
        let detail_page_cap = self
            .options
            .max_record_bytes
            .saturating_mul(2)
            .min(67_108_864);
        let item_cap = self
            .options
            .page
            .max_bytes
            .max(detail_page_cap)
            .saturating_add(65_536);
        let limit = usize::try_from(
            remaining.min(u64::try_from(item_cap).map_err(|_| ReadError::ExportBudget("byte"))?),
        )
        .map_err(|_| ReadError::ExportBudget("byte"))?;
        self.buffer.clear();
        let item_bytes = {
            let mut buffer = Bounded {
                bytes: &mut self.buffer,
                limit,
                exceeded: false,
            };
            ciborium::ser::into_writer(value, &mut buffer).map_err(|error| {
                if buffer.exceeded {
                    ReadError::ExportBudget("byte")
                } else {
                    ReadError::Io(std::io::Error::other(error))
                }
            })?;
            let item_bytes =
                u64::try_from(buffer.bytes.len()).map_err(|_| ReadError::ExportBudget("byte"))?;
            self.file.write_all(buffer.bytes).await?;
            self.hash.update(&*buffer.bytes);
            item_bytes
        };
        self.bytes = self
            .bytes
            .checked_add(item_bytes)
            .ok_or(ReadError::ExportBudget("byte"))?;
        if row {
            self.rows = self
                .rows
                .checked_add(1)
                .ok_or(ReadError::ExportBudget("row"))?;
        }
        self.buffer.shrink_to(65_536);
        Ok(())
    }

    pub async fn synchronize(&mut self) -> Result<(), ReadError> {
        self.file.flush().await?;
        self.file.get_ref().sync_all().await?;
        Ok(())
    }
}

struct Bounded<'a> {
    bytes: &'a mut Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl Write for Bounded<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if !super::byte_budget::chunk_fits(self.bytes.len(), bytes.len(), self.limit) {
            self.exceeded = true;
            return Err(std::io::Error::other("CBOR item exceeded its byte budget"));
        }
        self.bytes
            .try_reserve(bytes.len())
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
