use super::{MAX_STATE_BYTES, StateFileEvidence, TerraformCoverage, classify_state_source};
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::Path;

#[must_use]
pub fn read_state_source(path: Option<&Path>) -> TerraformCoverage {
    let Some(present_path) = path else {
        return classify_state_source(StateFileEvidence::NotSupplied);
    };
    let file = match crate::input_file::open_leaf(present_path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return classify_state_source(StateFileEvidence::Absent);
        }
        Err(_) => return classify_state_source(StateFileEvidence::Unreadable),
    };
    match read_state_bytes(file) {
        Ok(bytes) => classify_state_source(StateFileEvidence::Readable(&bytes)),
        Err(_) => classify_state_source(StateFileEvidence::Unreadable),
    }
}

fn read_state_bytes(mut file: File) -> io::Result<Vec<u8>> {
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let limit = MAX_STATE_BYTES.saturating_add(1);
    let mut bytes = Vec::new();
    let mut target =
        usize::try_from(metadata.len()).map_or(limit, |len| len.saturating_add(1).min(limit));
    while bytes.len() < limit {
        let remaining = target.saturating_sub(bytes.len());
        bytes
            .try_reserve_exact(remaining)
            .map_err(io::Error::other)?;
        let count = u64::try_from(remaining).map_err(io::Error::other)?;
        if file.by_ref().take(count).read_to_end(&mut bytes)? < remaining {
            break;
        }
        target = target.saturating_mul(2).max(8192).min(limit);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iac::terraform_coverage::{CoverageFailure, UnobservedReason};
    use crate::iac::terraform_state::{TfResourceLookup, TfStateError};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new(case: &str) -> io::Result<Self> {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "assessment-terraform-coverage-{}-{stamp}-{case}",
                std::process::id()
            ));
            fs::create_dir(&root)?;
            Ok(Self(root))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("failed to remove Terraform coverage fixture: {error}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cannot_supply_state_evidence() -> io::Result<()> {
        let fixture = Fixture::new("symlink")?;
        let target = fixture.0.join("real.tfstate");
        fs::write(&target, b"{}")?;
        let path = fixture.0.join("state.tfstate");
        std::os::unix::fs::symlink(&target, &path)?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::ReadFailed)
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn writerless_fifo_is_not_state_evidence() -> io::Result<()> {
        let fixture = Fixture::new("fifo")?;
        let path = fixture.0.join("state.tfstate");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()?
                .success()
        );
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::ReadFailed)
        );
        Ok(())
    }

    #[test]
    fn filesystem_evidence_is_fresh_and_distinct() -> io::Result<()> {
        let fixture = Fixture::new("evidence")?;
        let path = fixture.0.join("state.tfstate");
        assert_eq!(
            read_state_source(None),
            TerraformCoverage::Unobserved(UnobservedReason::NotSupplied)
        );
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Unobserved(UnobservedReason::FileAbsent)
        );

        fs::write(
            &path,
            br#"{"version":4,"serial":7,"lineage":"disk-fixture","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets","provider":"hashicorp/aws","instances":[{"attributes":{"id":"disk-bucket"}}]}]}"#,
        )?;
        let accepted = read_state_source(Some(&path));
        assert!(matches!(
            &accepted,
            TerraformCoverage::Complete(state)
            if state.state().serial() == 7
                && state.state().lineage().as_str() == "disk-fixture"
                    && matches!(
                        state.lookup_resource("aws_s3_bucket.assets"),
                        TfResourceLookup::Managed(resource)
                            if resource.id().is_some_and(|id| id.as_str() == "disk-bucket")
                    )
        ));
        assert_eq!(read_state_source(Some(&path)), accepted);
        assert_eq!(
            read_state_source(Some(&fixture.0)),
            TerraformCoverage::Failed(CoverageFailure::ReadFailed)
        );
        #[cfg(unix)]
        assert_eq!(
            read_state_source(Some(&path.join("child.tfstate"))),
            TerraformCoverage::Failed(CoverageFailure::ReadFailed)
        );

        fs::write(&path, b"{")?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );

        fs::write(
            &path,
            br#"{"version":4,"serial":8,"lineage":"disk-fixture-b","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"assets","provider":"hashicorp/aws","instances":[{"attributes":{"id":"replacement-bucket"}}]}]}"#,
        )?;
        let replacement = read_state_source(Some(&path));
        assert!(matches!(
            &replacement,
            TerraformCoverage::Complete(state)
            if state.state().serial() == 8
                && state.state().lineage().as_str() == "disk-fixture-b"
                    && matches!(
                        state.lookup_resource("aws_s3_bucket.assets"),
                        TfResourceLookup::Managed(resource)
                            if resource.id().is_some_and(|id| id.as_str() == "replacement-bucket")
                    )
        ));
        assert_eq!(read_state_source(Some(&path)), replacement);

        fs::remove_file(&path)?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Unobserved(UnobservedReason::FileAbsent)
        );
        Ok(())
    }

    #[test]
    fn filesystem_byte_limit_uses_the_observed_extra_byte() -> io::Result<()> {
        let fixture = Fixture::new("byte-limit")?;
        let path = fixture.0.join("state.tfstate");
        let file = File::create(&path)?;
        let limit = u64::try_from(MAX_STATE_BYTES).map_err(io::Error::other)?;
        file.set_len(limit)?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );
        file.set_len(limit.saturating_add(1))?;
        assert_eq!(
            read_state_source(Some(&path)),
            TerraformCoverage::Failed(CoverageFailure::StateTooLarge {
                max_bytes: MAX_STATE_BYTES,
            })
        );
        Ok(())
    }
}
