use crate::sdk_test_support::production_fields;

use super::*;
use crate::{
    execution::test_transport::{Resources, lease},
    record::policy_dfgk_tests::fixture,
};
use inventory_core::{
    inventory::{Kind, Region, ResourceId, ResourceKey},
    record::{Key, Record, Time, Value},
};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
async fn given_non_home_workspace_arn_when_page_assembled_then_whole_key_uses_request_scope()
-> TestResult {
    let catalog = fixture::catalog()?;
    let plan = fixture::plan(&catalog, "iottwinmaker", "ListWorkspaces")?;
    let record = record_with_items(
        "workspaceSummaries",
        vec![record_value(&[
            ("workspaceId", Value::Text("one".to_owned())),
            (
                "arn",
                Value::Text("arn:aws:iottwinmaker:us-west-2:123456789012:workspace/one".to_owned()),
            ),
            ("creationDateTime", Value::Time(Time::new(0, 0)?)),
            ("updateDateTime", Value::Time(Time::new(1, 0)?)),
        ])?],
    )?;
    let (parts, request_region) = prepare_page(
        &catalog,
        plan,
        record,
        Region::Regional(RegionId::parse("us-west-2")?),
    )
    .await?;
    assert_eq!(request_region, RegionId::parse("us-west-2")?);
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        parts
            .observations
            .first()
            .ok_or("workspace observation absent")?
            .key(),
        &ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::Regional(RegionId::parse("us-west-2")?),
            kind: Kind::parse("AWS::IoTTwinMaker::Workspace")?,
            id: ResourceId::parse("arn:aws:iottwinmaker:us-west-2:123456789012:workspace/one")?,
        }
    );
    Ok(())
}

async fn prepare_page(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    record: Record,
    scope: Region,
) -> TestResult<(PageParts, RegionId)> {
    let (database, store, lease) = lease(catalog, plan, scope).await?;
    let _database = database;
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let runtime = resources.runtime(catalog, &store, &progress)?;
    assert_eq!(runtime.bootstrap.home.as_str(), "us-east-1");
    let prepared =
        super::super::preparation::prepare(&runtime, &lease, plan, &cursor::Cursor::default())
            .await?;
    let region = prepared.region;
    let context = Context {
        catalog,
        account: &runtime.account,
        home: runtime.bootstrap.home,
        executor: runtime.bootstrap.executor,
        consumers: &runtime.consumers,
        max_pages: 10,
    };
    let parts = prepare(
        PageSource {
            context: &context,
            lease: &lease,
            plan,
            request: &PageRequest {
                record: prepared.base,
                region: region.clone(),
            },
            ancestry: &DiscoveryContext::empty(),
        },
        cursor::Cursor::default(),
        call::DecodedResponse {
            record,
            headers: http::HeaderMap::new(),
            http_version: None,
        },
    )
    .await?;
    Ok((parts, region))
}
fn record_with_items(name: &str, rows: Vec<Value>) -> TestResult<Record> {
    record_with_items_and_truncated(name, rows, None)
}

fn record_with_items_and_truncated(
    name: &str,
    rows: Vec<Value>,
    truncated: Option<bool>,
) -> TestResult<Record> {
    let fields = production_fields()?;
    let mut response = BTreeMap::from([(catalog_key(&fields, name)?, Value::List(rows))]);
    if let Some(present_truncated) = truncated {
        response.insert(
            catalog_key(&fields, "IsTruncated")?,
            Value::Bool(present_truncated),
        );
    }
    Record::encode(&Value::Map(response)).map_err(Into::into)
}

fn record_value(fields: &[(&str, Value)]) -> TestResult<Value> {
    let registry = production_fields()?;
    fields
        .iter()
        .map(|(name, value)| Ok((catalog_key(&registry, name)?, value.clone())))
        .collect::<TestResult<BTreeMap<_, _>>>()
        .map(Value::Map)
}

fn catalog_key(fields: &catalog_tool::smithy::Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("catalog field {name} absent").into())
}

#[tokio::test]
async fn given_global_role_lease_when_page_assembled_then_whole_key_remains_global() -> TestResult {
    let catalog = fixture::catalog()?;
    let plan = fixture::plan(&catalog, "iam", "ListRoles")?;
    let record = record_with_items_and_truncated(
        "Roles",
        vec![record_value(&[
            ("Path", Value::Text("/".to_owned())),
            ("RoleName", Value::Text("worker".to_owned())),
            ("RoleId", Value::Text("AROATEST".to_owned())),
            (
                "Arn",
                Value::Text("arn:aws:iam::123456789012:role/worker".to_owned()),
            ),
            ("CreateDate", Value::Time(Time::new(1_704_067_200, 0)?)),
        ])?],
        Some(false),
    )?;
    let (parts, request_region) = prepare_page(&catalog, plan, record, Region::Global).await?;
    assert_eq!(request_region, RegionId::parse("us-east-1")?);
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        parts.observations.first().ok_or("role absent")?.key(),
        &ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::Global,
            kind: Kind::parse("AWS::IAM::Role")?,
            id: ResourceId::parse("arn:aws:iam::123456789012:role/worker")?,
        }
    );
    Ok(())
}

#[tokio::test]
async fn given_regional_lease_with_fixed_request_route_when_assembled_then_key_keeps_lease_region()
-> TestResult {
    let bytes = crate::execution::test_catalog::compile(
        "cognito-identity-provider",
        "2016-04-18",
        &["ListUserPools"],
        None,
        |_, policy| {
            policy.routing = catalog_tool::overlay::RequestRouting::FixedRegion {
                region: "us-west-2".to_owned(),
            };
            Ok(())
        },
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = fixture::plan(&catalog, "cognito-identity-provider", "ListUserPools")?;
    assert_eq!(
        plan.scope(),
        inventory_core::catalog::runtime::PlanScope::Region
    );
    let record = record_with_items(
        "UserPools",
        vec![record_value(&[
            ("Id", Value::Text("us-west-2_pool".to_owned())),
            ("Name", Value::Text("customer".to_owned())),
        ])?],
    )?;
    let (parts, request_region) = prepare_page(
        &catalog,
        plan,
        record,
        Region::Regional(RegionId::parse("us-east-1")?),
    )
    .await?;
    assert_eq!(request_region, RegionId::parse("us-west-2")?);
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        parts.observations.first().ok_or("pool absent")?.key(),
        &ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::Regional(RegionId::parse("us-east-1")?),
            kind: Kind::parse("AWS::Cognito::UserPool")?,
            id: ResourceId::parse("us-west-2_pool")?,
        }
    );
    Ok(())
}
