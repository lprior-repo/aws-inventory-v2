use anyhow::{Result, ensure};
use inventory_read::{QuerySpec, TagSpec};
use std::path::Path;

use crate::cli::ReadSourceArgs;

pub(super) const MAX_QUERY_FILE_BYTES: usize = 65_536;
pub(super) const QUERY_FILE_READ_LIMIT: u64 = 65_537;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum QuerySource<'a> {
    File(&'a Path),
    Inline(QuerySpec),
}

pub(super) fn resolve_query_source(options: &ReadSourceArgs) -> Result<QuerySource<'_>> {
    if let Some(path) = options.query_file.as_deref() {
        ensure_query_file_exclusive(options)?;
        return Ok(QuerySource::File(path));
    }
    Ok(QuerySource::Inline(inline_query_spec(options)))
}

pub(super) fn ensure_query_file_exclusive(options: &ReadSourceArgs) -> Result<()> {
    ensure!(
        options.account.is_none()
            && options.region.is_none()
            && options.kind.is_none()
            && options.text.is_none()
            && options.tag_key.is_none()
            && options.tag_value.is_none()
            && options.changed_since_ms.is_none()
            && options.changed_before_ms.is_none(),
        "query-file is mutually exclusive with inline filter flags"
    );
    Ok(())
}

pub(super) fn parse_query_file_bytes(bytes: &[u8]) -> Result<QuerySpec> {
    ensure!(
        bytes.len() <= MAX_QUERY_FILE_BYTES,
        "query file exceeds 64 KiB"
    );
    Ok(toml::from_str(std::str::from_utf8(bytes)?)?)
}

