use super::item_records;
use crate::{
    execution::test_catalog,
    sdk_test_support::{ReplayResponse, SdkReplay, TestResult, invoke, production_fields},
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
    runtime.block_on(invoke_rows(
        service,
        date,
        protocol,
        &(operation, companions),
        body,
    ))
}

async fn stored(case: &Case) -> TestResult<Stored> {
    invoke_rows(
        case.service,
        case.date,
        case.protocol,
        &(case.operation, case.companions),
        &case.body,
    )
    .await
}

async fn invoke_rows(
    service: &str,
    date: &str,
    protocol: RuntimeProtocol,
    &(operation, companions): &(&str, &[&str]),
    body: &Json,
) -> TestResult<Stored> {
    let mut operations = vec![operation];
    operations.extend_from_slice(companions);
    let catalog_bytes = test_catalog::compile(service, date, &operations, None, |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&catalog_bytes)?;
    let plan = catalog.lookup(service, operation).ok_or("plan absent")?;
    let fields = production_fields()?;
    let input = request_value(&fields, service, operation)?;
    let payload = response_payload(body, protocol)?;
    let headers = response_headers(protocol)?;
    let replay = SdkReplay::new([ReplayResponse::new(StatusCode::OK, headers, payload)]).await?;
    let context = replay
        .context("us-east-1")
        .await?
        .with_exclusions(plan.excluded_members());
    let page = invoke(&catalog, &context, service, operation, input).await?;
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
        ("acm", "DescribeCertificate") => &[(
            "CertificateArn",
            "arn:aws:acm:us-east-1:123456789012:certificate/fixture",
        )][..],
        ("b2bi", "GetProfile") => &[("profileId", "p-1")][..],
        ("b2bi", "GetPartnership") => &[("partnershipId", "ps-1")][..],
        ("detective", "ListMembers") => &[(
            "GraphArn",
            "arn:aws:detective:us-east-1:123456789012:graph:fixture",
        )][..],
        ("connectcampaigns" | "connectcampaignsv2", "DescribeCampaign") => {
            &[("id", "campaign-1")][..]
        }
        ("notificationscontacts", "GetEmailContact") => &[(
            "arn",
            "arn:aws:notifications-contacts:us-east-1:123456789012:emailcontact/ec-1",
        )][..],
        ("ssm-contacts", "ListContactChannels") => &[(
            "ContactId",
            "arn:aws:ssm-contacts:us-east-1:123456789012:contact/fixture",
        )][..],
        ("workmail", "ListGroups" | "ListUsers" | "ListResources") => {
            &[("OrganizationId", "m-1")][..]
        }
        ("organizations", "DescribeAccount") => &[("AccountId", "111122223333")][..],
        (
            "organizations",
            "ListInboundResponsibilityTransfers" | "ListOutboundResponsibilityTransfers",
        ) => &[("Type", "BILLING")][..],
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

fn response_payload(body: &Json, protocol: RuntimeProtocol) -> TestResult<Vec<u8>> {
    match (body, protocol) {
        (Json::String(xml), _) => Ok(xml.as_bytes().to_vec()),
        (other, RuntimeProtocol::RpcV2Cbor) => Ok(crate::test_cbor::json_to_cbor(other)?),
        (other, _) => Ok(serde_json::to_vec(other)?),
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
        Json::Object(object) => {
            object
                .get(*first)
                .is_some_and(|child| rest.is_empty() || source_has(child, rest))
                || object.values().any(|child| source_has(child, path))
        }
        Json::Array(items) => items.iter().any(|item| source_has(item, path)),
        Json::Null | Json::Bool(_) | Json::Number(_) => false,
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
    value_has(&value, fields, rest)
}

fn value_has(value: &ValueRef<'_>, fields: &Registry, path: &[&str]) -> TestResult<bool> {
    match *value {
        ValueRef::Map(inner) => map_has(inner, fields, path),
        ValueRef::List(list) => {
            for element in list.try_iter()? {
                if value_has(&element?, fields, path)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::value_has;
    use crate::sdk_test_support::TestResult;
    use catalog_tool::smithy::Registry;
    use inventory_core::record::{ListRef, ValueRef};

    #[test]
    fn given_match_before_invalid_list_item_when_traversing_then_stops_at_first_match(
    ) -> TestResult {
        let fields = Registry::parse("EmailAddress\n")?;
        let list = ListRef::from_bytes(&[
            0x82, 0xA1, 0x01, 0xF6, 0xFA, 0, 0, 0, 0,
        ])?;
        assert!(value_has(
            &ValueRef::List(list),
            &fields,
            &["EmailAddress"]
        )?);
        Ok(())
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
