use super::item_records;
use crate::{
    execution::test_catalog,
    sdk_test_support::{invoke, production_fields, ReplayResponse, SdkReplay, TestResult},
};
use catalog_tool::smithy::Registry;
use http::{HeaderMap, HeaderValue, StatusCode};
use inventory_core::{
    catalog::runtime::{RuntimeCatalog, RuntimeProtocol},
    record::{Key, MapRef, Record, Value, ValueRef},
};
use serde_json::Value as Json;
use std::collections::BTreeMap;

pub(super) const ADDRESS: &str = "owner@example.test";
pub(super) const PHONE: &str = "+15555550100";

pub(super) type Path = &'static [&'static str];

pub(super) struct Case {
    pub(super) service: &'static str,
    pub(super) date: &'static str,
    pub(super) protocol: RuntimeProtocol,
    pub(super) operation: &'static str,
    pub(super) companions: &'static [&'static str],
    pub(super) body: Json,
    pub(super) rows: usize,
    pub(super) removed: &'static [Path],
    pub(super) kept: &'static [Path],
}

pub(super) struct Stored {
    pub(super) rows: Vec<Record>,
    pub(super) fields: Registry,
}

pub(super) fn sdk_rows(
    service: &str,
    date: &str,
    protocol: RuntimeProtocol,
    operation: &str,
    companions: &[&str],
    body: &Json,
) -> TestResult<Stored> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(invoke_rows(service, date, protocol, operation, companions, body))
}

async fn stored(case: &Case) -> TestResult<Stored> {
    invoke_rows(
        case.service,
        case.date,
        case.protocol,
        case.operation,
        case.companions,
        &case.body,
    )
    .await
}

async fn invoke_rows(
    service: &str,
    date: &str,
    protocol: RuntimeProtocol,
    operation: &str,
    companions: &[&str],
    body: &Json,
) -> TestResult<Stored> {
    let mut operations = vec![operation];
    operations.extend_from_slice(companions);
    let catalog_bytes = test_catalog::compile(service, date, &operations, None, |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
    let fields = production_fields()?;
    let input = request_value(&fields, service, operation)?;
    let payload = response_payload(body)?;
    let headers = response_headers(protocol)?;
    let replay = SdkReplay::new([ReplayResponse::new(StatusCode::OK, headers, payload)]).await?;
    let context = replay
        .context("us-east-1", service, operation)
        .await?
        .with_exclusions(plan.excluded_members());
    let page = invoke(&context, service, operation, input).await?;
    if replay.captured_requests()?.len() != 1 {
        return Err("SDK did not make exactly one replay request".into());
    }
    Ok(Stored {
        rows: item_records(&page.record, plan.items())?,
        fields,
    })
}

fn request_value(fields: &Registry, service: &str, operation: &str) -> TestResult<Value> {
    let members = match (service, operation) {
        ("acm", "DescribeCertificate") => &[("CertificateArn", "arn:aws:acm:us-east-1:123456789012:certificate/fixture")][..],
        ("b2bi", "GetProfile") => &[("profileId", "p-1")][..],
        ("b2bi", "GetPartnership") => &[("partnershipId", "ps-1")][..],
        ("detective", "ListInvitations" | "ListMembers") => &[("GraphArn", "arn:aws:detective:us-east-1:123456789012:graph:fixture")][..],
        ("connectcampaigns", "DescribeCampaign") => &[("id", "campaign-1")][..],
        ("notificationscontacts", "ListEmailContacts") => &[("arn", "arn:aws:notifications:us-east-1:123456789012:configuration/fixture")][..],
        ("notificationscontacts", "GetEmailContact") => &[("arn", "arn:aws:notifications:us-east-1:123456789012:configuration/fixture"), ("emailAddress", "owner@example.test")][..],
        ("odb", "ListAutonomousDatabases" | "ListCloudExadataInfrastructures") => &[("compartmentId", "ocid1.compartment.oc1..fixture")][..],
        ("ssm-contacts", "ListContactChannels") => &[("ContactArn", "arn:aws:ssm-contacts:us-east-1:123456789012:contact/fixture")][..],
        ("workmail", "ListGroups" | "ListUsers" | "ListResources") => &[("OrganizationId", "m-1")][..],
        ("organizations", "DescribeAccount") => &[("AccountId", "111122223333")][..],
        _ => &[],
    };
    let entries = members
        .iter()
        .map(|(name, value)| {
            let id = fields
                .id(name)
                .ok_or("request member absent from catalog")?;
            Ok((Key::Field(id), Value::Text((*value).to_owned())))
        })
        .collect::<TestResult<BTreeMap<_, _>>>()?;
    Ok(Value::Map(entries))
}

fn response_payload(body: &Json) -> TestResult<Vec<u8>> {
    match body {
        Json::String(xml) => Ok(xml.as_bytes().to_vec()),
        other => Ok(serde_json::to_vec(other)?),
    }
}

fn response_headers(protocol: RuntimeProtocol) -> TestResult<HeaderMap> {
    let content_type = match protocol {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RpcV2Cbor => "application/cbor",
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => {
            "text/xml"
        }
        RuntimeProtocol::RestJson1 => "application/json",
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static(content_type),
    );
    Ok(headers)
}

pub(super) fn source_has(value: &Json, path: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    match value {
        Json::String(xml) => rest.is_empty() && xml.contains(first),
        Json::Object(object) => object
            .get(*first)
            .is_some_and(|child| rest.is_empty() || source_has(child, rest)),
        Json::Array(items) => items.iter().any(|item| source_has(item, path)),
        _ => false,
    }
}

fn map_has(map: MapRef<'_>, fields: &Registry, path: &[&str]) -> TestResult<bool> {
    let Some((first, rest)) = path.split_first() else {
        return Err("empty member path".into());
    };
    let id = fields.id(first).ok_or("member field absent")?;
    let Some(value) = map.get_field(id)? else {
        return Ok(false);
    };
    if rest.is_empty() {
        return Ok(true);
    }
    value_has(value, fields, rest)
}

fn value_has(value: ValueRef<'_>, fields: &Registry, path: &[&str]) -> TestResult<bool> {
    match value {
        ValueRef::Map(inner) => map_has(inner, fields, path),
        ValueRef::List(list) => {
            for element in list.iter()? {
                if value_has(element?, fields, path)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Ok(false),
    }
}

pub(super) fn assert_contact_dropped(case: &Case) -> TestResult {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(assert_contact_dropped_async(case))
}

async fn assert_contact_dropped_async(case: &Case) -> TestResult {
    let stored = stored(case).await?;
    assert_eq!(stored.rows.len(), case.rows);
    for path in case.removed {
        assert!(
            source_has(&case.body, path),
            "fixture lacks source value {path:?}"
        );
    }
    for row in &stored.rows {
        for path in case.removed {
            assert!(
                !map_has(row.root(), &stored.fields, path)?,
                "{path:?} was stored"
            );
        }
        for path in case.kept {
            assert!(
                map_has(row.root(), &stored.fields, path)?,
                "{path:?} was lost"
            );
        }
    }
    Ok(())
}
