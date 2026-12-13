//! `aws-inventory deployed`: copies the export rows the shared deployment rule
//! calls deployed resources and reports how every other row was counted.
//!
//! A row whose record body cannot be decoded, or that the evidence pass or
//! the rule cannot read, is counted `unreadable` and never exported, exactly
//! as the desktop estate counts it; only a damaged export file (header, line
//! framing or row JSON) aborts the run.

use anyhow::{Context, Result, anyhow, ensure};
use inventory_core::catalog::Catalog;
use inventory_deployment::{Deployment, Evidence, Stored};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write},
    path::Path,
};

const MAX_LINE: u64 = 67_108_864;

#[derive(Deserialize)]
struct Header<'a> {
    artifact: &'a str,
    version: u8,
    projection: &'a str,
    catalog_digest: &'a str,
}

#[derive(Deserialize)]
struct Row<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    /// Owned only when the export escaped a character of the id.
    #[serde(borrow)]
    id: std::borrow::Cow<'a, str>,
    record_cbor_hex: &'a str,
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

/// First pass: the VPCs, security groups, roles and key aliases the
/// second pass needs to tell AWS-created resources from the owner's.
fn snapshot_evidence(input: impl BufRead, catalog: Catalog<'_>, digest: &str) -> Result<Observed> {
    let mut observed = Observed::default();
    let mut unreadable = std::collections::BTreeSet::new();
    let mut scratch = Vec::new();
    for_each_row(input, digest, |row, _| {
        if Evidence::observes(row.kind) {
            let read = record_bytes(row.record_cbor_hex, &mut scratch)
                .ok()
                .is_some_and(|bytes| {
                    observed
                        .evidence
                        .observe(row.stored(bytes), catalog)
                        .is_ok()
                });
            if !read {
                unreadable.insert(row.identity().map(str::to_owned));
            }
        }
        Ok(())
    })?;
    observed.unreadable = unreadable.into_iter().collect();
    Ok(observed)
}

fn write_verified_export(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    let mut spool = tempfile::tempfile().context("opening deployed export staging file")?;
    let mut staged = BufWriter::new(&mut spool);
    let counts = select(input, &mut staged, catalog, observed, digest)?;
    staged.flush()?;
    drop(staged);
    spool.rewind()?;
    io::copy(&mut spool, &mut output)?;
    output.flush()?;
    Ok(counts)
}

fn select(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    observed: &Observed,
    digest: &str,
) -> Result<Counts> {
    let mut counts = Counts::default();
    let mut scratch = Vec::new();
    for_each_row(input, digest, |row, line| {
        let kind = row.kind;
        let deployment = if observed
            .unreadable
            .binary_search_by(|id| id.each_ref().map(String::as_str).cmp(&row.identity()))
            .is_ok()
        {
            None
        } else {
            classify(row, catalog, &observed.evidence, &mut scratch)
        };
        if deployment == Some(Deployment::Deployed) {
            output.write_all(line)?;
        }
        counts.record(kind, deployment)
    })?;
    Ok(counts)
}

impl Counts {
    /// Counts one row; `None` means it could not be read.
    fn record(&mut self, kind: &str, deployment: Option<Deployment>) -> Result<()> {
        let (total, kinds) = match deployment {
            Some(Deployment::Deployed) => return bump(&mut self.deployed),
            Some(Deployment::Excluded) => return bump(&mut self.excluded),
            Some(Deployment::Unclassified) => {
                (&mut self.unclassified, &mut self.unclassified_kinds)
            }
            None => (&mut self.unreadable, &mut self.unreadable_kinds),
        };
        if let Some(count) = kinds.get_mut(kind) {
            bump(count)?;
        } else {
            kinds.insert(kind.to_owned(), 1);
        }
        bump(total)
    }
}

fn bump(count: &mut u64) -> Result<()> {
    *count = count
        .checked_add(1)
        .context("inventory row count overflow")?;
    Ok(())
}

fn for_each_row(
    mut input: impl BufRead,
    digest: &str,
    mut each: impl FnMut(Row<'_>, &[u8]) -> Result<()>,
) -> Result<()> {
    let mut line = Vec::new();
    ensure!(read_line(&mut input, &mut line)?, "missing export header");
    check_header(&line, digest)?;
    while read_line(&mut input, &mut line)? {
        let row: Row<'_> = serde_json::from_slice(&line)?;
        each(row, &line)?;
    }
    Ok(())
}

fn check_header(line: &[u8], digest: &str) -> Result<()> {
    let header: Header<'_> = serde_json::from_slice(line)?;
    ensure!(
        header.artifact == "aws-inventory.native-export"
            && header.version == 1
            && header.projection == "records",
        "expected a native version 1 records export"
    );
    ensure!(
        header.catalog_digest == digest,
        "export catalog does not match"
    );
    Ok(())
}

fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> Result<bool> {
    line.clear();
    if input.take(MAX_LINE).read_until(b'\n', line)? == 0 {
        return Ok(false);
    }
    ensure!(line.ends_with(b"\n"), "truncated or oversized export line");
    Ok(true)
}

// Both passes already enforce MAX_LINE. A single outlier can retain at most
// half that limit, and smaller subsequent rows overwrite the prefix in place.
fn record_bytes<'a>(hex: &str, scratch: &'a mut Vec<u8>) -> Result<&'a [u8]> {
    let len = hex.len() / 2;
    if len > scratch.len() {
        scratch.try_reserve_exact(len.saturating_sub(scratch.len()))?;
        scratch.resize(len, 0);
    }
    base16ct::lower::decode(hex, scratch).map_err(|_| anyhow!("invalid record CBOR hex"))
}

