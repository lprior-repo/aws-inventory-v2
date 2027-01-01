use std::io::Read;
use std::path::Path;

use crate::HarnessError;

pub(crate) const LOG_BYTE_BUDGET: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub(crate) enum ReadError {
    Io(std::io::Error),
    TooLarge,
    InvalidBudget,
}

pub(crate) fn regular_input(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "expected a regular input file",
        ));
    }
    Ok(file)
}

pub(crate) fn read_limited(reader: impl Read, limit: usize) -> Result<Vec<u8>, ReadError> {
    let budget = u64::try_from(limit)
        .ok()
        .and_then(|value| value.checked_add(1))
        .ok_or(ReadError::InvalidBudget)?;
    let mut value = Vec::new();
    reader
        .take(budget)
        .read_to_end(&mut value)
        .map_err(ReadError::Io)?;
    if value.len() > limit {
        return Err(ReadError::TooLarge);
    }
    Ok(value)
}

pub(crate) fn read_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, HarnessError> {
    let file = std::fs::File::open(path)
        .map_err(|error| HarnessError::invalid(format!("{}: {error}", path.display())))?;
    read_limited(file, limit).map_err(|error| match error {
        ReadError::Io(io_error) => HarnessError::Io(io_error),
        ReadError::TooLarge => {
            HarnessError::invalid(format!("input byte budget exceeded: {}", path.display()))
        }
        ReadError::InvalidBudget => HarnessError::invalid("input byte budget is not representable"),
    })
}

#[cfg(unix)]
pub(crate) fn publish_file(
    target: &Path,
    stage: impl FnOnce(&mut tempfile::NamedTempFile) -> Result<(), HarnessError>,
) -> Result<(), HarnessError> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    stage(&mut staged)?;
    staged.as_file().sync_all()?;
    staged.persist(target).map_err(|error| error.error)?;
    Ok(())
}
