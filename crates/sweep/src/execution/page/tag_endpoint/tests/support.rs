#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
use crate::test_store::PlannedSeed;
use inventory_core::{
    inventory::{Region, ResourceId, Tag, TagCoverage, TagObservation},
    record::{Exclusions, Key},
};
use inventory_engine::inventory::{
    PageCommit, PgStore, ProjectionSnapshotRead, ProjectionStore, SchemaRegistry,
};
use inventory_harness::postgres::TestDatabase;

pub(super) fn iam() -> TestResult<fixture::Compiled> {
    fixture::compile("iam", "2010-05-08", &["ListRoles", "ListRoleTags"])
}

pub(super) fn empty() -> TestResult<Record> {
    Ok(Record::encode(&Value::Map(
        std::collections::BTreeMap::new(),
    ))?)
}

pub(super) fn parent(
    catalog: &RuntimeCatalog<'_>,
    registry: &fixture_catalog::smithy::Registry,
) -> TestResult<(Record, Observation)> {
    let plan = catalog
        .lookup("iam", "ListRoles")
        .ok_or("parent plan missing")?;
    let id = "arn:aws:iam::123456789012:role/owner";
    let row = Record::encode(&Value::Map(
        [
            (
                Key::Field(registry.id("Arn").ok_or("Arn missing")?),
                Value::Text(id.to_owned()),
            ),
            (
                Key::Field(registry.id("RoleName").ok_or("RoleName missing")?),
                Value::Text("owner".to_owned()),
            ),
        ]
        .into_iter()
        .collect(),
    ))?;
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::Global,
        kind: plan.kind().clone(),
        id: ResourceId::parse(id)?,
    };
    let observation = Observation::new(key, row.clone(), &Exclusions::none(), None)?
        .with_facet_precedence(plan.facet_precedence());
    Ok((row, observation))
}

pub(super) async fn seeded(
    compiled: &fixture::Compiled,
    sweep: &str,
) -> TestResult<(TestDatabase, PgStore, ResourceKey, SweepId)> {
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let registry = SchemaRegistry::new(&compiled.bytes, catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let sweep = SweepId::new(sweep.to_owned())?;
    let owner = seed_sweep(&store, compiled, &catalog, &sweep).await?;
    Ok((database, store, owner, sweep))
}

pub(super) async fn seed_sweep(
    store: &PgStore,
    compiled: &fixture::Compiled,
    catalog: &RuntimeCatalog<'_>,
    sweep: &SweepId,
) -> TestResult<ResourceKey> {
    let (row, observation) = parent(catalog, &compiled.fields)?;
    let owner = observation.key().clone();
    let parent_plan = catalog
        .lookup("iam", "ListRoles")
        .ok_or("parent plan missing")?;
    let tag_plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag plan missing")?;
    let request = empty()?;
    let context = ChildContext {
        parent_plan,
        plan: tag_plan,
        request: &request,
        sweep,
        discovery: &bytes::Bytes::new(),
        discovery_digest: inventory_core::record::ContentHash::from_bytes([0; 32]),
        branch: None,
    };
    let mut budget =
        super::super::super::child::PageContextBudget::new(&DiscoveryContext::empty(), 0)?;
    let mut child = child_work(&context, &row, &observation, &mut budget)?
        .ok_or("dedicated endpoint child not scheduled")?;
    child.mark_scope_member(owner.id.clone());
    let scope = ScopeKey::new(
        owner.account.clone(),
        owner.region.clone(),
        ServiceId::parse("iam")?,
        OperationId::parse("ListRoles")?,
        None,
    )?;
    store
        .seed_planned(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            empty()?.into_bytes(),
        )?])
        .await?;
    let lease = claim(store, sweep, 0).await?;
    store
        .commit_page(PageCommit {
            lease,
            observations: vec![observation],
            edges: vec![],
            unresolved: vec![],
            tags: vec![TagObservation::new(
                owner.clone(),
                TagCoverage::Complete,
                vec![Tag::new("known", "old")?],
            )?],
            next_token: None,
            continuation_digest: None,
            children: vec![child],
            done: true,
            observed_at_ms: 1,
        })
        .await?;
    Ok(owner)
}

