use super::*;
use inventory_engine::inventory::{SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode};

pub(super) async fn commit_dedicated_child_scope(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    page_at: i64,
    tag_at: i64,
    tags: &[(&str, &str)],
    coverage: TagCoverage,
) -> TestResult<()> {
    let child_lease = planned_dedicated_child_lease(store, &resource, sweep, page_at).await?;
    let tag = tag_observation(resource, TagSource::Dedicated, coverage, tags)?
        .with_observed_at_ms(tag_at)?;
    let child_page = tag_page(child_lease, page_at, vec![tag]);
    store.commit_page(child_page).await?;
    Ok(())
}

pub(super) async fn commit_reconciled_dedicated_child_scope(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    observed_at: i64,
    evidence_tags: &[(&str, &str)],
    page_tags: &[(&str, &str)],
) -> TestResult<()> {
    let file = snapshot_file_for_scope(
        &resource,
        TagSource::Dedicated,
        observed_at,
        sweep,
        evidence_tags,
        "example",
        "ListThings0",
    )?;
    let evidence = snapshot_evidence(&file)?;
    let snapshot = read_snapshot(&file)?;
    let lease = planned_dedicated_child_lease(store, &resource, sweep, observed_at).await?;
    let tag = tag_observation(
        resource,
        TagSource::Inline,
        TagCoverage::Complete,
        page_tags,
    )?;
    let page = tag_page(lease, observed_at, vec![tag]);
    snapshot
        .reconciled_page_commit(page, &evidence)?
        .commit(store)
        .await?;
    Ok(())
}

pub(super) async fn commit_adverse_dedicated_child_scope(
    store: &PgStore,
    resource: ResourceKey,
    sweep: &str,
    page_at: i64,
    detail_at: i64,
    coverage: TagCoverage,
) -> TestResult<()> {
    let detail = TagHistory::new(
        resource.clone(),
        coverage,
        TagSource::Dedicated,
        detail_at,
        Some(page_at),
        Vec::new(),
    )?;
    let file = snapshot_file_from_histories_for_scope(
        std::slice::from_ref(&detail),
        sweep,
        "example",
        "ListThings0",
    )?;
    let evidence = snapshot_evidence(&file)?;
    let snapshot = read_snapshot(&file)?;
    let lease = planned_dedicated_child_lease(store, &resource, sweep, page_at).await?;
    let page_tag = tag_observation(
        resource,
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", "page")],
    )?;
    let page = tag_page(lease, page_at, vec![page_tag]);
    snapshot
        .reconciled_page_commit(page, &evidence)?
        .commit(store)
        .await?;
    Ok(())
}

fn tag_page(
    lease: inventory_engine::inventory::WorkLease,
    observed_at: i64,
    tags: Vec<TagObservation>,
) -> PageCommit {
    PageCommit {
        lease,
        observations: Vec::new(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags,
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms: observed_at,
    }
}

pub(super) async fn seed_dedicated_child_membership(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
) -> TestResult<()> {
    let child_lease = planned_dedicated_child_lease(store, resource, sweep, page_at).await?;
    store
        .commit_page(tag_page(child_lease, page_at, Vec::new()))
        .await?;
    Ok(())
}

pub(super) async fn planned_dedicated_child_lease(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    plan_dedicated_child(store, resource, sweep, page_at, Vec::new()).await
}

pub(super) async fn inline_root_dedicated_child_lease(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
    tag_at: i64,
    value: &str,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    let tag = tag_observation(
        resource.clone(),
        TagSource::Inline,
        TagCoverage::Complete,
        &[("team", value)],
    )?
    .with_observed_at_ms(tag_at)?;
    plan_dedicated_child(store, resource, sweep, page_at, vec![tag]).await
}

async fn plan_dedicated_child(
    store: &PgStore,
    resource: &ResourceKey,
    sweep: &str,
    page_at: i64,
    root_tags: Vec<TagObservation>,
) -> TestResult<inventory_engine::inventory::WorkLease> {
    let sweep_id = SweepId::new(sweep.to_owned())?;
    let root_scope = ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        resource.account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(selection, *store.registry().digest(), [&root_scope])?;
    store
        .create_sweep_manifest_with_plan(&sweep_id, &resource.account, &plan)
        .await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep_id.clone(),
            root_scope,
            None,
            Vec::new(),
        )?])
        .await?;
    let root_lease = store
        .claim(&sweep_id, page_at.saturating_sub(1), 60_000)
        .await?
        .ok_or("missing planned root lease")?;
    let child_scope = ScopeKey::new(
        resource.account.clone(),
        resource.region.clone(),
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        Some(resource.clone()),
    )?;
    let mut child = WorkSpec::new(sweep_id.clone(), child_scope, None, Vec::new())?;
    child.mark_scope_member(resource.id.clone());
    let mut root_page = page_commit_from_lease(root_lease, resource.clone(), page_at, root_tags)?;
    root_page.children.push(child);
    store.commit_page(root_page).await?;
    store
        .claim_batch(&sweep_id, page_at.saturating_sub(1), 60_000, 1)
        .await?
        .pop()
        .ok_or_else(|| "missing dedicated child lease".into())
}
