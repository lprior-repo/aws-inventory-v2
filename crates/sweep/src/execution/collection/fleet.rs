use super::*;
use crate::execution::{ResumeMode, SharedSweep, SweepTarget, shared};
use inventory_core::inventory::Region;

pub(in crate::execution) async fn collect_shared(
    shared: &SharedSweep<'_, '_>,
    store: &impl InventoryStore,
    config: &SweepConfig,
    credentials: &impl CredentialSource,
    resources: &Resources,
    target: SweepTarget<'_>,
    progress: &Progress,
) -> Result<SweepSummary, SweepError> {
    let bootstrap = resources.bootstrap(shared.catalog(), config, credentials, &shared.services);
    store.validate_runtime_catalog(shared.catalog()).await?;
    let started = Instant::now();
    let reservation = shared::reserve(Some(&shared.pages), 1, &resources.executor).await?;
    let account = verified_account(&bootstrap, target).await?;
    let pending = pending_sweep(store, target, &account).await?;
    drop(reservation);
    let mut metrics = crate::SweepMetrics {
        bootstrap_ms: elapsed_ms(started),
        ..Default::default()
    };
    let context = RuntimeContext {
        bootstrap,
        store,
        account,
        lease_ms: resources.lease_ms,
        endpoints: Default::default(),
        consumers: page::consumer_index::ConsumerIndexRef::Shared(&shared.index),
        child_scope_census: Default::default(),
        bulk_lambda: None,
        lambda_versions: None,
        evidence: evidence::Evidence::default(),
        lead_roots: Default::default(),
        page_slots: Some(&shared.pages),
        progress,
    };
    // Regions are validated before any sweep row or manifest is published.
    let regions = discover_target_regions(&context, target.regions).await?;
    let requested = requested_regions(target);
    let resuming = pending.is_some();
    let sweep = match pending {
        Some(sweep) => sweep,
        None => SweepId::new(uuid::Uuid::new_v4().to_string())?,
    };
    // The plan is persisted before any root is seeded.
    let planned = enumeration_work(&context, &sweep, &regions)?;
    // A sweep started before plans were persisted finishes without one.
    let unplanned = resuming
        && store
            .create_sweep_manifest(&sweep, &context.account)
            .await
            .is_ok();
    if !unplanned {
        let plan = root_plan(
            &context.account,
            target.partition,
            *store.registry().digest(),
            &planned.0,
        )?;
        store
            .create_fleet_sweep_manifest_with_plan(
                &sweep,
                &context.account,
                requested.as_deref(),
                &plan,
            )
            .await?;
    }
    if resuming {
        store.resume_sweep(&sweep, &context.account).await?;
    }
    let mut summary = seed_and_drain(
        &context,
        &sweep,
        &mut metrics,
        regions.clone(),
        planned,
        "region count overflow",
    )
    .await?;
    summary.enabled_regions = regions
        .iter()
        .filter_map(|region| match region {
            Region::Global => None,
            Region::Regional(region) => Some(region.as_str().to_owned()),
        })
        .collect();
    resources.complete(&mut metrics);
    summary.metrics = metrics;
    Ok(summary)
}

// Identity is verified before any account manifest, root work or resources
// are written. A misconfigured profile cannot inventory the wrong target.
async fn verified_account(
    bootstrap: &BootstrapContext<'_, '_, impl CredentialSource>,
    target: SweepTarget<'_>,
) -> Result<AccountId, SweepError> {
    let account = bootstrap_account(bootstrap).await?;
    if &account != target.account {
        return Err(SweepError::Operation(
            "credential account does not match fleet target",
        ));
    }
    Ok(account)
}

async fn pending_sweep(
    store: &impl InventoryStore,
    target: SweepTarget<'_>,
    account: &AccountId,
) -> Result<Option<SweepId>, SweepError> {
    if target.resume == ResumeMode::Fresh {
        return Ok(None);
    }
    let pending = store.discover_active_sweep_for(account).await?;
    if pending.is_none() && target.resume == ResumeMode::Required {
        return Err(SweepError::Operation("no pending account sweep to resume"));
    }
    Ok(pending)
}

// The persisted selection is the request, not the discovered regions: a
// resume must name the same regions (None meaning all enabled regions).
fn requested_regions(target: SweepTarget<'_>) -> Option<Vec<String>> {
    target.regions.map(|regions| {
        regions
            .iter()
            .map(|region| region.as_str().to_owned())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    })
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
    let Some(requested) = requested else {
        return Ok(regions);
    };
    let mut remaining: std::collections::BTreeSet<_> =
        requested.iter().map(RegionId::as_str).collect();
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
