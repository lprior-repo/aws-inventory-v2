use anyhow::Result;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_read::{
    Cursor, ExportMode, ExportOptions, ExportProjection, PageBudget, ReaderOptions,
};
use std::time::Duration;

use crate::cli::{ReadCommand, ReadConnectionArgs, ReadMode, ReadProjection, ReadSourceArgs};

pub(super) fn connection_args(command: &ReadCommand) -> &ReadConnectionArgs {
    match command {
        ReadCommand::Freshness { connection, .. } => connection,
        ReadCommand::Get(value) => &value.connection,
        ReadCommand::Page(value) => &value.source.connection,
        ReadCommand::Export(value) => &value.source.connection,
    }
}

pub(super) fn query_source_args(command: &ReadCommand) -> Option<&ReadSourceArgs> {
    match command {
        ReadCommand::Freshness { .. } | ReadCommand::Get(_) => None,
        ReadCommand::Page(value) => Some(&value.source),
        ReadCommand::Export(value) => Some(&value.source),
    }
}

pub(super) fn reader_options(connection: &ReadConnectionArgs) -> ReaderOptions {
    ReaderOptions {
        max_connections: connection.connections,
        acquire_timeout: Duration::from_millis(connection.acquire_timeout_ms),
        statement_timeout: Duration::from_millis(connection.statement_timeout_ms),
        max_snapshot_age: Duration::from_millis(connection.snapshot_max_age_ms),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FreshnessRequest {
    pub now_ms: i64,
    pub limit: usize,
    pub include_pending: bool,
}

pub(super) fn freshness_request(
    since_epoch: Duration,
    limit: u16,
    include_pending: bool,
) -> Result<FreshnessRequest> {
    freshness_request_from_millis(since_epoch.as_millis(), limit, include_pending)
}

pub(super) fn freshness_request_from_millis(
    now_ms: u128,
    limit: u16,
    include_pending: bool,
) -> Result<FreshnessRequest> {
    Ok(FreshnessRequest {
        now_ms: i64::try_from(now_ms)?,
        limit: usize::from(limit),
        include_pending,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GetRequest {
    pub key: ResourceKey,
    pub max_record_bytes: usize,
}

pub(super) fn get_request(
    account: AccountId,
    region: Region,
    kind: Kind,
    id: ResourceId,
    max_record_bytes: usize,
) -> GetRequest {
    GetRequest {
        key: ResourceKey {
            account,
            region,
            kind,
            id,
        },
        max_record_bytes,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PageRequest {
    pub after: Option<Cursor>,
    pub budget: PageBudget,
}

pub(super) fn page_budget(max_rows: u16, max_bytes: usize) -> PageBudget {
    PageBudget {
        max_rows,
        max_bytes,
    }
}

pub(super) fn page_request(
    after: Option<&str>,
    page_rows: u16,
    page_bytes: usize,
) -> Result<PageRequest> {
    let parsed_after = after.map(Cursor::parse).transpose()?;
    Ok(PageRequest {
        after: parsed_after,
        budget: page_budget(page_rows, page_bytes),
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ExportInput {
    pub mode: ReadMode,
    pub projection: ReadProjection,
    pub page_rows: u16,
    pub page_bytes: usize,
    pub max_rows: u64,
    pub max_bytes: u64,
    pub max_record_bytes: usize,
    pub resume: bool,
}

pub(super) fn export_mode(mode: ReadMode) -> ExportMode {
    match mode {
        ReadMode::Snapshot => ExportMode::Snapshot,
        ReadMode::Live => ExportMode::Live,
    }
}

pub(super) fn export_projection(projection: ReadProjection) -> ExportProjection {
    match projection {
        ReadProjection::Headers => ExportProjection::Headers,
        ReadProjection::Records => ExportProjection::Records,
    }
}

pub(super) fn export_options(input: ExportInput) -> ExportOptions {
    ExportOptions {
        mode: export_mode(input.mode),
        projection: export_projection(input.projection),
        page: page_budget(input.page_rows, input.page_bytes),
        max_rows: input.max_rows,
        max_bytes: input.max_bytes,
        max_record_bytes: input.max_record_bytes,
        resume: input.resume,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use anyhow::anyhow;
    use clap::Parser;
    use sha2::{Digest, Sha256};

    fn valid_cursor_token() -> Result<String> {
        let payload = serde_json::json!({
            "version": 1,
            "query": "0".repeat(64),
            "contract": "a".repeat(64),
            "snapshot": null,
            "after": {
                "account": "111111111111",
                "region": "us-east-1",
                "kind": "AWS::EC2::Instance",
                "id": "i-1234567890abcdef0"
            }
        });
        let bytes = serde_json::to_vec(&payload)?;
        let mut hash = Sha256::new();
        hash.update(b"inventory-read/cursor/v1\0");
        hash.update(&bytes);
        let checksum = base16ct::lower::encode_string(&hash.finalize());
        Ok(format!(
            "ir1.{}.{}",
            base16ct::lower::encode_string(&bytes),
            checksum
        ))
    }

    fn parse_read_command(args: &[&str]) -> Result<ReadCommand> {
        let parsed = Cli::try_parse_from(args.iter().copied())?;
        match parsed.command {
            Command::Read { command } => Ok(command),
            _ => Err(anyhow!("expected read subcommand")),
        }
    }

    #[test]
    fn reader_options_maps_connections_and_millisecond_durations() {
        let connection = ReadConnectionArgs {
            database_env: "INVENTORY_READER_DATABASE_URL".into(),
            connections: 8,
            acquire_timeout_ms: 2_500,
            statement_timeout_ms: 12_345,
            snapshot_max_age_ms: 90_000,
        };
        let options = reader_options(&connection);
        assert_eq!(options.max_connections, 8);
        assert_eq!(options.acquire_timeout, Duration::from_millis(2_500));
        assert_eq!(options.statement_timeout, Duration::from_millis(12_345));
        assert_eq!(options.max_snapshot_age, Duration::from_millis(90_000));
    }

    #[test]
    fn freshness_request_converts_timestamps_limits_and_rejects_i64_overflow() -> Result<()> {
        let typical = freshness_request(Duration::from_millis(1_700_000_000_123), 25, false)?;
        anyhow::ensure!(
            typical
                == FreshnessRequest {
                    now_ms: 1_700_000_000_123,
                    limit: 25,
                    include_pending: false,
                }
        );

        let zero = freshness_request(Duration::ZERO, u16::MAX, true)?;
        anyhow::ensure!(
            zero == FreshnessRequest {
                now_ms: 0,
                limit: usize::from(u16::MAX),
                include_pending: true,
            }
        );

        let max_valid = u128::try_from(i64::MAX)?;
        let at_limit = freshness_request_from_millis(max_valid, 1, false)?;
        anyhow::ensure!(
            at_limit
                == FreshnessRequest {
                    now_ms: i64::MAX,
                    limit: 1,
                    include_pending: false,
                }
        );

        let overflow = max_valid.saturating_add(1);
        anyhow::ensure!(freshness_request_from_millis(overflow, 1, false).is_err());
        anyhow::ensure!(freshness_request(Duration::MAX, 25, true).is_err());
        Ok(())
    }

    #[test]
    fn get_request_builds_resource_key_and_preserves_record_limit() -> Result<()> {
        let account = AccountId::parse("111111111111")?;
        let region = Region::parse("us-west-2")?;
        let kind = Kind::parse("AWS::EC2::Volume")?;
        let id = ResourceId::parse("vol-0123456789abcdef0")?;

        let request = get_request(
            account.clone(),
            region.clone(),
            kind.clone(),
            id.clone(),
            4_194_304,
        );
        anyhow::ensure!(
            request
                == GetRequest {
                    key: ResourceKey {
                        account,
                        region,
                        kind,
                        id,
                    },
                    max_record_bytes: 4_194_304,
                }
        );
        Ok(())
    }

    #[test]
    fn page_request_handles_absent_valid_and_invalid_cursors() -> Result<()> {
        let without_cursor = page_request(None, 256, 1_048_576)?;
        anyhow::ensure!(
            without_cursor
                == PageRequest {
                    after: None,
                    budget: PageBudget {
                        max_rows: 256,
                        max_bytes: 1_048_576,
                    },
                }
        );

        let token = valid_cursor_token()?;
        let expected_cursor = Cursor::parse(&token)?;
        let with_cursor = page_request(Some(&token), 64, 32_768)?;
        anyhow::ensure!(
            with_cursor
                == PageRequest {
                    after: Some(expected_cursor),
                    budget: page_budget(64, 32_768),
                }
        );

        for malformed in ["", "bad-cursor", "ir1.zz.00"] {
            anyhow::ensure!(page_request(Some(malformed), 64, 32_768).is_err());
        }
        Ok(())
    }

    #[test]
    fn export_options_maps_modes_projections_budgets_and_resume_flag() -> Result<()> {
        anyhow::ensure!(export_mode(ReadMode::Snapshot) == ExportMode::Snapshot);
        anyhow::ensure!(export_mode(ReadMode::Live) == ExportMode::Live);
        anyhow::ensure!(export_projection(ReadProjection::Headers) == ExportProjection::Headers);
        anyhow::ensure!(export_projection(ReadProjection::Records) == ExportProjection::Records);

        let snapshot = export_options(ExportInput {
            mode: ReadMode::Snapshot,
            projection: ReadProjection::Headers,
            page_rows: 256,
            page_bytes: 1_048_576,
            max_rows: 10_000_000,
            max_bytes: 1_099_511_627_776,
            max_record_bytes: 16_777_216,
            resume: false,
        });
        anyhow::ensure!(snapshot.mode == ExportMode::Snapshot);
        anyhow::ensure!(snapshot.projection == ExportProjection::Headers);
        anyhow::ensure!(
            snapshot.page
                == PageBudget {
                    max_rows: 256,
                    max_bytes: 1_048_576,
                }
        );
        anyhow::ensure!(snapshot.max_rows == 10_000_000);
        anyhow::ensure!(snapshot.max_bytes == 1_099_511_627_776);
        anyhow::ensure!(snapshot.max_record_bytes == 16_777_216);
        anyhow::ensure!(!snapshot.resume);
        let validated_snapshot = snapshot.validate()?;
        anyhow::ensure!(validated_snapshot.mode == ExportMode::Snapshot);

        let live = export_options(ExportInput {
            mode: ReadMode::Live,
            projection: ReadProjection::Records,
            page_rows: 128,
            page_bytes: 65_536,
            max_rows: 500,
            max_bytes: 524_288,
            max_record_bytes: 8_192,
            resume: true,
        });
        anyhow::ensure!(live.mode == ExportMode::Live);
        anyhow::ensure!(live.projection == ExportProjection::Records);
        anyhow::ensure!(
            live.page
                == PageBudget {
                    max_rows: 128,
                    max_bytes: 65_536,
                }
        );
        anyhow::ensure!(live.max_rows == 500);
        anyhow::ensure!(live.max_bytes == 524_288);
        anyhow::ensure!(live.max_record_bytes == 8_192);
        anyhow::ensure!(live.resume);
        let validated_live = live.validate()?;
        anyhow::ensure!(validated_live.resume);
        Ok(())
    }

    #[test]
    fn command_extractors_return_connection_and_optional_query_source() -> Result<()> {
        let freshness = parse_read_command(&[
            "aws-inventory",
            "read",
            "freshness",
            "--database-env",
            "FRESH_DB",
            "--connections",
            "4",
        ])?;
        anyhow::ensure!(connection_args(&freshness).database_env == "FRESH_DB");
        anyhow::ensure!(connection_args(&freshness).connections == 4);
        anyhow::ensure!(query_source_args(&freshness).is_none());

        let get = parse_read_command(&[
            "aws-inventory",
            "read",
            "get",
            "--database-env",
            "GET_DB",
            "--account",
            "111111111111",
            "--region",
            "us-east-1",
            "--kind",
            "AWS::EC2::Instance",
            "--id",
            "i-123",
        ])?;
        anyhow::ensure!(connection_args(&get).database_env == "GET_DB");
        anyhow::ensure!(query_source_args(&get).is_none());

        let page = parse_read_command(&[
            "aws-inventory",
            "read",
            "page",
            "--database-env",
            "PAGE_DB",
            "--account",
            "111111111111",
        ])?;
        anyhow::ensure!(connection_args(&page).database_env == "PAGE_DB");
        let Some(page_source) = query_source_args(&page) else {
            return Err(anyhow!("expected page query source"));
        };
        anyhow::ensure!(page_source.account.as_deref() == Some("111111111111"));

        let export = parse_read_command(&[
            "aws-inventory",
            "read",
            "export",
            "--database-env",
            "EXPORT_DB",
            "--output",
            "inventory.cbor",
            "--region",
            "us-west-2",
        ])?;
        anyhow::ensure!(connection_args(&export).database_env == "EXPORT_DB");
        let Some(export_source) = query_source_args(&export) else {
            return Err(anyhow!("expected export query source"));
        };
        anyhow::ensure!(export_source.region.as_deref() == Some("us-west-2"));
        Ok(())
    }
}