pub(super) async fn claim(store: &PgStore, sweep: &SweepId, now: i64) -> TestResult<WorkLease> {
    Ok(store
        .claim(sweep, now, 1000)
        .await?
        .ok_or("pending work missing")?)
}

pub(super) async fn xml(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,

    tags: Option<&[(&str, &str)]>,
    marker: Option<&str>,
) -> TestResult<call::DecodedResponse> {
    let pairs = tags
        .map(|pairs| {
            format!(
                "<Tags>{}</Tags>",
                pairs
                    .iter()
                    .map(|(key, value)| format!(
                        "<member><Key>{key}</Key><Value>{value}</Value></member>"
                    ))
                    .collect::<String>()
            )
        })
        .unwrap_or_default();
    let token = marker.map_or_else(
        || "<IsTruncated>false</IsTruncated>".to_owned(),
        |token| format!("<IsTruncated>true</IsTruncated><Marker>{token}</Marker>"),
    );
    let body = format!(
        "<ListRoleTagsResponse xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><ListRoleTagsResult>{pairs}{token}</ListRoleTagsResult></ListRoleTagsResponse>"
    );
    let fields = crate::sdk_test_support::production_fields()?;
    let role_name = fields.id("RoleName").ok_or("RoleName field missing")?;
    let input = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
        Key::Field(role_name),
        Value::Text("owner".to_owned()),
    )])))?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("text/xml"),
    );
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        bytes::Bytes::from(body),
    )])
    .await?;
    let context = replay.context("us-east-1").await?;
    let page = crate::sdk_test_support::invoke(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(&input)?,
    )
    .await?;
    Ok(call::DecodedResponse {
        http_version: page.http_version,
        record: page.record,
        headers: page.headers,
    })
}

pub(super) fn consume(
    catalog: &RuntimeCatalog<'_>,
    lease: &WorkLease,
    response: call::DecodedResponse,
    cap: u32,
) -> TestResult<PageParts> {
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag plan missing")?;
    Ok(prepare_page(
        catalog,
        lease.scope().account(),
        cap,
        lease,
        plan,
        decode_cursor(lease.token())?,
        response,
    )?)
}

pub(super) async fn commit(
    store: &PgStore,
    lease: WorkLease,
    parts: PageParts,
    at: i64,
) -> TestResult<inventory_engine::inventory::CommitResult> {
    assert!(
        parts.observations.is_empty(),
        "tag endpoint invented resource observations"
    );
    assert!(parts.references.is_empty());
    let done = parts.next.is_none();
    let continuation_digest = parts
        .next
        .as_ref()
        .and_then(|advance| advance.continuation_digest);
    Ok(store
        .commit_page(PageCommit {
            lease,
            observations: parts.observations,
            edges: vec![],
            unresolved: parts.references,
            tags: parts.tags,
            next_token: parts.next.map(|advance| advance.cursor.into_bytes()),
            continuation_digest,
            children: parts.children,
            done,
            observed_at_ms: at,
        })
        .await?)
}

pub(super) async fn tags(
    store: &PgStore,
    owner: &ResourceKey,
) -> TestResult<Vec<(String, String)>> {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let page = snapshot.tags_for(owner, None, 100).await?;
    assert!(page.next.is_none());
    snapshot.finish().await?;
    Ok(page
        .tags
        .into_iter()
        .map(|tag| (tag.key, tag.value))
        .collect())
}

pub(super) fn pair(
    tags: &[inventory_core::inventory::TagObservation],
) -> TestResult<&inventory_core::inventory::TagObservation> {
    assert_eq!(tags.len(), 1);
    Ok(tags.first().ok_or("owner tag snapshot missing")?)
}
