use std::{error::Error, fs};
use tokio::process::Command;

#[path = "asof_sql_cli/fixture.rs"]
mod fixture;

struct LocalHistory {
    directory: tempfile::TempDir,
    catalog: inventory_core::catalog::runtime::RuntimeCatalog<'static>,
}

impl LocalHistory {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            directory: tempfile::tempdir()?,
            catalog: inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(
                fixture::CATALOG,
            )?,
        })
    }

    fn write_snapshot(
        &self,
        file: &str,
        timestamp_ms: i64,
        id: &str,
    ) -> Result<(), Box<dyn Error>> {
        let record = fixture::record_with_name(&self.catalog, fixture::KNOWN_KIND, id)?;
        let resources = [fixture::InventoryRow {
            kind: fixture::KNOWN_KIND,
            id,
            record: &record,
        }];
        let bytes = fixture::snapshot(&self.catalog, timestamp_ms, &resources)?;
        fs::write(self.directory.path().join(file), bytes)?;
        Ok(())
    }

    fn command(&self, timestamp_ms: &str, offset: &str) -> Result<Command, Box<dyn Error>> {
        self.command_with_local_history(timestamp_ms, offset, true)
    }

    fn command_with_local_history(
        &self,
        timestamp_ms: &str,
        offset: &str,
        local_history: bool,
    ) -> Result<Command, Box<dyn Error>> {
        let directory = self
            .directory
            .path()
            .to_str()
            .ok_or_else(|| std::io::Error::other("temporary history path is not UTF-8"))?;
        let mut args = vec![
            "sql",
            "--history-dir",
            directory,
            "--as-of-local-ms",
            timestamp_ms,
            "--timezone-offset-seconds",
            offset,
        ];
        if local_history {
            args.push("--local-history");
        }
        args.push("SELECT id FROM resources ORDER BY id");
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
        command.args(args).env("RUST_LOG", "off");
        Ok(command)
    }
}

#[tokio::test]
async fn caller_selected_as_of_cli_recovers_deleted_resource_after_no_prior_revision()
-> Result<(), Box<dyn Error>> {
    let history = LocalHistory::new()?;
    history.write_snapshot("a.snap", 10_000_000, "deleted-resource")?;
    history.write_snapshot("b.snap", 20_000_000, "current-resource")?;
    let no_opt_in = history
        .command_with_local_history("15000000", "0", false)?
        .output()
        .await?;
    check!(
        !no_opt_in.status.success(),
        "local history query succeeded without explicit opt-in"
    );
    check!(
        no_opt_in.stdout.is_empty(),
        "missing opt-in wrote query output"
    );
    let prior = history.command("15000000", "0")?.output().await?;
    check!(
        prior.status.success(),
        "{}",
        String::from_utf8_lossy(&prior.stderr)
    );
    let prior_output = String::from_utf8(prior.stdout)?;
    let rows = prior_output
        .lines()
        .filter(|line| line.contains("deleted-resource") || line.contains("current-resource"))
        .collect::<Vec<_>>();
    check_eq!(rows, vec!["deleted-resource"]);
    check!(
        prior_output.contains("local_file_id=1 snapshot_time_ms=10000000"),
        "selected revision provenance incorrect"
    );
    check!(
        prior_output.contains("coverage=Complete"),
        "selected revision coverage missing"
    );
    check!(
        prior_output.contains("source_set=caller-selected-local-files"),
        "source set not labeled"
    );
    check!(
        prior_output.contains("complete_generation_roster=false"),
        "caller-selected history was overstated"
    );
    let unavailable = history.command("9999000", "0")?.output().await?;
    check!(
        !unavailable.status.success(),
        "no-prior local selection unexpectedly succeeded"
    );
    check!(
        unavailable.stdout.is_empty(),
        "missing selection wrote a partial result"
    );
    check!(
        String::from_utf8(unavailable.stderr)?.contains("caller-selected local file set"),
        "unavailability was not scoped to selected files"
    );
    let recovered = history.command("15000000", "0")?.output().await?;
    check!(
        recovered.status.success(),
        "{}",
        String::from_utf8_lossy(&recovered.stderr)
    );
    check!(
        String::from_utf8(recovered.stdout)?.contains("deleted-resource"),
        "recovery reused stale absence"
    );
    Ok(())
}

