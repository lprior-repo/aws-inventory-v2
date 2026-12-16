//! `aws-inventory deployed`: copies the export rows the shared deployment rule
//! calls deployed resources and reports how every other row was counted.
//!
//! A row whose record body cannot be decoded, or that the evidence pass or
//! the rule cannot read, is counted `unreadable` and never exported, exactly
//! as the desktop estate counts it; only a damaged export file (header, item
//! framing or row CBOR) aborts the run.

use anyhow::{Context, Result, anyhow, ensure};
use inventory_core::catalog::Catalog;
use inventory_deployment::{Deployment, Evidence, Stored};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, Write},
    path::Path,
};

const MAX_ITEM: usize = 67_174_400;

#[derive(Deserialize)]
struct Header {
    artifact: String,
    version: u8,
    projection: String,
    catalog_digest: String,
}

#[derive(Deserialize)]
struct Row {
    account: String,
    region: String,
    kind: String,
    id: String,
    record_cbor_hex: String,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
    unclassified_kinds: BTreeMap<String, u64>,
    unreadable: u64,
    unreadable_kinds: BTreeMap<String, u64>,
}

/// Account, Region, kind and id of one export row.
type RowId = [String; 4];

/// The evidence the classification pass reads, and the rows whose evidence
/// could not be read.
#[derive(Default)]
struct Observed {
    evidence: Evidence,
    unreadable: Vec<RowId>,
}

pub(super) fn run(input: &Path, catalog_path: &Path) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = base16ct::lower::encode_string(&Sha256::digest(&bytes));
    let catalog = Catalog::borrow(&bytes)?;
    let mut input = open_export(input)?;
    let observed = snapshot_evidence(&mut input, catalog, &digest)?;
    input.rewind()?;
    write_verified_export(input, io::stdout().lock(), catalog, &observed, &digest)
}

fn open_export(input: &Path) -> Result<BufReader<File>> {
    let file = File::open(input).with_context(|| format!("opening {}", input.display()))?;
    Ok(BufReader::new(file))
}

