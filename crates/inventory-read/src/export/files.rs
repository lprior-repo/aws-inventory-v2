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
            .unwrap_or(Path::new("."));
        let directory = tokio::fs::canonicalize(parent).await?;
        let output = directory.join(name);
        let identity = output
            .to_str()
            .ok_or(ReadError::ExportOptions("output path must be UTF-8"))?
            .to_owned();
        let partial = suffix(&output, ".partial");
        let checkpoint = suffix(&output, ".checkpoint.json");
        Ok(Self {
            output,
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
        // Start with different characters even on case-insensitive volumes.
        let prefix = if self
            .output
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
        {
            "inventory-staging-"
        } else {
            ".inventory-snapshot-"
        };
        // The blocking task owns the temporary file until it hands it back.
        // Dropping the caller during creation therefore also removes the file.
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

    pub async fn reject_published(&self) -> Result<(), ReadError> {
        match tokio::fs::symlink_metadata(&self.output).await {
            Ok(_) => Err(ReadError::OutputExists),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn reject_checkpoint(&self) -> Result<(), ReadError> {
        match tokio::fs::symlink_metadata(&self.checkpoint).await {
            Ok(_) => Err(ReadError::OutputExists),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn publish(self, lock: Lock) -> Result<(), ReadError> {
        // Once publication begins, neither dropping the caller nor a new
        // export can interrupt the link, durability barrier, and cleanup.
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
            return Err(match self.snapshot_partial.take() {
                Some(path) => match discard_snapshot(path, &self.directory) {
                    Ok(()) => cause,
                    Err(cleanup) => ReadError::Cleanup {
                        cause: Box::new(cause),
                        cleanup,
                    },
                },
                None => cause,
            });
        }
        if let Err(error) = sync_directory(&self.directory) {
            if let Some(path) = &mut self.snapshot_partial {
                path.disable_cleanup(true);
            }
            return Err(ReadError::Published(error));
        }
        if let Some(path) = self.snapshot_partial.take() {
            path.close().map_err(ReadError::Published)?;
        } else {
            std::fs::remove_file(&self.live_partial).map_err(ReadError::Published)?;
            match std::fs::remove_file(&self.checkpoint) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(ReadError::Published(error)),
            }
        }
        sync_directory(&self.directory).map_err(ReadError::Published)
    }

    pub async fn sync_directory(&self) -> Result<(), std::io::Error> {
        File::open(&self.directory).await?.sync_all().await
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

fn sync_directory(path: &Path) -> std::io::Result<()> {
    std::fs::File::open(path)?.sync_all()
}

fn discard_snapshot(path: tempfile::TempPath, directory: &Path) -> std::io::Result<()> {
    match path.close() {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    sync_directory(directory)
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

pub(super) async fn remove_if_present(path: &Path) -> Result<(), std::io::Error> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
