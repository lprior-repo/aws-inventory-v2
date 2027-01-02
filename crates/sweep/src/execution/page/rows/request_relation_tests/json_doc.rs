use super::*;
use crate::consumer_fixture::{self, Compiled};
use inventory_core::{inventory::DiscoveryContext, record::Exclusions};
use std::collections::BTreeSet;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn compiled() -> Checked<Compiled> {
    consumer_fixture::compile("sqs", "2012-11-12", &["ListQueues", "GetQueueAttributes"])
}

fn key(kind: &str, arn: &str) -> Checked<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(arn)?,
    })
}

fn row(compiled: &Compiled, fields: &[(&str, &str)]) -> Checked<Record> {
    let mut records = Vec::new();
    for (name, value) in fields {
        let id = compiled.fields.id(name).map(|field| field.value()).ok_or("missing SQS field")?;
        records.push((id, Value::Text((*value).into())));
    }
    typed_record(records)
}

fn links(catalog: &RuntimeCatalog<'_>, operation: &str, rows: &[Record], keys: &[ResourceKey]) -> Checked<Vec<UnresolvedReference>> {
    Ok(super::super::references(
        &ReferenceScope {
            catalog,
            plan: catalog.lookup("sqs", operation).ok_or("missing SQS plan")?,
            home: &RegionId::parse("us-east-1")?,
            request: &typed_record([])?,
            parent: None,
        },
        rows,
        keys,
    )?)
}

#[test]
fn redrive_policy_links_to_dead_letter_queue() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let rows = [row(&compiled, &[
        ("QueueArn", "arn:aws:sqs:us-east-1:123456789012:main"),
        ("Attributes.RedrivePolicy", r#"{"queueArn":"arn:aws:sqs:us-east-1:123456789012:dlq","deadLetterTargetArn":"arn:aws:sqs:us-east-1:123456789012:dlq"}"#),
    ])?];
    let keys = [key("AWS::SQS::Queue", "arn:aws:sqs:us-east-1:123456789012:main")?];
    let references = links(&catalog, "ListQueues", &rows, &keys)?;
    assert!(references.iter().any(|r| r.relation.as_str() == "USES_DLQ" && r.target.value().as_str() == "arn:aws:sqs:us-east-1:123456789012:dlq"));
    Ok(())
}

#[test]
fn stored_queue_row_with_redrive_policy_emits_dlq_edge() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let rows = [row(&compiled, &[
        ("QueueArn", "arn:aws:sqs:us-east-1:123456789012:main"),
        ("Attributes.RedrivePolicy", r#"{"deadLetterTargetArn":"arn:aws:sqs:us-east-1:123456789012:dlq"}"#),
    ])?];
    let keys = [key("AWS::SQS::Queue", "arn:aws:sqs:us-east-1:123456789012:main")?];
    let references = links(&catalog, "ListQueues", &rows, &keys)?;
    assert!(references.iter().any(|r| r.relation.as_str() == "USES_DLQ" && r.target.value().as_str() == "arn:aws:sqs:us-east-1:123456789012:dlq"));
    Ok(())
}

#[test]
fn malformed_redrive_policy_gives_no_links_and_does_not_fail() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let rows = [row(&compiled, &[
        ("QueueArn", "arn:aws:sqs:us-east-1:123456789012:main"),
        ("Attributes.RedrivePolicy", "{not json"),
    ])?];
    let keys = [key("AWS::SQS::Queue", "arn:aws:sqs:us-east-1:123456789012:main")?];
    let references = links(&catalog, "ListQueues", &rows, &keys)?;
    assert!(references.iter().all(|r| r.relation.as_str() != "USES_DLQ"));
    Ok(())
}
