use anyhow::{Context, Result, ensure};
use inventory_core::{
    catalog::Catalog,
    record::{KeyRef, MapRef, ValueRef},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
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
    kind: &'a str,
    record_cbor_hex: &'a str,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deployment {
    Deployed,
    Excluded,
    Unclassified,
}

#[derive(Clone, Copy)]
enum Evidence {
    NonDefault(&'static str),
    TextIn(&'static [&'static str], &'static [&'static str]),
    NotDefaultGroup,
    CustomerRole,
}

pub(super) fn run(input: &Path, catalog_path: &Path) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = base16ct::lower::encode_string(&Sha256::digest(&bytes));
    let catalog = Catalog::borrow(&bytes)?;
    let input = File::open(input).with_context(|| format!("opening {}", input.display()))?;
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let counts = select(BufReader::new(input), &mut output, catalog, &digest)?;
    output.flush()?;
    Ok(counts)
}

fn select(
    mut input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<Counts> {
    let mut line = Vec::new();
    ensure!(read_line(&mut input, &mut line)?, "missing export header");
    let header: Header<'_> = serde_json::from_slice(&line)?;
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
    let mut counts = Counts::default();
    while read_line(&mut input, &mut line)? {
        let row: Row<'_> = serde_json::from_slice(&line)?;
        let count = match classify(row, catalog)? {
            Deployment::Deployed => {
                output.write_all(&line)?;
                &mut counts.deployed
            }
            Deployment::Excluded => &mut counts.excluded,
            Deployment::Unclassified => &mut counts.unclassified,
        };
        *count = count
            .checked_add(1)
            .context("inventory row count overflow")?;
    }
    Ok(counts)
}

fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> Result<bool> {
    line.clear();
    if input.take(MAX_LINE).read_until(b'\n', line)? == 0 {
        return Ok(false);
    }
    ensure!(line.ends_with(b"\n"), "truncated or oversized export line");
    Ok(true)
}

fn classify(row: Row<'_>, catalog: Catalog<'_>) -> Result<Deployment> {
    let evidence = match row.kind {
        "AWS::EC2::Instance" => Evidence::TextIn(
            &["State", "Name"],
            &["pending", "running", "stopping", "stopped"],
        ),
        "AWS::EC2::VPC" | "AWS::EC2::NetworkAcl" => Evidence::NonDefault("IsDefault"),
        "AWS::EC2::Subnet" => Evidence::NonDefault("DefaultForAz"),
        "AWS::EC2::SecurityGroup" => Evidence::NotDefaultGroup,
        "AWS::IAM::Role" => Evidence::CustomerRole,
        "AWS::KMS::Key" => Evidence::TextIn(&["KeyManager"], &["CUSTOMER"]),
        "AWS::CloudFormation::Stack" => Evidence::TextIn(
            &["StackStatus"],
            &[
                "CREATE_COMPLETE",
                "UPDATE_COMPLETE",
                "UPDATE_ROLLBACK_COMPLETE",
                "IMPORT_COMPLETE",
                "IMPORT_ROLLBACK_COMPLETE",
            ],
        ),
        "AWS::ApiGatewayV2::Api"
        | "AWS::ApiGatewayV2::Route"
        | "AWS::Bedrock::ApplicationInferenceProfile"
        | "AWS::Bedrock::Guardrail"
        | "AWS::CertificateManager::Certificate"
        | "AWS::CloudFormation::StackSet"
        | "AWS::CloudFront::CloudFrontOriginAccessIdentity"
        | "AWS::CloudFront::Distribution"
        | "AWS::CloudFront::Function"
        | "AWS::CloudFront::OriginAccessControl"
        | "AWS::CloudWatch::Alarm"
        | "AWS::Cognito::UserPool"
        | "AWS::Cognito::UserPoolClient"
        | "AWS::Cognito::UserPoolGroup"
        | "AWS::DynamoDB::Table"
        | "AWS::EC2::Volume"
        | "AWS::EC2::VPCEndpoint"
        | "AWS::IAM::Group"
        | "AWS::IAM::InstanceProfile"
        | "AWS::IAM::OIDCProvider"
        | "AWS::IAM::SAMLProvider"
        | "AWS::IAM::User"
        | "AWS::Lambda::Function"
        | "AWS::RDS::DBInstance"
        | "AWS::RDS::DBCluster"
        | "AWS::S3::Bucket"
        | "AWS::Scheduler::Schedule"
        | "AWS::SecretsManager::Secret"
        | "AWS::SNS::Topic"
        | "AWS::StepFunctions::StateMachine"
        | "AWS::WAFv2::WebACL" => return Ok(Deployment::Deployed),
        _ => return Ok(Deployment::Unclassified),
    };
    let bytes = base16ct::lower::decode_vec(row.record_cbor_hex)
        .map_err(|_| anyhow::anyhow!("invalid record CBOR hex"))?;
    decide(MapRef::from_bytes(&bytes)?, evidence, catalog)
}

fn decide(root: MapRef<'_>, evidence: Evidence, catalog: Catalog<'_>) -> Result<Deployment> {
    let included = match evidence {
        Evidence::NonDefault(name) => match field(root, name, catalog)? {
            Some(ValueRef::Bool(value)) => Some(!value),
            _ => None,
        },
        Evidence::TextIn(path, allowed) => text(root, path, catalog)?.map(|s| allowed.contains(&s)),
        Evidence::NotDefaultGroup => text(root, &["GroupName"], catalog)?.map(|s| s != "default"),
        Evidence::CustomerRole => text(root, &["Path"], catalog)?.map(|path| {
            !path.starts_with("/aws-service-role/") && !path.starts_with("/aws-reserved/")
        }),
    };
    Ok(match included {
        Some(true) => Deployment::Deployed,
        Some(false) => Deployment::Excluded,
        None => Deployment::Unclassified,
    })
}

fn text<'a>(mut root: MapRef<'a>, path: &[&str], catalog: Catalog<'_>) -> Result<Option<&'a str>> {
    let Some((name, parents)) = path.split_last() else {
        return Ok(None);
    };
    for parent in parents {
        let Some(ValueRef::Map(child)) = field(root, parent, catalog)? else {
            return Ok(None);
        };
        root = child;
    }
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    })
}

