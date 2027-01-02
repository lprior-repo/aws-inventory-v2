use super::ProbeError;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(super) async fn publish(
    report: PathBuf,
    text: String,
    receipt: Option<String>,
) -> Result<(), ProbeError> {
    tokio::task::spawn_blocking(move || match receipt {
        Some(contents) => publish_with_receipt(&report, &text, &contents),
        None => publish_without_receipt(&report, &text),
    })
    .await?
}

fn publish_with_receipt(report: &Path, text: &str, contents: &str) -> Result<(), ProbeError> {
    refuse_symlink(report)?;
    let path = receipt_path(report);
    refuse_symlink(&path).map_err(|source| ProbeError::Receipt {
        path: path.clone(),
        source,
    })?;
    let staged = stage(report, text)?;
    let receipt_file = write(&path, contents).map_err(|source| ProbeError::Receipt {
        path: path.clone(),
        source,
    })?;
    if let Err(error) = staged.persist(report) {
        let owned = same_file::Handle::from_file(receipt_file)?;
        if same_file::Handle::from_path(&path).is_ok_and(|current| current == owned) {
            std::fs::remove_file(&path)?;
        }
        return Err(error.error.into());
    }
    print!("{contents}");
    Ok(())
}

fn publish_without_receipt(report: &Path, text: &str) -> Result<(), ProbeError> {
    refuse_symlink(report)?;
    stage(report, text)?
        .persist(report)
        .map_err(|error| error.error)?;
    Ok(())
}

fn receipt_path(report: &Path) -> PathBuf {
    let mut receipt = report.as_os_str().to_os_string();
    receipt.push(".skip.toml");
    PathBuf::from(receipt)
}

fn refuse_symlink(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("probe output is a symbolic link: {}", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn stage(path: &Path, contents: &str) -> io::Result<tempfile::NamedTempFile> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents.as_bytes())?;
    temporary.as_file().sync_all()?;
    Ok(temporary)
}

fn write(path: &Path, contents: &str) -> io::Result<std::fs::File> {
    stage(path, contents)?
        .persist_noclobber(path)
        .map_err(|error| error.error)
}
