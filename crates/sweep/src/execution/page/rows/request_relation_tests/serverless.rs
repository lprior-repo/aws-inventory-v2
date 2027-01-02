use super::*;
use crate::consumer_fixture::{self, Compiled};
use inventory_core::{inventory::DiscoveryContext, record::Exclusions};
use std::collections::BTreeSet;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

const FUNCTION: &str = "arn:aws:lambda:us-east-1:123456789012:function:example";
const QUEUE: &str = "arn:aws:sqs:us-east-1:123456789012:queue";

fn compiled() -> Checked<Compiled> {
    consumer_fixture::compile_many(&[
        (
            "lambda",
            "2015-03-31",
            &["ListFunctions", "ListEventSourceMappings"],
        ),
        ("sqs", "2012-11-05", &["ListQueues", "GetQueueAttributes"]),
    ])
}

fn key(kind: &str, arn: &str) -> Checked<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(arn)?,
    })
}

fn row(compiled: &Compiled, fields: &[( &str, &str)]) -> Checked<Record> {
    let mut records = Vec::new();
    for (name, value) in fields {
        let id = compiled
            .fields
            .id(name)
            .map(|field| field.value())
            .ok_or("missing Lambda field")?;
        records.push((id, Value::Text((*value).into())));
    }
    typed_record(records)
}

fn links(
    catalog: &RuntimeCatalog<'_>,
    operation: &str,
    rows: &[Record],
    keys: &[ResourceKey],
) -> Checked<Vec<UnresolvedReference>> {
    Ok(super::super::references(
        &ReferenceScope {
            catalog,
            plan: catalog
                .lookup("lambda", operation)
                .ok_or("missing Lambda plan")?,
            home: &RegionId::parse("us-east-1")?,
            request: &typed_record([])?,
            parent: None,
        },
        rows,
        keys,
    )?)
}

#[test]
fn event_source_mapping_links_to_function_and_queue_without_reversing_the_edge() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let rows = [row(
        &compiled,
        &[
            ("EventSourceMappingArn", "arn:aws:lambda:us-east-1:123456789012:function:example:1"),
            ("FunctionArn", FUNCTION),
            ("EventSourceArn", QUEUE),
        ],
    )?];
    let keys = [key("AWS::Lambda::EventSourceMapping", "arn:aws:lambda:us-east-1:123456789012:function:example:1")?];
    let references = links(&catalog, "ListEventSourceMappings", &rows, &keys)?;
    let function_link = references
        .iter()
        .find(|reference| reference.relation.as_str() == "USES_FUNCTION")
        .ok_or("missing USES_FUNCTION link")?;
    assert_eq!(function_link.from, keys[0]);
    assert_eq!(function_link.target.kind().as_str(), "AWS::Lambda::Function");
    assert_eq!(function_link.target.value().as_str(), FUNCTION);
    let queue_link = references
        .iter()
        .find(|reference| reference.relation.as_str() == "USES_QUEUE")
        .ok_or("missing USES_QUEUE link")?;
    assert_eq!(queue_link.from, keys[0]);
    assert_eq!(queue_link.target.kind().as_str(), "AWS::SQS::Queue");
    assert_eq!(queue_link.target.value().as_str(), QUEUE);
    Ok(())
}