pub(super) fn inline_query_spec(options: &ReadSourceArgs) -> QuerySpec {
    QuerySpec {
        account: options.account.clone(),
        region: options.region.clone(),
        kind: options.kind.clone(),
        text: options.text.clone(),
        tag: options.tag_key.as_ref().map(|key| TagSpec {
            key: key.clone(),
            value: options.tag_value.clone(),
        }),
        changed_since_ms: options.changed_since_ms,
        changed_before_ms: options.changed_before_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ReadConnectionArgs;
    use anyhow::anyhow;
    use std::path::PathBuf;

    fn empty_source() -> ReadSourceArgs {
        ReadSourceArgs {
            connection: ReadConnectionArgs {
                database_env: "INVENTORY_READER_DATABASE_URL".into(),
                connections: 2,
                acquire_timeout_ms: 5_000,
                statement_timeout_ms: 5_000,
                snapshot_max_age_ms: 60_000,
            },
            query_file: None,
            account: None,
            region: None,
            kind: None,
            text: None,
            tag_key: None,
            tag_value: None,
            changed_since_ms: None,
            changed_before_ms: None,
        }
    }

    #[test]
    fn resolve_query_source_selects_file_when_inline_flags_are_absent() -> Result<()> {
        let mut source = empty_source();
        source.query_file = Some(PathBuf::from("queries/prod.toml"));
        let resolved = resolve_query_source(&source)?;
        ensure!(resolved == QuerySource::File(Path::new("queries/prod.toml")));
        Ok(())
    }

    #[test]
    fn query_file_is_mutually_exclusive_with_every_inline_filter_flag() -> Result<()> {
        let mut cases: Vec<(&str, ReadSourceArgs)> = Vec::new();

        let mut account = empty_source();
        account.query_file = Some(PathBuf::from("query.toml"));
        account.account = Some("111111111111".into());
        cases.push(("account", account));

        let mut region = empty_source();
        region.query_file = Some(PathBuf::from("query.toml"));
        region.region = Some("us-east-1".into());
        cases.push(("region", region));

        let mut kind = empty_source();
        kind.query_file = Some(PathBuf::from("query.toml"));
        kind.kind = Some("AWS::EC2::Instance".into());
        cases.push(("kind", kind));

        let mut text = empty_source();
        text.query_file = Some(PathBuf::from("query.toml"));
        text.text = Some("web".into());
        cases.push(("text", text));

        let mut tag_key = empty_source();
        tag_key.query_file = Some(PathBuf::from("query.toml"));
        tag_key.tag_key = Some("env".into());
        cases.push(("tag_key", tag_key));

        let mut tag_value = empty_source();
        tag_value.query_file = Some(PathBuf::from("query.toml"));
        tag_value.tag_value = Some("prod".into());
        cases.push(("tag_value", tag_value));

        let mut changed_since = empty_source();
        changed_since.query_file = Some(PathBuf::from("query.toml"));
        changed_since.changed_since_ms = Some(1_000);
        cases.push(("changed_since_ms", changed_since));

        let mut changed_before = empty_source();
        changed_before.query_file = Some(PathBuf::from("query.toml"));
        changed_before.changed_before_ms = Some(2_000);
        cases.push(("changed_before_ms", changed_before));

        for (label, source) in cases {
            let Err(error) = resolve_query_source(&source) else {
                return Err(anyhow!("expected mutual-exclusion error for {label}"));
            };
            ensure!(
                error
                    .to_string()
                    .contains("query-file is mutually exclusive with inline filter flags"),
                "unexpected error for {label}: {error}"
            );
        }
        Ok(())
    }

    #[test]
    fn parse_query_file_bytes_accepts_empty_and_exact_64_kib_limit() -> Result<()> {
        ensure!(parse_query_file_bytes(b"")? == QuerySpec::default());

        let mut exact = b"account = \"111111111111\"\n".to_vec();
        exact.resize(MAX_QUERY_FILE_BYTES, b' ');
        let parsed = parse_query_file_bytes(&exact)?;
        ensure!(
            parsed
                == QuerySpec {
                    account: Some("111111111111".into()),
                    ..QuerySpec::default()
                }
        );
        Ok(())
    }

    #[test]
    fn parse_query_file_bytes_rejects_oversized_input_before_utf8_decoding() -> Result<()> {
        let oversized_ascii = vec![b' '; MAX_QUERY_FILE_BYTES.saturating_add(1)];
        let Err(error) = parse_query_file_bytes(&oversized_ascii) else {
            return Err(anyhow!("expected oversized ASCII query file error"));
        };
        ensure!(error.to_string().contains("query file exceeds 64 KiB"));

        let oversized_binary = vec![0xFF; MAX_QUERY_FILE_BYTES.saturating_add(1)];
        let Err(failed_error) = parse_query_file_bytes(&oversized_binary) else {
            return Err(anyhow!("expected oversized binary query file error"));
        };
        ensure!(
            failed_error
                .to_string()
                .contains("query file exceeds 64 KiB")
        );
        Ok(())
    }

    #[test]
    fn parse_query_file_bytes_rejects_invalid_utf8_and_invalid_toml() -> Result<()> {
        let Err(utf8_error) = parse_query_file_bytes(&[0xFF, 0xFE, 0xFD]) else {
            return Err(anyhow!("expected UTF-8 error"));
        };
        ensure!(!utf8_error.to_string().contains("query file exceeds 64 KiB"));

        for invalid in [
            b"account = [".as_slice(),
            b"unknown_field = \"nope\"".as_slice(),
            b"[tag]\nkey = \"env\"\nextra = \"nope\"\n".as_slice(),
            b"changed_since_ms = \"not-an-integer\"".as_slice(),
        ] {
            ensure!(parse_query_file_bytes(invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn parse_query_file_bytes_parses_full_and_key_only_tag_specs() -> Result<()> {
        let full = concat!(
            "account = \"111111111111\"\n",
            "region = \"us-east-1\"\n",
            "kind = \"AWS::EC2::Instance\"\n",
            "text = \"api-node\"\n",
            "changed_since_ms = 1000\n",
            "changed_before_ms = 2000\n",
            "[tag]\n",
            "key = \"env\"\n",
            "value = \"prod\"\n",
        );
        let parsed = parse_query_file_bytes(full.as_bytes())?;
        ensure!(
            parsed
                == QuerySpec {
                    account: Some("111111111111".into()),
                    region: Some("us-east-1".into()),
                    kind: Some("AWS::EC2::Instance".into()),
                    text: Some("api-node".into()),
                    tag: Some(TagSpec {
                        key: "env".into(),
                        value: Some("prod".into()),
                    }),
                    changed_since_ms: Some(1_000),
                    changed_before_ms: Some(2_000),
                }
        );

        let key_only = "[tag]\nkey = \"owner\"\n";
        let parsed_parsed = parse_query_file_bytes(key_only.as_bytes())?;
        ensure!(
            parsed_parsed
                == QuerySpec {
                    tag: Some(TagSpec {
                        key: "owner".into(),
                        value: None,
                    }),
                    ..QuerySpec::default()
                }
        );
        Ok(())
    }

    #[test]
    fn inline_query_spec_maps_all_filters_and_tag_combinations() -> Result<()> {
        let empty = empty_source();
        ensure!(resolve_query_source(&empty)? == QuerySource::Inline(QuerySpec::default()));

        let mut full = empty_source();
        full.account = Some("222222222222".into());
        full.region = Some("eu-west-1".into());
        full.kind = Some("AWS::S3::Bucket".into());
        full.text = Some("logs".into());
        full.tag_key = Some("tier".into());
        full.tag_value = Some("gold".into());
        full.changed_since_ms = Some(10);
        full.changed_before_ms = Some(20);
        ensure!(
            resolve_query_source(&full)?
                == QuerySource::Inline(QuerySpec {
                    account: Some("222222222222".into()),
                    region: Some("eu-west-1".into()),
                    kind: Some("AWS::S3::Bucket".into()),
                    text: Some("logs".into()),
                    tag: Some(TagSpec {
                        key: "tier".into(),
                        value: Some("gold".into()),
                    }),
                    changed_since_ms: Some(10),
                    changed_before_ms: Some(20),
                })
        );

        let mut key_only = empty_source();
        key_only.tag_key = Some("team".into());
        ensure!(
            inline_query_spec(&key_only).tag
                == Some(TagSpec {
                    key: "team".into(),
                    value: None,
                })
        );

        let mut value_without_key = empty_source();
        value_without_key.tag_value = Some("orphan".into());
        ensure!(inline_query_spec(&value_without_key).tag.is_none());
        Ok(())
    }
}
