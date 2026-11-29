use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use tokio::fs::File;

use crate::ReadError;

pub(super) struct Paths {
    pub output: PathBuf,
    pub partial: PathBuf,
    pub checkpoint: PathBuf,
    pub directory: PathBuf,
    pub identity: String,
}

pub(super) struct Lock {
    _file: Arc<std::fs::File>,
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
            partial,
            checkpoint,
            directory,
            identity,
        })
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
        Ok(Lock {
            _file: Arc::new(file),
        })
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

    pub async fn publish(&self) -> Result<(), ReadError> {
        tokio::fs::hard_link(&self.partial, &self.output)
            .await
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    ReadError::OutputExists
                } else {
                    error.into()
                }
            })?;
        self.sync_directory().await.map_err(ReadError::Published)?;
        tokio::fs::remove_file(&self.partial)
            .await
            .map_err(ReadError::Published)?;
        remove_if_present(&self.checkpoint)
            .await
            .map_err(ReadError::Published)?;
        self.sync_directory().await.map_err(ReadError::Published)
    }

    pub async fn sync_directory(&self) -> Result<(), std::io::Error> {
        File::open(&self.directory).await?.sync_all().await
    }

    pub async fn discard_snapshot(&self) -> Result<(), std::io::Error> {
        remove_if_present(&self.partial).await?;
        self.sync_directory().await
    }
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
