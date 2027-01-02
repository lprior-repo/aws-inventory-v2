use std::path::{Path, PathBuf};

use tokio::fs::File;

use crate::ReadError;

pub(super) struct Paths {
    pub output: PathBuf,
    live_partial: PathBuf,
    snapshot_partial: Option<tempfile::TempPath>,
    pub checkpoint: PathBuf,
    pub directory: PathBuf,
    pub identity: String,
}

pub(super) struct Lock {
    _file: std::fs::File,
}

impl Paths {
    pub async fn new(output: &Path) -> Result<Self, ReadError> {
        let name = output
            .file_name()
            .ok_or(ReadError::ExportOptions("output must name a file"))?;
        let parent = output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let directory = tokio::fs::canonicalize(parent).await?;
        let next_output = directory.join(name);
        let identity = next_output
            .to_str()
            .ok_or(ReadError::ExportOptions("output path must be UTF-8"))?
            .to_owned();
        let partial = suffix(&next_output, ".partial");
        let checkpoint = suffix(&next_output, ".checkpoint.cbor");
        Ok(Self {
            output: next_output,
            live_partial: partial,
            snapshot_partial: None,
            checkpoint,
            directory,
            identity,
        })
    }

    pub(super) fn partial(&self) -> &Path {
        match &self.snapshot_partial {
            Some(path) => path.as_ref(),
            None => &self.live_partial,
        }
    }

    pub(super) async fn create_snapshot_partial(&mut self) -> Result<File, ReadError> {
        let directory = self.directory.clone();
        let prefix = if self
            .output
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
        {
            "inventory-staging-"
        } else {
            ".inventory-snapshot-"
        };
        let temporary = tokio::task::spawn_blocking(move || {
            tempfile::Builder::new()
                .prefix(prefix)
                .tempfile_in(directory)
        })
        .await
        .map_err(std::io::Error::other)??;
        let (file, path) = temporary.into_parts();
        self.snapshot_partial = Some(path);
        Ok(File::from_std(file))
    }

    pub async fn lock(&self) -> Result<Lock, ReadError> {
        let mut options = File::options();
        options.read(true).write(true).create(true);
        #[cfg(unix)]
        options.mode(0o600);
        let file = options
            .open(suffix(&self.output, ".lock"))
            .await?
            .into_std()
            .await;
        lock_file(&file)?;
        Ok(Lock { _file: file })
    }

    pub async fn lock_unpublished(&self) -> Result<Lock, ReadError> {
        let lock = self.lock().await?;
        require_absent(&self.output).await?;
        Ok(lock)
    }

    pub async fn publish(self, lock: Lock) -> Result<(), ReadError> {
        tokio::task::spawn_blocking(move || self.publish_locked(lock))
            .await
            .map_err(std::io::Error::other)?
    }

    fn publish_locked(mut self, _lock: Lock) -> Result<(), ReadError> {
        if let Err(error) = std::fs::hard_link(self.partial(), &self.output) {
            let cause = if error.kind() == std::io::ErrorKind::AlreadyExists {
                ReadError::OutputExists
            } else {
                error.into()
            };
            return Err(self.handle_publish_error(cause));
        }
        if let Err(error) = fsync_directory(&self.directory) {
            if let Some(path) = &mut self.snapshot_partial {
                path.disable_cleanup(true);
            }
            return Err(ReadError::Published(error));
        }
        self.cleanup_after_publish()?;
        fsync_directory(&self.directory).map_err(ReadError::Published)
    }

    fn handle_publish_error(&mut self, cause: ReadError) -> ReadError {
        match self.snapshot_partial.take() {
            Some(path) => match discard_snapshot(path, &self.directory) {
                Ok(()) => cause,
                Err(cleanup) => ReadError::Cleanup {
                    cause: Box::new(cause),
                    cleanup,
                },
            },
            None => cause,
        }
    }

    fn cleanup_after_publish(&mut self) -> Result<(), ReadError> {
        if let Some(path) = self.snapshot_partial.take() {
            path.close().map_err(ReadError::Published)
        } else {
            std::fs::remove_file(&self.live_partial).map_err(ReadError::Published)?;
            match std::fs::remove_file(&self.checkpoint) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(ReadError::Published(error))
                }
                Ok(()) | Err(_) => Ok(()),
            }
        }
    }

    pub async fn sync_directory(&self) -> Result<(), std::io::Error> {
        let directory = self.directory.clone();
        tokio::task::spawn_blocking(move || fsync_directory(&directory))
            .await
            .map_err(std::io::Error::other)?
    }

    pub async fn discard_partial(&mut self) -> Result<(), std::io::Error> {
        if let Some(path) = self.snapshot_partial.take() {
            let directory = self.directory.clone();
            return tokio::task::spawn_blocking(move || discard_snapshot(path, &directory))
                .await
                .map_err(std::io::Error::other)?;
        }
        remove_if_present(&self.live_partial).await?;
        self.sync_directory().await
    }
}

#[cfg(unix)]
fn fsync_directory(path: &Path) -> std::io::Result<()> {
    std::fs::File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn fsync_directory(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

fn discard_snapshot(path: tempfile::TempPath, directory: &Path) -> std::io::Result<()> {
    match path.close() {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fsync_directory(directory)
}

pub(super) fn suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_owned();
    value.push(suffix);
    PathBuf::from(value)
}

pub(super) fn lock_file(file: &std::fs::File) -> Result<(), ReadError> {
    match file.try_lock() {
        Ok(()) => Ok(()),
        Err(std::fs::TryLockError::WouldBlock) => Err(ReadError::OutputExists),
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

pub(super) async fn require_absent(path: &Path) -> Result<(), ReadError> {
    match tokio::fs::symlink_metadata(path).await {
        Ok(_) => Err(ReadError::OutputExists),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub(super) async fn remove_if_present(path: &Path) -> Result<(), std::io::Error> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
