use super::*;
#[path = "authority_tests/completion.rs"]
mod completion;
#[path = "authority_tests/parents.rs"]
mod parents;
#[path = "authority_tests/partition.rs"]
mod partition;
use super::fixture::compiled_branched;
use inventory_core::{
    catalog::runtime::ContextProjectionPlan,
    inventory::{DiscoveryFrame, ScopeOutcome},
    record::{Exclusions, FieldId, Key, Value},
};
use inventory_engine::inventory::WorkLease;

fn portal_observation(
    catalog: &RuntimeCatalog<'_>,
    operation: &str,
    id: &str,
    name: &str,
) -> TestResult<Observation> {
    let plan = catalog
        .lookup("workspaces-web", operation)
        .ok_or("authority plan absent")?;
    let mut resource = key()?;
    resource.id = ResourceId::parse(id)?;
    let record = Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(5)?), Value::Text(id.to_owned())),
        (Key::Field(FieldId::new(3)?), Value::Text(name.to_owned())),
    ])))?;
    Ok(
        Observation::new(resource, record, &Exclusions::none(), Some(name.into()))?
            .with_facet_precedence(plan.facet_precedence()),
    )
}

fn contextual_work(
    sweep: &SweepId,
    ordinal: u32,
    parent: Option<ResourceKey>,
) -> TestResult<WorkSpec> {
    let selected = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(5)?),
        Value::Text(PORTAL.to_owned()),
    )])))?;
    let empty = Record::encode(&Value::Map(BTreeMap::new()))?;
    let projection = ContextProjectionPlan {
        selected: vec![vec![FieldId::new(5)?].into_boxed_slice()].into_boxed_slice(),
        ..ContextProjectionPlan::default()
    };
    let context = DiscoveryContext::empty().push(DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: ServiceId::parse("workspaces-web")?,
            operation: OperationId::parse("ListPortals")?,
            ordinal,
            branch: None,
        },
        &projection,
        &selected,
        &empty,
        &empty,
    )?)?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("GetPortal")?,
        parent,
    )?
    .with_context(context.discriminator()?);
    Ok(
        WorkSpec::new(sweep.clone(), scope, None, selected.into_bytes())?
            .with_context(context.encode()?)?,
    )
}

async fn page(
    store: &PgStore,
    lease: WorkLease,
    observations: Vec<Observation>,
    children: Vec<WorkSpec>,
    at: i64,
) -> TestResult {
    store
        .commit_page(PageCommit {
            lease,
            observations,
            children,
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            done: true,
            observed_at_ms: at,
        })
        .await?;
    Ok(())
}

struct SingleFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    sweep: &'a str,
    ordinal: u32,
    positive: bool,
    at: i64,
}

async fn single(store: &PgStore, fixture: &SingleFixture<'_>) -> TestResult {
    let catalog = fixture.catalog;
    let sweep = fixture.sweep;
    let ordinal = fixture.ordinal;
    let positive = fixture.positive;
    let at = fixture.at;
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    crate::test_store::seed_under_root(store, vec![contextual_work(&owned_sweep, ordinal, None)?])
        .await?;
    let lease = store
        .claim(&owned_sweep, at, 10_000)
        .await?
        .ok_or("authority lease absent")?;
    let observations = if positive {
        vec![portal_observation(catalog, "GetPortal", PORTAL, "stable")?]
    } else {
        Vec::new()
    };
    page(store, lease, observations, Vec::new(), at.saturating_add(1)).await
}

async fn pair(
    store: &PgStore,
    sweep: &str,
    ordinal: u32,
    at: i64,
) -> TestResult<(WorkLease, WorkLease)> {
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    crate::test_store::seed_under_root(
        store,
        vec![
            contextual_work(&owned_sweep, ordinal, None)?,
            contextual_work(
                &owned_sweep,
                ordinal.checked_add(1).ok_or("ordinal overflow")?,
                None,
            )?,
        ],
    )
    .await?;
    let first = store
        .claim(&owned_sweep, at, 10_000)
        .await?
        .ok_or("first duplicate context absent")?;
    let second = store
        .claim(&owned_sweep, at, 10_000)
        .await?
        .ok_or("second duplicate context absent")?;
    assert_ne!(first.scope().context(), second.scope().context());
    assert_eq!(first.bindings(), second.bindings());
    Ok((first, second))
}

async fn ownership(pool: &PgPool) -> TestResult<(i64, i64)> {
    let row = sqlx::query("SELECT count(*) AS owners,max(missing_complete)::bigint AS misses FROM resource_scopes WHERE id=$1")
        .bind(PORTAL)
        .fetch_one(pool)
        .await?;
    let result = (row.try_get("owners")?, row.try_get("misses")?);
    Ok(result)
}

async fn owner_miss_counts(pool: &PgPool) -> TestResult<Vec<i64>> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT missing_complete FROM resource_scopes WHERE id=$1 ORDER BY scope_key",
    )
    .bind(PORTAL)
    .fetch_all(pool)
    .await?)
}

async fn owner_work_scopes(pool: &PgPool) -> TestResult<Vec<Vec<u8>>> {
    Ok(sqlx::query_scalar::<_, Vec<u8>>(
        "SELECT work_scope_key FROM resource_scopes WHERE id=$1 ORDER BY scope_key",
    )
    .bind(PORTAL)
    .fetch_all(pool)
    .await?)
}

async fn first_seen(pool: &PgPool) -> TestResult<i64> {
    let first_seen = sqlx::query_scalar("SELECT first_seen FROM resources WHERE id=$1")
        .bind(PORTAL)
        .fetch_one(pool)
        .await?;
    Ok(first_seen)
}
