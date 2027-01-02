use std::{
    io::{self, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::report::{E2eReport, FileReceipt};

const MAX_REPORT_BYTES: usize = 134_217_728;

pub(super) async fn create_directory(path: &Path) -> Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = tokio::fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(path)
        .await
        .with_context(|| format!("creating new output directory {}", path.display()))?;
    let parent = match path.parent().filter(|value| !value.as_os_str().is_empty()) {
        Some(parent) => parent,
        None => Path::new("."),
    };
    sync(parent).await
}

pub(super) async fn write_cbor(
    directory: &Path,
    name: &str,
    value: &(impl Serialize + Sync),
) -> Result<FileReceipt> {
    let mut buffer = LimitedBuffer(Vec::new());
    ciborium::ser::into_writer(value, &mut buffer)?;
    write(directory, name, &buffer.0).await
}

async fn write(directory: &Path, name: &str, bytes: &[u8]) -> Result<FileReceipt> {
    ensure!(
        bytes.len() <= MAX_REPORT_BYTES,
        "report exceeds bounded output size"
    );
    ensure!(
        !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != "..",
        "invalid report name"
    );
    let destination = directory.join(name);
    let (file, partial) = tempfile::NamedTempFile::new_in(directory)?.into_parts();
    let mut inner_file = tokio::fs::File::from_std(file);
    inner_file.write_all(bytes).await?;
    inner_file.sync_all().await?;
    drop(inner_file);
    partial.persist_noclobber(destination)?;
    sync(directory).await?;
    Ok(FileReceipt {
        file: name.to_owned(),
        bytes: u64::try_from(bytes.len())?,
        sha256: base16ct::lower::encode_string(&Sha256::digest(bytes)),
    })
}

#[cfg(unix)]
async fn sync(directory: &Path) -> Result<()> {
    tokio::fs::File::open(directory).await?.sync_all().await?;
    Ok(())
}

#[cfg(not(unix))]
async fn sync(_directory: &Path) -> Result<()> {
    Ok(())
}

async fn write_checksums(
    directory: &Path,
    report: &E2eReport,
    final_report: &FileReceipt,
) -> Result<()> {
    let mut buffer = LimitedBuffer(Vec::new());
    writeln!(
        &mut buffer,
        "{}  {}",
        final_report.sha256, final_report.file
    )?;
    if let Some(fleet) = &report.fleet_report {
        writeln!(&mut buffer, "{}  {}", fleet.sha256, fleet.file)?;
    }
    for export in &report.exports {
        writeln!(&mut buffer, "{}  {}", export.summary.sha256, export.file)?;
    }
    write(directory, "checksums.sha256", &buffer.0).await?;
    Ok(())
}

pub(super) async fn finish(directory: &Path, report: &E2eReport) -> Result<()> {
    let mut buffer = LimitedBuffer(Vec::new());
    ciborium::ser::into_writer(report, &mut buffer)?;
    let receipt = FileReceipt {
        file: "e2e.cbor".to_owned(),
        bytes: u64::try_from(buffer.0.len())?,
        sha256: base16ct::lower::encode_string(&Sha256::digest(&buffer.0)),
    };
    write(directory, "e2e.cbor", &buffer.0).await?;
    write_checksums(directory, report, &receipt).await?;
    Ok(())
}

struct LimitedBuffer(Vec<u8>);

impl Write for LimitedBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_REPORT_BYTES.saturating_sub(self.0.len()) {
            return Err(io::Error::other("report exceeds 128 MiB"));
        }
        self.0.try_reserve(bytes.len()).map_err(io::Error::other)?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_refused_report_leaves_no_partial_file_behind() -> Result<()> {
        let dir = tempfile::tempdir()?;
        write(dir.path(), "fleet.cbor", b"first").await?;
        assert!(write(dir.path(), "fleet.cbor", b"second").await.is_err());
        let names = std::fs::read_dir(dir.path())?
            .map(|entry| Ok(entry?.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        assert_eq!(names, ["fleet.cbor"]);
        assert_eq!(std::fs::read(dir.path().join("fleet.cbor"))?, b"first");
        Ok(())
    }
}
