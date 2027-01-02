use super::*;
use crate::execution::{
    test_catalog,
    test_transport::{Resources, TestResult, lease, serve},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Region, RegionId},
};
use std::time::Duration;
use tokio::net::TcpListener;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_scope_region_differs_from_home_when_page_prepared_then_wire_url_and_signature_use_scope()
-> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let bytes = test_catalog::compile(
        "cognito-identity-provider",
        "2016-04-18",
        &["ListUserPools"],
        Some(test_catalog::loopback_endpoint("cognito-idp", address)?),
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("cognito-identity-provider", "ListUserPools")
        .ok_or("user pool plan absent")?;
    let (database, store, lease) = lease(
        &catalog,
        plan,
        Region::Regional(RegionId::parse("us-west-2")?),
    )
    .await?;
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &store, &progress)?;
    assert_eq!(context.bootstrap.home.as_str(), "us-east-1");
    let prepared = prepare(&context, &lease, plan, &cursor::Cursor::default()).await?;
    let again = prepare(&context, &lease, plan, &cursor::Cursor::default()).await?;
    assert!(std::sync::Arc::ptr_eq(
        &prepared.endpoint.modeled,
        &again.endpoint.modeled
    ));
    let (response, captured) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(
            prepared.send(&context, plan, prepared.schedule(&context, plan)),
            serve(
                listener,
                r#"{"UserPools":[{"Id":"us-west-2_pool","Name":"customer"}]}"#
            )
        )
    })
    .await?;
    let (resolved_response, canonical) = response?;
    assert_eq!(
        canonical,
        input::merge_input(&prepared.base, &prepared.fields)?
    );
    let resolved_captured = captured?;
    resolved_captured.assert_route(address, "us-west-2", "cognito-idp")?;
    resolved_captured.assert_operation("AWSCognitoIdentityProviderService", "ListUserPools")?;
    assert_eq!(prepared.region, RegionId::parse("us-west-2")?);
    assert_regional_observation(&context, &lease, plan, prepared, resolved_response).await?;
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_discovered_scope_differs_from_home_when_prepared_then_discovery_wire_request_uses_scope()
-> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let bytes = test_catalog::compile(
        "timestream-write",
        "2018-11-01",
        &["DescribeEndpoints", "ListDatabases"],
        Some(test_catalog::loopback_endpoint("timestream", address)?),
        |name, policy| {
            if name == "DescribeEndpoints" {
                policy.scope = Some(catalog_tool::overlay::Scope::Account);
            }
            Ok(())
        },
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("timestream-write", "ListDatabases")
        .ok_or("database plan absent")?;
    let scope = Region::Regional(RegionId::parse("us-west-2")?);
    let (database, store, lease) = lease(&catalog, plan, scope).await?;
    let resources = Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &store, &progress)?;
    assert_eq!(context.bootstrap.home.as_str(), "us-east-1");
    let body = r#"{"Endpoints":[{"Address":"ingest-cell.timestream.us-west-2.amazonaws.com","CachePeriodInMinutes":60}]}"#;
    let cursor = cursor::Cursor::default();
    let (prepared, captured) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(
            prepare(&context, &lease, plan, &cursor),
            serve(listener, body)
        )
    })
    .await?;
    let resolved_prepared = prepared?;
    assert_discovery_cache_entries(&catalog, context.bootstrap.resolved_endpoints)?;
    captured?.assert_route(address, "us-west-2", "timestream")?;
    assert_eq!(resolved_prepared.region, RegionId::parse("us-west-2")?);
    assert_eq!(
        resolved_prepared.endpoint.modeled.url,
        format!("http://{address}/us-west-2")
    );
    assert_eq!(
        resolved_prepared.endpoint.discovered_url(),
        Some("https://ingest-cell.timestream.us-west-2.amazonaws.com")
    );
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
async fn given_discovered_inventory_when_probe_lease_is_invalid_then_data_call_is_not_sent()
-> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let service = "timestream-write";
    let bytes = test_catalog::compile(
        service,
        "2018-11-01",
        &["DescribeEndpoints", "ListDatabases"],
        Some(test_catalog::loopback_endpoint("timestream", address)?),
        |_, _| Ok(()),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup(service, "ListDatabases")
        .ok_or("plan absent")?;
    let resources = Resources::new("us-east-1").await?;
    let bootstrap = resources.bootstrap(&catalog)?;
    let account = AccountId::parse("123456789012")?;
    let scope = crate::ProbeScope {
        region: bootstrap.home,
        account: Some(&account),
        endpoint_override: None,
    };
    let (answer, captured) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(
            crate::call_once(&catalog, bootstrap.client, bootstrap.executor, plan, scope,),
            serve(listener, r#"{"Endpoints":[]}"#)
        )
    })
    .await?;
    captured?.assert_operation("Timestream_20181101", "DescribeEndpoints")?;
    assert!(matches!(
        answer,
        Err(SweepError::Operation(
            "endpoint discovery returned invalid endpoint count"
        ))
    ));
    Ok(())
}

async fn assert_regional_observation(
    context: &crate::execution::RuntimeContext<
        '_,
        '_,
        crate::credentials::TestCredentials,
        inventory_engine::inventory::PgStore,
    >,
    lease: &inventory_engine::inventory::WorkLease,
    plan: &CallablePlan<'_>,
    prepared: Prepared,
    response: crate::call::DecodedResponse,
) -> TestResult {
    use inventory_core::inventory::{
        AccountId, DiscoveryContext, Kind, Region, ResourceId, ResourceKey,
    };
    let inner_context = super::super::assembly::Context {
        catalog: context.bootstrap.catalog,
        account: &context.account,
        home: context.bootstrap.home,
        executor: context.bootstrap.executor,
        consumers: &context.consumers,
        max_pages: 10,
    };
    let parts = super::super::assembly::prepare(
        super::super::assembly::PageSource {
            context: &inner_context,
            lease,
            plan,
            request: &super::super::PageRequest {
                record: prepared.base,
                region: prepared.region,
            },
            ancestry: &DiscoveryContext::empty(),
        },
        cursor::Cursor::default(),
        response,
    )
    .await?;
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        parts
            .observations
            .first()
            .ok_or("user pool observation absent")?
            .key(),
        &ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::Regional(RegionId::parse("us-west-2")?),
            kind: Kind::parse("AWS::Cognito::UserPool")?,
            id: ResourceId::parse("us-west-2_pool")?,
        }
    );
    Ok(())
}

fn assert_discovery_cache_entries(
    catalog: &RuntimeCatalog<'_>,
    cache: &crate::execution::resolved_endpoints::ResolvedEndpoints,
) -> TestResult {
    let mut expected = ["DescribeEndpoints", "ListDatabases"]
        .into_iter()
        .map(|operation| {
            Ok((
                catalog
                    .plan_index("timestream-write", operation)
                    .ok_or("Timestream plan index absent")?,
                RegionId::parse("us-west-2")?,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    expected.sort();
    assert_eq!(cache.keys(), expected);
    Ok(())
}