impl Row<'_> {
    fn stored<'a>(&'a self, record: &'a [u8]) -> Stored<'a> {
        Stored {
            account: self.account,
            region: self.region,
            kind: self.kind,
            id: &self.id,
            record,
        }
    }

    fn identity(&self) -> [&str; 4] {
        [self.account, self.region, self.kind, &self.id]
    }
}

/// Decodes the record only when the shared rule needs its fields; `None`
/// when the record cannot be read.
fn classify(
    row: Row<'_>,
    catalog: Catalog<'_>,
    evidence: &Evidence,
    scratch: &mut Vec<u8>,
) -> Option<Deployment> {
    if let Some(deployment) = inventory_deployment::classify_kind(row.kind) {
        return Some(deployment);
    }
    let bytes = record_bytes(row.record_cbor_hex, scratch).ok()?;
    inventory_deployment::classify(row.stored(bytes), catalog, evidence).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Record, Value};
    use serde_json::json;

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

    fn export(rows: &[(&str, &str, Value)]) -> Result<Vec<u8>> {
        let header = json!({"artifact":"aws-inventory.native-export","version":1,
            "projection":"records","catalog_digest":"test"});
        let mut source = format!("{header}\n");
        for (kind, id, value) in rows {
            let record = Record::encode(value)?;
            let row = json!({"account":"000000000000","region":"us-east-1","kind":kind,"id":id,"record_cbor_hex":base16ct::lower::encode_string(record.as_bytes())});
            source.push_str(&row.to_string());
            source.push('\n');
        }
        Ok(source.into_bytes())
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
        let source = export(&[("AWS::S3::Bucket", "early-bucket", map(vec![]))])?;
        let row = source
            .split_inclusive(|byte| *byte == b'\n')
            .nth(1)
            .context("fixture has no resource row")?;
        let mut input = source.clone();
        (0..128).for_each(|_| input.extend_from_slice(row));
        assert!(input.len() > 8 * 1024);
        let evidence = snapshot_evidence(input.as_slice(), catalog, "test")?;
        input.extend_from_slice(b"{malformed}\n");
        let mut output = Vec::new();
        let result =
            write_verified_export(input.as_slice(), &mut output, catalog, &evidence, "test");
        assert!(result.is_err());
        assert!(output.is_empty(), "fatal export leaked selected bytes");
        Ok(())
    }

    #[test]
    fn preserves_original_ecr_repository_order_and_omits_templates() -> Result<()> {
        let first = "arn:aws:ecr:us-east-1:000000000000:repository/z-first";
        let second = "arn:aws:ecr:us-east-1:000000000000:repository/a-last";
        let kind = "AWS::ECR::Repository";
        let row = |id: &str| map(vec![("RepositoryArn", Value::Text(id.to_owned()))]);
        let source = export(&[
            (kind, first, row(first)),
            (
                "AWS::ECR::RepositoryCreationTemplate",
                "example",
                map(vec![]),
            ),
            (kind, second, row(second)),
        ])?;
        let mut input = Vec::new();
        let mut expected = Vec::new();
        for (index, line) in source.split_inclusive(|byte| *byte == b'\n').enumerate() {
            if index == 1 || index == 3 {
                input.extend_from_slice(b"  ");
                expected.extend_from_slice(b"  ");
                expected.extend_from_slice(line);
            }
            input.extend_from_slice(line);
        }
        let (counts, output) = run_export(&input, "test")?;
        assert_eq!(output, expected);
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
        let source = export(&[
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
        let lines: Vec<&[u8]> = source.split_inclusive(|byte| *byte == b'\n').collect();
        let expected = [lines.get(2), lines.get(4)]
            .into_iter()
            .flatten()
            .flat_map(|line| line.iter().copied())
            .collect::<Vec<u8>>();
        assert_eq!(output, expected);
        Ok(())
    }

    #[test]
    fn exports_deployed_rows_verbatim_and_counts_the_rest() -> Result<()> {
        let source = export(&[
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
        let lines: Vec<&[u8]> = source.split_inclusive(|byte| *byte == b'\n').collect();
        let expected = [lines.get(1), lines.get(4)]
            .into_iter()
            .flatten()
            .flat_map(|line| line.iter().copied())
            .collect::<Vec<u8>>();
        assert_eq!(output, expected);
        Ok(())
    }

    #[test]
    fn rejects_an_export_written_with_another_catalog() -> Result<()> {
        let source = export(&[("AWS::S3::Bucket", "bucket-created", map(vec![]))])?;
        assert!(run_export(&source, "wrong-catalog").is_err());
        Ok(())
    }

    #[test]
    fn unreadable_records_are_counted_and_never_exported() -> Result<()> {
        let header = json!({"artifact":"aws-inventory.native-export","version":1,
            "projection":"records","catalog_digest":"test"});
        let row = |kind: &str, id: &str| json!({"account":"000000000000","region":"us-east-1","kind":kind,"id":id,"record_cbor_hex":"zz"});
        let unknown = row("AWS::Fictional::Resource", "x");
        let bucket = row("AWS::S3::Bucket", "y");
        let vpc = row("AWS::EC2::VPC", "vpc-broken");
        let (counts, output) = run_export(
            format!("{header}\n{unknown}\n{bucket}\n{vpc}\n").as_bytes(),
            "test",
        )?;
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
