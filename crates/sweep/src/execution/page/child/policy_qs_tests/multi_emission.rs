use super::super::super::{PageParts, PageRequest, assembly, call};
use super::*;
use crate::{
    execution::{page, test_transport::Resources},
    sdk_test_support::{ReplayResponse, SdkReplay},
};
use inventory_core::inventory::Observation;
use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};

const STATUS: &str = "<Status><ServeSignature>SIGNING</ServeSignature></Status>";
const EMPTY_STATUS: &str = "<Status/>";
const KEY: &str =
    "<KeySigningKeys><member><Name>key-a</Name><Status>ACTIVE</Status></member></KeySigningKeys>";

async fn seeded<'a, 'c>(
    catalog: &'a RuntimeCatalog<'c>,
    name: &str,
) -> TestResult<Scenario<'a, 'c>> {
    let scenario = Scenario::new(catalog, name, "us-east-1").await?;
    seed_zone(&scenario, catalog).await?;
    Ok(scenario)
}

async fn seed_zone(scenario: &Scenario<'_, '_>, catalog: &RuntimeCatalog<'_>) -> TestResult {
    scenario
        .seed_planned(fixture::plan(catalog, "route-53", "ListHostedZones")?)
        .await?;
    scenario.step(catalog, &mut |plan, _, _| {
        assert_eq!(plan.operation_name(), "ListHostedZones");
        bytes(json!({"HostedZones":[{"Id":"/hostedzone/ZA","Name":"a.example.test.","CallerReference":"a","Config":{"PrivateZone":false}}],"IsTruncated":false,"MaxItems":100}))
    }).await
}

async fn sdk_response(
    scenario: &Scenario<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    lease: &WorkLease,
    status: &str,
    keys: &str,
) -> TestResult<call::DecodedResponse> {
    let plan = catalog
        .lookup("route-53", "GetDNSSEC")
        .ok_or("DNSSEC plan absent")?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("text/xml"),
    );
    let body = format!("<GetDNSSECResponse>{status}{keys}</GetDNSSECResponse>");
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        body.into_bytes(),
    )])
    .await?;
    let resources =
        Resources::with_endpoint(scenario.home.as_str(), replay.endpoint(), replay.ca_pem())
            .await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(catalog, &scenario.store, &progress)?;
    let prepared =
        page::preparation::prepare(&context, lease, plan, &cursor::Cursor::default()).await?;
    let (response, _) = prepared
        .send(&context, plan, prepared.schedule(&context, plan))
        .await?;
    Ok(response)
}

async fn prepare(
    scenario: &Scenario<'_, '_>,
    catalog: &RuntimeCatalog<'_>,
    lease: &WorkLease,
    status: &str,
    keys: &str,
) -> TestResult<PageParts> {
    let plan = catalog
        .lookup("route-53", "GetDNSSEC")
        .ok_or("DNSSEC plan absent")?;
    let request = Record::from_bytes(lease.bindings().to_vec())?;
    let response = sdk_response(scenario, catalog, lease, status, keys).await?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let context = assembly::Context {
        catalog,
        account: &scenario.account,
        home: &scenario.home,
        executor: &executor,
        consumers: &scenario.consumers,
        max_pages: 10,
    };
    let ancestry =
        super::super::super::preparation::ancestry(lease.context(), lease.scope().context())?;
    assembly::prepare(
        assembly::PageSource {
            context: &context,
            lease,
            plan,
            request: &PageRequest {
                record: request,
                region: scenario.home.clone(),
            },
            ancestry: &ancestry,
        },
        cursor::Cursor::default(),
        response,
    )
    .await
    .map_err(Into::into)
}

fn observed<'a>(parts: &'a PageParts, kind: &str) -> TestResult<&'a Observation> {
    parts
        .observations
        .iter()
        .find(|row| row.key().kind.as_str() == kind)
        .ok_or_else(|| "resource emission absent".into())
}

#[tokio::test]
async fn given_empty_status_when_key_exists_then_zone_identified_status_and_key_both_emit()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = seeded(&catalog, "multi-emission-empty-primary").await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10_000)
        .await?
        .ok_or("DNSSEC child absent")?;
    let parts = prepare(&scenario, &catalog, &lease, EMPTY_STATUS, KEY).await?;
    assert_eq!(parts.observations.len(), 2);
    assert_eq!(
        observed(&parts, "AWS::Route53::DNSSEC")?
            .key()
            .kind
            .as_str(),
        "AWS::Route53::DNSSEC"
    );
    assert_eq!(
        observed(&parts, "AWS::Route53::KeySigningKey")?
            .key()
            .kind
            .as_str(),
        "AWS::Route53::KeySigningKey"
    );
    assert_eq!(parts.children.len(), 0);
    assert!(parts.next.is_none());
    Ok(())
}

