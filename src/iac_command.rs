mod parse;

pub(crate) use parse::{cloudformation, pulumi, terraform};

use crate::cli::IacCommand;
use anyhow::{Context, Result, bail};
use std::{fs::File, io::Read, path::Path};

pub(super) fn run(command: &IacCommand) -> Result<String> {
    let report = match command {
        IacCommand::Cloudformation { template } => cloudformation(&read_bounded(template)?)?,
        IacCommand::Terraform { state } => terraform(&read_bounded(state)?)?,
        IacCommand::Pulumi { export } => pulumi(&read_bounded(export)?)?,
    };
    parse::render_report(&report)
}

fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_NOFOLLOW);
    }
    let file = options
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    if !file
        .metadata()
        .with_context(|| format!("inspect {}", path.display()))?
        .is_file()
    {
        bail!("{} is not a regular file", path.display());
    }
    let mut bytes = Vec::new();
    file.take(parse::MAX_INPUT_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    parse::validate_input_size(bytes.len(), path.display())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn read_bounded_rejects_a_writerless_fifo() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("template.json");
        anyhow::ensure!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()?
                .success(),
            "could not create FIFO fixture"
        );
        anyhow::ensure!(read_bounded(&path).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn read_bounded_reads_a_regular_file() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("template.json");
        let expected: &[u8] = br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket"}}}"#;
        std::fs::write(&path, expected)?;
        let bytes = read_bounded(&path)?;
        anyhow::ensure!(bytes.as_slice() == expected, "returned bytes differ");
        Ok(())
    }

    #[test]
    fn read_bounded_enforces_the_size_boundary() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let sparse = |name: &str, len: u64| -> Result<std::path::PathBuf> {
            let path = directory.path().join(name);
            let file = std::fs::File::create(&path)?;
            file.set_len(len)?;
            Ok(path)
        };

        for (name, len) in [
            ("below-limit", parse::MAX_INPUT_BYTES.saturating_sub(1)),
            ("at-limit", parse::MAX_INPUT_BYTES),
        ] {
            let path = sparse(name, len)?;
            let bytes = read_bounded(&path)?;
            anyhow::ensure!(
                bytes.len() == usize::try_from(len)?,
                "wrong byte count for {name}: {}",
                bytes.len()
            );
            anyhow::ensure!(
                bytes.iter().all(|byte| *byte == 0),
                "returned bytes differ for {name}"
            );
        }

        let path = sparse("over-limit", parse::MAX_INPUT_BYTES.saturating_add(1))?;
        let error = match read_bounded(&path) {
            Ok(_) => anyhow::bail!("one byte over the limit was accepted"),
            Err(error) => error,
        };
        anyhow::ensure!(
            error.to_string().contains("larger than 64 MiB"),
            "unexpected error: {error}"
        );
        Ok(())
    }
}