struct Framed<R> {
    inner: R,
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl<R: Read> Framed<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            bytes: Vec::new(),
            limit: MAX_ITEM,
            exceeded: false,
        }
    }

    #[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Record, Value};
    use serde_json::json;
    use std::io::Cursor;

    fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        ciborium::ser::into_writer(value, &mut bytes).map_err(|error| anyhow!("encode: {error}"))?;
        Ok(bytes)
    }

    fn header(version: u8) -> Vec<u8> {
        encode(&json!({
            "artifact": "aws-inventory.native-export",
            "version": version,
            "mode": "snapshot",
            "projection": "records",
            "consistency": "snapshot",
            "contract": "contract",
            "catalog_digest": "test",
            "query": {},
            "record_format": "inventory-cbor-v1-hex"
        }))
        .expect("header encodes")
    }

    #[test]
    fn decode_reuses_the_buffer_without_exposing_prior_bytes() -> Result<()> {
        let mut scratch = Vec::new();
        assert_eq!(record_bytes("01020304", &mut scratch)?, [1, 2, 3, 4]);
        let buffer = scratch.as_ptr();
        assert!(record_bytes("ff0", &mut scratch).is_err());
        assert_eq!(record_bytes("ff", &mut scratch)?, [255]);
        assert_eq!(scratch.as_ptr(), buffer);
        Ok(())
    }

    fn map(entries: Vec<(&str, Value)>) -> Value {
        Value::Map(
            entries
                .into_iter()
                .map(|(name, value)| (Key::Name(name.to_owned()), value))
                .collect(),
        )
    }

    fn row_item(
        kind: &str,
        id: &str,
        record_cbor_hex: &str,
        extra: Option<(&str, &str)>,
    ) -> Result<Vec<u8>> {
        let mut row = json!({
            "account": "000000000000",
            "region": "us-east-1",
            "kind": kind,
            "id": id,
            "record_cbor_hex": record_cbor_hex,
        });
        if let Some((key, value)) = extra {
            row[key] = json!(value);
        }
        encode(&row)
    }

    fn export(rows: &[(&str, &str, Value)]) -> Result<(Vec<u8>, Vec<Vec<u8>>)> {
        let mut source = header(2);
        let mut items = Vec::with_capacity(rows.len());
        for (kind, id, value) in rows {
            let record = Record::encode(value)?;
            let item = row_item(
                kind,
                id,
                &base16ct::lower::encode_string(record.as_bytes()),
                None,
            )?;
            source.extend_from_slice(&item);
            items.push(item);
        }
        Ok((source, items))
    }

    fn selected(items: &[Vec<u8>], indices: &[usize]) -> Vec<u8> {
        indices
            .iter()
            .filter_map(|index| items.get(*index))
            .flatten()
            .copied()
            .collect()
    }

    fn run_export(source: &[u8], digest: &str) -> Result<(Counts, Vec<u8>)> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let observed = snapshot_evidence(source, catalog, digest)?;
        let mut output = Vec::new();
        let counts = write_verified_export(source, &mut output, catalog, &observed, digest)?;
        Ok((counts, output))
    }

    #[test]
    fn late_fatal_row_never_publishes_valid_prefix() -> Result<()> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let (mut source, _) = export(&[("AWS::S3::Bucket", "early-bucket", map(vec![]))])?;
        for _ in 0..128 {
            let row = row_item("AWS::S3::Bucket", "early-bucket", "00", None)?;
            source.extend_from_slice(&row);
        }
        assert!(source.len() > 8 * 1024);
        let evidence = snapshot_evidence(source.as_slice(), catalog, "test")?;
        source.push(0xf5);
        let mut output = Vec::new();
        let result =
            write_verified_export(source.as_slice(), &mut output, catalog, &evidence, "test");
        assert!(result.is_err());
        assert!(output.is_empty(), "fatal export leaked selected bytes");
        Ok(())
    }

    #[test]
    fn rejects_wrong_versions_malformed_and_oversize_items() -> Result<()> {
        let (rows, _) = export(&[("AWS::S3::Bucket", "bucket", map(vec![]))])?;
        let row = row_item("AWS::S3::Bucket", "bucket", "00", None)?;
        assert!(run_export(&[], "test").is_err());
        let mut old = header(1);
        old.extend_from_slice(&row);
        assert!(run_export(&old, "test").is_err());
        let mut truncated = header(2);
        truncated.extend_from_slice(&rows[header(2).len()..header(2).len() + 1]);
        assert!(run_export(&truncated, "test").is_err());
        let mut trailing = rows.clone();
        trailing.push(0xff);
        assert!(run_export(&trailing, "test").is_err());
        let big = encode(&json!({"artifact": "a".repeat(100)}))?;
        let mut framed = Framed::with_limit(Cursor::new(big), 4);
        assert!(framed.item::<serde_json::Value>().is_err());
        Ok(())
    }

    #[test]
    fn preserves_original_ecr_repository_order_and_omits_templates() -> Result<()> {
        let first = "arn:aws:ecr:us-east-1:000000000000:repository/z-first";
        let second = "arn:aws:ecr:us-east-1:000000000000:repository/a-last";
        let kind = "AWS::ECR::Repository";
        let row = |id: &str| map(vec![("RepositoryArn", Value::Text(id.to_owned()))]);
        let (source, items) = export(&[
            (kind, first, row(first)),
            (
                "AWS::ECR::RepositoryCreationTemplate",
                "example",
                map(vec![]),
            ),
            (kind, second, row(second)),
        ])?;
        let (counts, output) = run_export(&source, "test")?;
        assert_eq!(output, selected(&items, &[0, 2]));
        assert_eq!(counts.deployed, 2);
        assert_eq!(
            counts
                .unclassified_kinds
                .get("AWS::ECR::RepositoryCreationTemplate"),
            Some(&1)
        );
        Ok(())
    }

    #[test]
    fn default_vpc_parts_are_excluded_even_when_listed_before_their_vpc() -> Result<()> {
        let attached = |vpc: &str| {
            map(vec![(
                "Attachments",
                Value::List(vec![map(vec![("VpcId", Value::Text(vpc.to_owned()))])]),
            )])
        };
        let vpc = |id: &str, default| {
            map(vec![
                ("VpcId", Value::Text(id.to_owned())),
                ("IsDefault", Value::Bool(default)),
            ])
        };
        let (source, items) = export(&[
            (
                "AWS::EC2::InternetGateway",
                "igw-default",
                attached("vpc-default"),
            ),
            ("AWS::EC2::InternetGateway", "igw-app", attached("vpc-app")),
            ("AWS::EC2::VPC", "vpc-default", vpc("vpc-default", true)),
            ("AWS::EC2::VPC", "vpc-app", vpc("vpc-app", false)),
        ])?;
        let (counts, output) = run_export(&source, "test")?;
        assert_eq!((counts.deployed, counts.excluded), (2, 2));
        assert_eq!(output, selected(&items, &[1, 3]));
        Ok(())
    }

    #[test]
    fn exports_deployed_rows_verbatim_and_counts_the_rest() -> Result<()> {
        let (mut source, items) = export(&[
            (
                "AWS::EC2::VPC",
                "vpc-created",
                map(vec![("IsDefault", Value::Bool(false))]),
            ),
            (
                "AWS::ApiOnly::Ec2AccountAttribute",
                "account-limit",
                map(vec![]),
            ),
            ("AWS::Fictional::Resource", "unknown-kind", map(vec![])),
            ("AWS::S3::Bucket", "bucket-created", map(vec![])),
        ])?;
        let record = Record::encode(&map(vec![]))?;
        let extra = row_item(
            "AWS::S3::Bucket",
            "bucket-created",
            &base16ct::lower::encode_string(record.as_bytes()),
            Some(("unknown_future_field", "preserved")),
        )?;
        assert!(extra.len() > items[3].len());
        source.truncate(source.len() - items[3].len());
        source.extend_from_slice(&extra);
        let (counts, output) = run_export(&source, "test")?;
        assert_eq!(
            counts,
            Counts {
                deployed: 2,
                excluded: 1,
                unclassified: 1,
                unclassified_kinds: BTreeMap::from([("AWS::Fictional::Resource".to_owned(), 1)]),
                ..Counts::default()
            }
        );
        let mut expected = items[0].clone();
        expected.extend_from_slice(&extra);
        assert_eq!(output, expected);
        Ok(())
    }

    #[test]
    fn reads_the_producer_cbor_wire_shape() -> Result<()> {
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
        use inventory_read::StoredResource;
        let record = Record::encode(&map(vec![]))?;
        let resource = StoredResource {
            key: ResourceKey {
                account: AccountId::parse("000000000000")?,
                region: Region::parse("us-east-1")?,
                kind: Kind::parse("AWS::S3::Bucket")?,
                id: ResourceId::parse("bucket-created")?,
            },
            name: Some("bucket-created".into()),
            content_hash: record.content_hash(&inventory_core::record::Exclusions::none())?,
            record,
            first_seen_ms: 1,
            last_changed_ms: 1,
            tags: Vec::new(),
            tags_truncated: false,
            tag_observation: None,
        };
        let mut source = header(2);
        let item = encode(&resource)?;
        source.extend_from_slice(&item);
        let (counts, output) = run_export(&source, "test")?;
        assert_eq!(counts.deployed, 1);
        assert_eq!(output, item);
        Ok(())
    }

    #[test]
    fn rejects_an_export_written_with_another_catalog() -> Result<()> {
        let (source, _) = export(&[("AWS::S3::Bucket", "bucket-created", map(vec![]))])?;
        assert!(run_export(&source, "wrong-catalog").is_err());
        Ok(())
    }

    #[test]
    fn unreadable_records_are_counted_and_never_exported() -> Result<()> {
        let mut source = header(2);
        for (kind, id) in [
            ("AWS::Fictional::Resource", "x"),
            ("AWS::S3::Bucket", "y"),
            ("AWS::EC2::VPC", "vpc-broken"),
        ] {
            source.extend_from_slice(&row_item(kind, id, "zz", None)?);
        }
        let (counts, output) = run_export(&source, "test")?;
        assert_eq!(
            counts,
            Counts {
                unclassified: 1,
                unclassified_kinds: BTreeMap::from([("AWS::Fictional::Resource".to_owned(), 1)]),
                unreadable: 2,
                unreadable_kinds: BTreeMap::from([
                    ("AWS::EC2::VPC".to_owned(), 1),
                    ("AWS::S3::Bucket".to_owned(), 1),
                ]),
                ..Counts::default()
            }
        );
        assert!(output.is_empty());
        Ok(())
    }
}