#[tokio::test]
async fn caller_selected_as_of_cli_normalizes_offsets_and_fails_closed_on_corruption()
-> Result<(), Box<dyn Error>> {
    let history = LocalHistory::new()?;
    history.write_snapshot("a.snap", 10_000_000, "earlier")?;
    history.write_snapshot("b.snap", 20_000_000, "selected")?;
    let utc = history.command("15000000", "0")?.output().await?;
    let equivalent = history.command("18600000", "3600")?.output().await?;
    check!(
        utc.status.success() && equivalent.status.success(),
        "offset-equivalent requests must succeed"
    );
    let utc_output = String::from_utf8(utc.stdout)?;
    check_eq!(String::from_utf8(equivalent.stdout)?, utc_output.clone());
    let negative = history.command("11400000", "-3600")?.output().await?;
    check!(
        negative.status.success(),
        "negative-offset request must succeed"
    );
    check_eq!(String::from_utf8(negative.stdout)?, utc_output);
    fs::write(
        history.directory.path().join("b.snap"),
        b"corrupt after successful query",
    )?;
    let corrupt = history.command("25000000", "0")?.output().await?;
    check!(
        !corrupt.status.success(),
        "corrupt selected file must fail closed"
    );
    check!(corrupt.stdout.is_empty(), "corruption wrote query rows");
    check!(
        String::from_utf8_lossy(&corrupt.stderr).contains("invalid CBOR directory"),
        "corruption diagnostic missing: {}",
        String::from_utf8_lossy(&corrupt.stderr)
    );
    Ok(())
}

#[tokio::test]
async fn negative_offset_cli_uses_utc_epoch_retention() -> Result<(), Box<dyn Error>> {
    let history = LocalHistory::new()?;
    history.write_snapshot("a.snap", 1_000_000, "epoch-prior")?;
    let utc = history.command("5000000", "0")?.output().await?;
    let negative = history.command("1400000", "-3600")?.output().await?;
    check!(
        utc.status.success(),
        "UTC request failed: {}",
        String::from_utf8_lossy(&utc.stderr)
    );
    check!(
        negative.status.success(),
        "negative-offset request failed: {}",
        String::from_utf8_lossy(&negative.stderr)
    );
    let utc_output = String::from_utf8(utc.stdout)?;
    check_eq!(String::from_utf8(negative.stdout)?, utc_output.clone());
    check!(
        utc_output.contains("local_file_id=1 snapshot_time_ms=1000000"),
        "UTC-epoch retention excluded the prior snapshot"
    );
    check!(
        utc_output.contains("epoch-prior"),
        "selected prior resource missing"
    );
    Ok(())
}

#[tokio::test]
async fn equivalent_offset_cli_requests_cross_local_date_boundary() -> Result<(), Box<dyn Error>> {
    let history = LocalHistory::new()?;
    history.write_snapshot("a.snap", 1_704_067_200_000, "date-crossing")?;
    let utc = history.command("1704069000000", "0")?.output().await?;
    let previous_local_date = history.command("1704065400000", "-3600")?.output().await?;
    let next_local_time = history.command("1704072600000", "3600")?.output().await?;
    check!(
        utc.status.success(),
        "UTC request failed: {}",
        String::from_utf8_lossy(&utc.stderr)
    );
    check!(
        previous_local_date.status.success(),
        "previous-local-date request failed: {}",
        String::from_utf8_lossy(&previous_local_date.stderr)
    );
    check!(
        next_local_time.status.success(),
        "positive-offset request failed: {}",
        String::from_utf8_lossy(&next_local_time.stderr)
    );
    let utc_output = String::from_utf8(utc.stdout)?;
    check_eq!(
        String::from_utf8(previous_local_date.stdout)?,
        utc_output.clone()
    );
    check_eq!(
        String::from_utf8(next_local_time.stdout)?,
        utc_output.clone()
    );
    check!(
        utc_output.contains("snapshot_time_ms=1704067200000"),
        "date-crossing request selected the wrong revision"
    );
    Ok(())
}
