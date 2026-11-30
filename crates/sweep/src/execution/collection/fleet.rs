use super::*;
use crate::execution::{ResumeMode, SharedSweep, SweepTarget, shared};

pub(in crate::execution) async fn collect_shared(
    shared: &SharedSweep<'_, '_>,
    store: &impl InventoryStore,
    config: &SweepConfig,
    credentials: &impl CredentialSource,
    resources: &Resources,
    target: SweepTarget<'_>,
    progress: &Progress,
) -> Result<SweepSummary, SweepError> {
    let bootstrap = resources.bootstrap(shared.catalog(), config, credentials);
    store.validate_catalog(shared.catalog().raw_bytes()).await?;
    let started = Instant::now();
    let reservation = shared::reserve(Some(&shared.pages), 1, &resources.executor).await?;
    let (sweep, account) = initialize_target(&bootstrap, store, target).await?;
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
        page_slots: Some(&shared.pages),
        progress,
    };
    let mut summary = drain_target(&context, &sweep, target, &mut metrics).await?;
    resources.complete(&mut metrics);
    summary.metrics = metrics;
    Ok(summary)
}

async fn initialize_target(
    bootstrap: &BootstrapContext<'_, '_, impl CredentialSource>,
    store: &impl InventoryStore,
    target: SweepTarget<'_>,
) -> Result<(SweepId, AccountId), SweepError> {
    // Identity is verified before any account manifest, root work or resources
    // are written. A misconfigured profile cannot inventory the wrong target.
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
    store.create_sweep_manifest(&sweep, &account).await?;
    Ok((sweep, account))
}

async fn drain_target(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    target: SweepTarget<'_>,
    metrics: &mut crate::SweepMetrics,
) -> Result<SweepSummary, SweepError> {
    let started = Instant::now();
    let regions = if context.consumers.requires_region_discovery() {
        let reservation =
            shared::reserve(context.page_slots, 1, context.bootstrap.executor).await?;
        let regions = discover_regions(context).await?;
        drop(reservation);
        select_regions(regions, target.regions)?
    } else {
        Vec::new()
    };
    let root_scopes = seed_enumerations(context, sweep, &regions).await?;
    let region_count =
        u32::try_from(regions.len()).map_err(|_| SweepError::Operation("region count overflow"))?;
    context.progress.emit(|| ProgressEvent::Started {
        sweep: sweep.as_str().to_owned(),
        account: context.account.as_str().to_owned(),
        regions: region_count,
        root_scopes,
    });
    metrics.seed_ms = elapsed_ms(started);
    let budget = match context.bootstrap.config.slice_timeout_secs {
        Some(seconds) => SliceBudget::starting_at(now_ms()?, seconds),
        None => SliceBudget::unbounded(),
    };
    timed_drain(context, sweep, budget, metrics).await
}

fn select_regions(
    regions: Vec<Region>,
    requested: Option<&[RegionId]>,
) -> Result<Vec<Region>, SweepError> {
    let Some(requested) = requested else {
        return Ok(regions);
    };
    let requested: std::collections::BTreeSet<_> = requested.iter().map(RegionId::as_str).collect();
    let selected: Vec<_> = regions
        .into_iter()
        .filter(|region| requested.contains(region.as_str()))
        .collect();
    if selected.len() != requested.len() {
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
                vec![Region::Regional(east.clone()), Region::Regional(west)],
                Some(std::slice::from_ref(&east))
            )?,
            vec![Region::Regional(east)]
        );
        Ok(())
    }
}