fn field<'a>(root: MapRef<'a>, name: &str, catalog: Catalog<'_>) -> Result<Option<ValueRef<'a>>> {
    root.iter()?
        .find_map(|entry| {
            let (key, value) = match entry {
                Ok(pair) => pair,
                Err(error) => return Some(Err(error.into())),
            };
            let key = match key {
                KeyRef::Name(key) => key,
                KeyRef::Field(id) => match catalog.field_name(id) {
                    Ok(key) => key,
                    Err(error) => return Some(Err(error.into())),
                },
            };
            (key == name).then_some(Ok(value))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Record, Value};
    use serde_json::json;

    #[test]
    fn exports_only_identified_deployments_from_a_mixed_snapshot() -> Result<()> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let header = json!({"artifact":"aws-inventory.native-export","version":1,
            "projection":"records","catalog_digest":"test"});
        let mut source = format!("{header}\n");
        let rows = [
            ("AWS::EC2::VPC", "vpc-default", Some(true)),
            ("AWS::EC2::VPC", "vpc-created", Some(false)),
            ("AWS::EC2::VPC", "vpc-unknown", None),
            ("AWS::ApiOnly::Ec2AccountAttribute", "account-limit", None),
            ("AWS::S3::Bucket", "bucket-created", None),
        ];
        for (kind, id, default) in rows {
            let record = Record::encode(&Value::Map(
                default
                    .into_iter()
                    .map(|value| (Key::Name("IsDefault".to_owned()), Value::Bool(value)))
                    .collect(),
            ))?;
            let row = json!({"kind":kind,"id":id,"record_cbor_hex":base16ct::lower::encode_string(record.as_bytes())});
            source.push_str(&row.to_string());
            source.push('\n');
        }
        let mut output = Vec::new();
        let counts = select(source.as_bytes(), &mut output, catalog, "test")?;
        assert_eq!(
            counts,
            Counts {
                deployed: 2,
                excluded: 1,
                unclassified: 2
            }
        );
        let ids: Vec<_> = output
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(serde_json::from_slice::<serde_json::Value>)
            .collect::<std::result::Result<_, _>>()?;
        assert_eq!(
            ids.iter()
                .map(|row| row.get("id").and_then(serde_json::Value::as_str))
                .collect::<Vec<_>>(),
            [Some("vpc-created"), Some("bucket-created")]
        );
        assert!(select(source.as_bytes(), &mut Vec::new(), catalog, "wrong-catalog").is_err());
        Ok(())
    }
}
