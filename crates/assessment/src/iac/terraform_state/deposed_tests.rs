use super::{TfInstanceKey, TfMode, TfResourceLookup, TfStateError};
use crate::iac::terraform_coverage::{CoverageFailure, TerraformCoverage, read_state_source};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const ADDRESS: &str = "aws_item.b[0]";
const LINEAGE: &str = "deposed-replay";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "assessment-terraform-deposed-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&root)?;
        Ok(Self(root))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("failed to remove deposed state fixture: {error}");
        }
    }
}

fn capture(
    path: &Path,
    provider: &str,
    serial: u64,
    instances: &str,
) -> io::Result<TerraformCoverage> {
    fs::write(
        path,
        format!(
            r#"{{"version":4,"serial":{serial},"lineage":"{LINEAGE}","resources":[{{"mode":"managed","type":"aws_item","name":"b","provider":"provider[\"{provider}\"]","instances":[{instances}]}}]}}"#
        ),
    )?;
    Ok(read_state_source(Some(path)))
}

fn current_with_history(field: &str) -> String {
    format!(
        r#"{{"index_key":0,"deposed":"deadbeef","attributes":{{"id":"old-first"}}}},{{"index_key":0,"attributes":{{"id":"current"}}{field}}},{{"index_key":0,"deposed":"cafebabe","attributes":{{"id":"old-last"}}}}"#
    )
}

#[track_caller]
fn assert_current_capture(coverage: &TerraformCoverage, provider: &str, serial: u64) {
    assert!(
        matches!(coverage, TerraformCoverage::Complete(state)
            if state.state().version == 4
                && state.state().serial == serial
                && state.state().lineage == LINEAGE
                && matches!(state.state().resources.as_ref(), [first, current, last]
                    if [first, current, last].iter().all(|row| row.address == ADDRESS
                        && row.provider == provider
                        && row.resource_type == "aws_item"
                        && row.mode == TfMode::Managed
                        && row.instance_key == Some(TfInstanceKey::Index(0)))
                        && first.deposed.as_deref() == Some("deadbeef")
                        && first.id.as_deref() == Some("old-first")
                        && current.deposed.is_none()
                        && current.id.as_deref() == Some("current")
                        && last.deposed.as_deref() == Some("cafebabe")
                        && last.id.as_deref() == Some("old-last")
                        && state.lookup_resource(ADDRESS) == TfResourceLookup::Managed(current))),
        "{coverage:?}"
    );
}

#[test]
fn file_replay_normalizes_current_and_rejects_deposed_conflicts_for_both_registries()
-> io::Result<()> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("state.tfstate");
    let current_spellings = ["", r#", "deposed":"""#, r#", "deposed":null"#];

    for provider in [
        "registry.terraform.io/hashicorp/aws",
        "registry.opentofu.org/hashicorp/aws",
    ] {
        let accepted = capture(&path, provider, 7, &current_with_history(""))?;
        assert_current_capture(&accepted, provider, 7);
        for spelling in current_spellings {
            assert_eq!(
                capture(&path, provider, 7, &current_with_history(spelling))?,
                accepted,
                "{provider}: {spelling:?}"
            );
        }
        let invalid_identity =
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity));
        for first in current_spellings {
            for second in current_spellings {
                let duplicates = format!(r#"{{"index_key":0{first}}},{{"index_key":0{second}}}"#);
                assert_eq!(capture(&path, provider, 8, &duplicates)?, invalid_identity);
            }
        }
        let opaque = capture(
            &path,
            provider,
            8,
            r#"{"index_key":0,"deposed":"deadbeeG"}"#,
        )?;
        assert!(matches!(opaque, TerraformCoverage::Complete(state)
            if matches!(state.state().resources.as_ref(), [old]
                if old.deposed.as_deref() == Some("deadbeeG")
                    && old.address == ADDRESS
                    && state.lookup_resource(ADDRESS) == TfResourceLookup::Absent)));
        for instances in [
            r#"{"index_key":0,"deposed":"deadbeef"},{"index_key":0,"deposed":"deadbeef"}"#,
            r#"{"index_key":0,"deposed":"deadbee"}"#,
            r#"{"index_key":0,"deposed":"deadbeeGG"}"#,
        ] {
            assert_eq!(capture(&path, provider, 8, instances)?, invalid_identity);
        }
        for token in ["42", "false", "[]", "{}"] {
            let instances = current_with_history(&format!(r#", "deposed":{token}"#));
            assert_eq!(
                capture(&path, provider, 8, &instances)?,
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
                "{provider}: {token}"
            );
        }
        let recovered = capture(
            &path,
            provider,
            9,
            &current_with_history(r#", "deposed":null"#),
        )?;
        assert_current_capture(&recovered, provider, 9);
    }
    Ok(())
}