#[tokio::test]
async fn given_no_keys_when_status_exists_then_primary_emitter_survives_empty_additional_selection()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = seeded(&catalog, "multi-emission-empty-additional").await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10_000)
        .await?
        .ok_or("DNSSEC child absent")?;
    let parts = prepare(&scenario, &catalog, &lease, STATUS, "<KeySigningKeys/>").await?;
    assert_eq!(parts.observations.len(), 1);
    assert_eq!(
        observed(&parts, "AWS::Route53::DNSSEC")?
            .key()
            .kind
            .as_str(),
        "AWS::Route53::DNSSEC"
    );
    Ok(())
}

#[tokio::test]
async fn given_two_emissions_when_only_key_metadata_changes_then_status_identity_record_and_hash_remain_independent()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = seeded(&catalog, "multi-emission-independent-hashes").await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10_000)
        .await?
        .ok_or("DNSSEC child absent")?;
    let before = prepare(&scenario, &catalog, &lease, STATUS, KEY).await?;
    let changed = KEY.replace("ACTIVE", "INACTIVE");
    let after = prepare(&scenario, &catalog, &lease, STATUS, &changed).await?;
    assert_eq!(before.observations.len(), 2);
    assert_eq!(after.observations.len(), 2);
    let primary = observed(&before, "AWS::Route53::DNSSEC")?;
    let primary_after = observed(&after, "AWS::Route53::DNSSEC")?;
    assert_eq!(primary.key(), primary_after.key());
    assert_eq!(primary.record(), primary_after.record());
    assert_eq!(primary.content_hash(), primary_after.content_hash());
    let key = observed(&before, "AWS::Route53::KeySigningKey")?;
    let key_after = observed(&after, "AWS::Route53::KeySigningKey")?;
    assert_eq!(key.key(), key_after.key());
    assert_ne!(key.content_hash(), key_after.content_hash());
    Ok(())
}

fn route53_test_endpoint() -> TestResult<catalog_tool::endpoints::VerifiedEndpoint> {
    use serde_json::json;
    let properties = json!({"authSchemes":[{
        "name":"sigv4", "signingName":"route53", "signingRegion":"us-west-2"
    }]});
    let document = json!({"version":"1.0", "parameters":{"Region":{"type":"string"}},
    "rules":[{"type":"endpoint", "conditions":[],
        "endpoint":{"url":"https://regional.example.test", "properties":properties}}]});
    let rules = catalog_tool::endpoints::RuleSet::parse(
        std::path::Path::new("route53-test-endpoint.json"),
        &document,
    )?;
    let cases: Vec<catalog_tool::endpoints::Case> = serde_json::from_value(json!([
        {"params":{"Region":"us-east-1"}, "expect":{"endpoint":{
            "url":"https://regional.example.test", "properties":properties}}}
    ]))?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some("route-53"))
        .map_err(|error| format!("Route53 test endpoint evidence failed: {error:?}").into())
}

fn catalog_with_emission_exclusions() -> TestResult<Vec<u8>> {
    use catalog_tool::overlay::MemberPath;
    crate::execution::test_catalog::compile(
        "route-53",
        "2013-04-01",
        &["ListHostedZones", "GetDNSSEC"],
        Some(route53_test_endpoint()?),
        |operation, policy| {
            if operation == "GetDNSSEC" {
                policy.exclude_from_hash = vec![MemberPath::new("ServeSignature")?];
                policy
                    .additional_resources
                    .first_mut()
                    .ok_or("key emission absent")?
                    .exclude_from_hash = vec![MemberPath::new("Status")?];
            }
            Ok(())
        },
    )
}

