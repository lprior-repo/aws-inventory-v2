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
    let mut builder = tokio::fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(path)
        .await
        .with_context(|| format!("creating new output directory {}", path.display()))?;
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    tokio::fs::File::open(parent).await?.sync_all().await?;
    Ok(())
}

pub(super) async fn write_json(
    directory: &Path,
    name: &str,
    value: &(impl Serialize + Sync),
) -> Result<FileReceipt> {
    let mut buffer = LimitedBuffer(Vec::new());
    serde_json::to_writer_pretty(&mut buffer, value)?;
    buffer.write_all(b"\n")?;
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
    let partial = directory.join(format!(".{name}.{}.partial", uuid::Uuid::new_v4()));
    let mut options = tokio::fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&partial).await?;
    file.write_all(bytes).await?;
    file.sync_all().await?;
    drop(file);
    tokio::fs::hard_link(&partial, &destination).await?;
    sync(directory).await?;
    tokio::fs::remove_file(partial).await?;
    sync(directory).await?;
    Ok(FileReceipt {
        file: name.to_owned(),
        bytes: u64::try_from(bytes.len())?,
        sha256: base16ct::lower::encode_string(&Sha256::digest(bytes)),
    })
}

async fn sync(directory: &Path) -> Result<()> {
    tokio::fs::File::open(directory).await?.sync_all().await?;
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
    serde_json::to_writer_pretty(&mut buffer, report)?;
    buffer.write_all(b"\n")?;
    let receipt = FileReceipt {
        file: "e2e.json".to_owned(),
        bytes: u64::try_from(buffer.0.len())?,
        sha256: base16ct::lower::encode_string(&Sha256::digest(&buffer.0)),
    };
    // Publish dependencies first. e2e.json is the final durable marker; an
    // interrupted publication leaves invocation.json and no completed marker.
    write_checksums(directory, report, &receipt).await?;
    write(directory, "e2e.json", &buffer.0).await?;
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
