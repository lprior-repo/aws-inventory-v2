use super::{
    AccountId, BootstrapContext, CredentialSource, Instant, InventoryStore, Progress, RegionId,
    Resources, RuntimeContext, SweepConfig, SweepError, SweepId, SweepSummary, WorkSpec,
    bootstrap_account, collection, discover_regions, elapsed_ms, evidence, lambda, page,
    seed_and_drain,
};
use crate::execution::{ResumeMode, SharedSweep, SweepTarget, shared};
use inventory_core::inventory::Region;

pub(in crate::execution) struct SharedCollection<'a, 'b, S: InventoryStore, C: CredentialSource> {
    pub shared: &'a SharedSweep<'a, 'b>,
    pub store: &'a S,
    pub config: &'a SweepConfig,
    pub credentials: &'a C,
}

pub(in crate::execution) async fn collect_shared<S: InventoryStore, C: CredentialSource>(
    collection: SharedCollection<'_, '_, S, C>,
    resources: &Resources,
    target: SweepTarget<'_>,
    progress: &Progress,
) -> Result<SweepSummary, SweepError> {
    let SharedCollection {
        shared,
        store,
        config,
        credentials,
    } = collection;
    let bootstrap = resources.bootstrap(shared.catalog(), config, credentials, &shared.services);
    store.validate_runtime_catalog(shared.catalog()).await?;
    let started = Instant::now();
    let reservation = shared::reserve(Some(&shared.pages), 1, &resources.executor).await?;
    let (sweep, account, resuming) = initialize_target(&bootstrap, store, target).await?;
    drop(reservation);
    let mut metrics = crate::SweepMetrics {
        bootstrap_ms: elapsed_ms(started),
        ..Default::default()
    };
    let context = RuntimeContext {
        bootstrap,
        store,
        account: account.clone(),
        lease_ms: resources.lease_ms,
        endpoints: Default::default(),
        consumers: page::consumer_index::ConsumerIndexRef::Shared(&shared.index),
        child_scope_census: Default::default(),
        bulk_lambda: lambda::bulk_version_field(shared.catalog(), &[])?,
        lambda_versions: None,
        evidence: evidence::Evidence::default(),
        lead_roots: Default::default(),
        page_slots: Some(&shared.pages),
        repeat_scan: crate::repeat_scan::State::default(),
        progress,
    };
    let regions = discover_target_regions(&context, target.regions).await?;
    let home = resources.home.clone();
    let filtered = target.regions.is_some();
    let selected_regions: Vec<Region> = target.regions.map_or_else(Vec::new, |next_regions| {
        next_regions.iter().cloned().map(Region::Regional).collect()
    });
    let admit = async |work: &[WorkSpec]| {
        if resuming && store.create_sweep_manifest(&sweep, &account).await.is_ok() {
            return Ok(());
        }
        match collection::plan_for_work(
            store,
            collection::WorkPlanSelection {
                account: &account,
                home: &home,
                work,
                filtered,
                selected_regions: selected_regions.clone(),
            },
        )? {
            Some(plan) => {
                context
                    .repeat_scan
                    .store_plan_fingerprint(plan.authority_fingerprint());
                store
                    .create_sweep_manifest_with_plan(&sweep, &account, &plan)
                    .await?
            }
            None => store.create_sweep_manifest(&sweep, &account).await?,
        }
        Ok(())
    };
    let mut summary = seed_and_drain(crate::execution::collection::SeedAndDrain {
        context: &context,
        sweep: &sweep,
        metrics: &mut metrics,
        discover: std::future::ready(Ok(regions.clone())),
        region_overflow: "region count overflow",
        admit,
    })
    .await?;
    summary.enabled_regions = regions
        .iter()
        .filter_map(|region| match region {
            Region::Global => None,
            Region::Regional(regional_region) => Some(regional_region.as_str().to_owned()),
        })
        .collect();
    resources.complete(&mut metrics);
    summary.metrics = metrics;
    Ok(summary)
}

async fn initialize_target(
    bootstrap: &BootstrapContext<'_, '_, impl CredentialSource>,
    store: &impl InventoryStore,
    target: SweepTarget<'_>,
) -> Result<(SweepId, AccountId, bool), SweepError> {
    let account = bootstrap_account(bootstrap).await?;
    if &account != target.account {
        return Err(SweepError::Operation(
            "credential account does not match fleet target",
        ));
    }
    let pending = if target.resume == ResumeMode::Fresh {
        None
    } else {
        store.discover_active_sweep_for(&account).await?
    };
    let resuming = pending.is_some();
    let sweep = match (pending, target.resume) {
        (Some(sweep), _) => {
            store.resume_sweep(&sweep, &account).await?;
            sweep
        }
        (None, ResumeMode::Required) => {
            return Err(SweepError::Operation("no pending account sweep to resume"));
        }
        (None, _) => SweepId::new(uuid::Uuid::new_v4().to_string())?,
    };
    Ok((sweep, account, resuming))
}

async fn discover_target_regions(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    requested: Option<&[RegionId]>,
) -> Result<Vec<Region>, SweepError> {
    if !context.consumers.requires_region_discovery() {
        return Ok(Vec::new());
    }
    let reservation = shared::reserve(context.page_slots, 1, context.bootstrap.executor).await?;
    let regions = discover_regions(context).await?;
    drop(reservation);
    select_regions(regions, requested)
}

fn select_regions(
    regions: Vec<Region>,
    requested: Option<&[RegionId]>,
) -> Result<Vec<Region>, SweepError> {
    let Some(present_requested) = requested else {
        return Ok(regions);
    };
    let mut remaining: std::collections::BTreeSet<_> =
        present_requested.iter().map(RegionId::as_str).collect();
    let selected: Vec<_> = regions
        .into_iter()
        .filter(|region| remaining.remove(region.as_str()))
        .collect();
    if !remaining.is_empty() {
        return Err(SweepError::Operation(
            "a fleet region was not returned by enabled-region discovery",
        ));
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_selection_rejects_disabled_or_unreturned_regions()
    -> Result<(), Box<dyn std::error::Error>> {
        let east = RegionId::parse("us-east-1")?;
        let west = RegionId::parse("us-west-2")?;
        assert!(
            select_regions(
                vec![Region::Regional(east.clone())],
                Some(std::slice::from_ref(&west))
            )
            .is_err()
        );
        assert_eq!(
            select_regions(
                vec![
                    Region::Regional(east.clone()),
                    Region::Regional(west.clone()),
                ],
                Some(std::slice::from_ref(&east))
            )?,
            vec![Region::Regional(east.clone())]
        );
        assert!(
            select_regions(
                vec![
                    Region::Regional(east.clone()),
                    Region::Regional(east.clone())
                ],
                Some(&[east.clone(), west.clone()])
            )
            .is_err()
        );
        assert_eq!(
            select_regions(
                vec![
                    Region::Regional(east.clone()),
                    Region::Regional(east.clone()),
                    Region::Regional(west.clone()),
                    Region::Regional(west.clone()),
                ],
                Some(&[west.clone(), east.clone()])
            )?,
            vec![Region::Regional(east), Region::Regional(west)]
        );
        Ok(())
    }
}