#[tokio::test]
async fn given_emission_exclusions_when_rows_move_then_legacy_bytes_hash_and_precedence_survive()
-> TestResult {
    let bytes = catalog_with_emission_exclusions()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = fixture::plan(&catalog, "route-53", "GetDNSSEC")?;
    let emission = plan
        .resource_emissions()
        .iter()
        .nth(1)
        .ok_or("key emission absent")?;
    assert_ne!(emission.hash_exclusions(), plan.hash_exclusions());
    assert_eq!(plan.facet_precedence(), 1);
    let scenario = seeded(&catalog, "emission-owned-hash").await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, 1001, 10_000)
        .await?
        .ok_or("DNSSEC child absent")?;
    let before = prepare(&scenario, &catalog, &lease, STATUS, KEY).await?;
    let after = prepare(
        &scenario,
        &catalog,
        &lease,
        STATUS,
        &KEY.replace("ACTIVE", "INACTIVE"),
    )
    .await?;
    let actual = observed(&before, "AWS::Route53::KeySigningKey")?;
    let response = sdk_response(&scenario, &catalog, &lease, STATUS, KEY).await?;
    let legacy_row = record::item_records(&response.record, emission.items())?
        .into_iter()
        .next()
        .ok_or("legacy key row absent")?;
    let legacy = Observation::new(
        actual.key().clone(),
        legacy_row,
        emission.hash_exclusions(),
        None,
    )?
    .with_facet_precedence(1);
    assert_eq!(actual.record().as_bytes(), legacy.record().as_bytes());
    assert_eq!(actual.content_hash(), legacy.content_hash());
    assert_eq!(actual.hash_exclusions(), legacy.hash_exclusions());
    assert_eq!(actual.facet_precedence(), legacy.facet_precedence());
    let changed = observed(&after, "AWS::Route53::KeySigningKey")?;
    assert_ne!(actual.record().as_bytes(), changed.record().as_bytes());
    assert_eq!(actual.content_hash(), changed.content_hash());
    Ok(())
}

#[tokio::test]
async fn given_valid_status_and_key_when_later_key_identity_is_missing_then_atomic_page_has_no_partial_resource_or_cursor_commit()
-> TestResult {
    let catalog = fixture::catalog()?;
    let scenario = seeded(&catalog, "multi-emission-atomic-baseline").await?;
    let driver = atomic::Driver::new(&scenario.home).await?;
    let lease = scenario
        .store
        .claim(&scenario.sweep, super::super::super::now_ms()?, 60_000)
        .await?
        .ok_or("baseline DNSSEC child absent")?;
    let committed = driver
        .commit(&scenario, &catalog, lease, STATUS, KEY)
        .await?;
    assert_eq!(committed.outcomes.complete, 1);
    assert_eq!(committed.rows, 2);
    let mut resolved_scenario = scenario.reopen(&catalog).await?;
    let saved = resolved_scenario.saved().await?;
    assert_eq!(count(&saved, "AWS::Route53::DNSSEC"), 1);
    assert_eq!(count(&saved, "AWS::Route53::KeySigningKey"), 1);
    assert_eq!(
        resolved_scenario
            .edges()
            .await?
            .iter()
            .filter(|(_, _, _, _, relation)| relation == "FOR_HOSTED_ZONE")
            .count(),
        2
    );
    resolved_scenario.sweep = SweepId::new("multi-emission-atomic-failure".to_owned())?;
    seed_zone(&resolved_scenario, &catalog).await?;
    let next_lease = resolved_scenario
        .store
        .claim(
            &resolved_scenario.sweep,
            super::super::super::now_ms()?,
            60_000,
        )
        .await?
        .ok_or("refresh DNSSEC child absent")?;
    let expected = atomic::snapshot(&resolved_scenario, atomic::Checkpoint::AfterFailure).await?;
    let status = "<Status><ServeSignature>NOT_SIGNING</ServeSignature></Status>";
    let keys = "<KeySigningKeys><member><Name>key-a</Name><Status>INACTIVE</Status></member><member><Name>key-b</Name><Status>ACTIVE</Status></member><member><Status>ACTIVE</Status></member></KeySigningKeys>";
    let result = driver
        .commit(&resolved_scenario, &catalog, next_lease, status, keys)
        .await?;
    assert_eq!(result, atomic::failed());
    let resolved_scenario_2 = resolved_scenario.reopen(&catalog).await?;
    atomic::assert_finalized(&resolved_scenario_2).await?;
    assert_eq!(
        atomic::snapshot(&resolved_scenario_2, atomic::Checkpoint::Current).await?,
        expected,
        "failed native multi-emission page changed checkpoint payload, canonical rows, facets, references or edges"
    );
    Ok(())
}

mod atomic;
mod lifecycle;
