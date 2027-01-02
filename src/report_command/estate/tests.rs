#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;
use inventory_core::{
    inventory::{Kind, Region, ResourceId},
    record::RecordBuilder,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const B: &str = "222222222222";

fn empty_record() -> Result<Record, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4_096, 16, 4)?;
    builder.begin_map(None)?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn key(account: &str, kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn records() -> Result<Vec<(ResourceKey, Record)>, Box<dyn std::error::Error>> {
    Ok(vec![
        (key(A, "AWS::EC2::Instance", "i-2")?, empty_record()?),
        (key(B, "AWS::EC2::Volume", "vol-1")?, empty_record()?),
        (key(A, "AWS::S3::Bucket", "bucket-1")?, empty_record()?),
        (key(A, "AWS::EC2::Instance", "i-1")?, empty_record()?),
    ])
}

#[test]
fn classify_selects_the_account_in_key_order_and_conserves_counts() -> TestResult {
    let records = records()?;
    let catalog = aws_inventory::catalog::embedded();
    let everything = classify(&records, catalog, None)?;
    assert_eq!(everything.len(), records.len());
    assert!(
        everything
            .windows(2)
            .all(|pair| matches!(pair, [left, right] if left.key < right.key))
    );
    let account = AccountId::parse(A)?;
    let selected = classify(&records, catalog, Some(&account))?;
    assert_eq!(
        selected
            .iter()
            .map(|item| item.key.id.as_str())
            .collect::<Vec<_>>(),
        ["i-1", "i-2", "bucket-1"]
    );
    for item in &selected {
        assert!(everything.contains(item));
    }
    let counts = counts(&selected)?;
    assert_eq!(
        counts.deployed + counts.excluded + counts.unknown + counts.unreadable,
        selected.len()
    );
    Ok(())
}

#[test]
fn a_catalog_that_does_not_decode_is_a_catalog_refusal() -> TestResult {
    let records = records()?;
    let refused = classify(&records, b"not a catalog", None).map_err(|refusal| refusal.reason);
    assert_eq!(refused, Err(Reason::Catalog));
    Ok(())
}

#[test]
fn stored_keys_cover_every_record_before_the_selection() -> TestResult {
    let records = records()?;
    let keys = stored_keys(&records);
    assert_eq!(keys.len(), 4);
    assert!(keys.contains(&(B.to_owned(), "us-east-1".to_owned(), "vol-1".to_owned())));
    Ok(())
}

#[test]
fn every_disposition_and_reason_has_a_distinct_name() {
    use std::collections::BTreeSet;
    let reasons = [
        EstateReason::OwnerCreated,
        EstateReason::DefaultVpc,
        EstateReason::MainRouteTable,
        EstateReason::MissingVpcEvidence,
        EstateReason::MissingSecurityGroupEvidence,
        EstateReason::MissingRoleEvidence,
        EstateReason::MissingKmsAliasEvidence,
        EstateReason::MissingFunctionEvidence,
        EstateReason::AmbiguousVpcEvidence,
        EstateReason::IncompleteVpcEvidence,
        EstateReason::IncompleteResource,
        EstateReason::UnresolvedField,
        EstateReason::NoDeploymentRule,
        EstateReason::InvalidRecord,
        EstateReason::IncompleteEvidence,
        EstateReason::IdentityMismatch,
        EstateReason::RuleExcluded,
        EstateReason::MissingParentEvidence,
    ];
    assert_eq!(
        reasons
            .map(reason_name)
            .iter()
            .collect::<BTreeSet<_>>()
            .len(),
        17
    );
    let dispositions = [
        EstateDisposition::Deployed,
        EstateDisposition::Excluded,
        EstateDisposition::Unknown,
        EstateDisposition::Unreadable,
    ]
    .map(disposition);
    assert_eq!(
        dispositions.map(disposition_name),
        ["deployed", "excluded", "unknown", "unreadable"]
    );
}
