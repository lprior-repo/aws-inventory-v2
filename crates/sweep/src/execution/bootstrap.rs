#[cfg(test)]
use super::PlanScope;
use super::{
    AccountId, BootstrapContext, CallablePlan, CredentialSource, InventoryStore, PlanPurpose,
    Region, RegionId, RuntimeCatalog, RuntimeContext, SweepError, call, input, narrow_regions,
    parse_regions, record, resolved_endpoints, unique_purpose,
};
use inventory_core::{catalog::runtime::ItemPlan, record::FieldId};

pub(super) async fn bootstrap_account(
    context: &BootstrapContext<'_, '_, impl CredentialSource>,
) -> Result<AccountId, SweepError> {
    let plan = unique_purpose(context.catalog, |purpose| {
        matches!(purpose, PlanPurpose::AccountIdentity { .. })
    })?;
    let PlanPurpose::AccountIdentity { account_path } = plan.purpose() else {
        return Err(SweepError::Operation(
            "account identity plan purpose changed",
        ));
    };
    let response = execute(context, plan, None).await?;
    account_id(&response.record, account_path)
}

pub(crate) fn account_id(
    response: &inventory_core::record::Record,
    path: &[FieldId],
) -> Result<AccountId, SweepError> {
    let value = record::path_value(response.root(), path)?.ok_or(SweepError::Operation(
        "account identity response omitted account",
    ))?;
    let account = match value {
        inventory_core::record::ValueRef::Text(text_value) => text_value,
        inventory_core::record::ValueRef::Null
        | inventory_core::record::ValueRef::Bool(_)
        | inventory_core::record::ValueRef::Int(_)
        | inventory_core::record::ValueRef::Float(_)
        | inventory_core::record::ValueRef::Bytes(_)
        | inventory_core::record::ValueRef::Time(_)
        | inventory_core::record::ValueRef::List(_)
        | inventory_core::record::ValueRef::Map(_) => {
            return Err(SweepError::Operation("account identity value is not text"));
        }
    };
    AccountId::parse(account).map_err(SweepError::from)
}

pub(super) async fn discover_regions(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
) -> Result<Vec<Region>, SweepError> {
    discover_account_regions(&context.bootstrap, &context.account).await
}

pub(super) async fn discover_account_regions(
    context: &BootstrapContext<'_, '_, impl CredentialSource>,
    account: &AccountId,
) -> Result<Vec<Region>, SweepError> {
    let plan = region_plan(context.catalog)?;
    regions_for_plan(context, plan, Some(account)).await
}

fn region_plan<'a, 'b>(
    catalog: &'a RuntimeCatalog<'b>,
) -> Result<&'a CallablePlan<'b>, SweepError> {
    unique_purpose(catalog, |purpose| {
        matches!(purpose, PlanPurpose::RegionDiscovery { .. })
    })
}

pub(super) async fn standalone_discovery(
    context: &BootstrapContext<'_, '_, impl CredentialSource>,
) -> Result<(AccountId, Vec<Region>), SweepError> {
    use inventory_core::catalog::runtime::BindingSource;
    let plan = region_plan(context.catalog)?;
    let independent = plan.effective_bindings(None).all(|binding| {
        matches!(
            binding.source,
            BindingSource::Fixed(_) | BindingSource::Region | BindingSource::RegionList
        )
    });
    if context.config.resume || !independent {
        let account = bootstrap_account(context).await?;
        let regions = regions_for_plan(context, plan, Some(&account)).await?;
        return Ok((account, regions));
    }
    tokio::try_join!(biased;
        bootstrap_account(context),
        regions_for_plan(context, plan, None),
    )
}

static REGION_CACHE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Vec<Region>>>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
async fn regions_for_plan(
    context: &BootstrapContext<'_, '_, impl CredentialSource>,
    plan: &CallablePlan<'_>,
    account: Option<&AccountId>,
) -> Result<Vec<Region>, SweepError> {
    let requested = context.config.requested_region()?;
    let key = account.map(|a| a.as_str().to_owned()).unwrap_or_else(|| "bootstrap".to_owned());
    if let Ok(mut guard) = REGION_CACHE.lock() {
        if let Some(regions) = guard.get(&key) { return narrow_regions(regions.clone(), requested.clone()); }
    }
    let (regions_path, region_name_path) = region_paths(plan)?;
    let response = execute(context, plan, account).await?;
    let rows = record::item_records(&response.record, &ItemPlan::Path(regions_path.into()))?;
    let regions = narrow_regions(parse_regions(&rows, region_name_path)?, requested)?;
    if let Ok(mut guard) = REGION_CACHE.lock() { guard.insert(key, regions.clone()); }
    Ok(regions)
}

fn region_paths<'a>(
    plan: &'a CallablePlan<'_>,
) -> Result<(&'a [FieldId], &'a [FieldId]), SweepError> {
    match plan.purpose() {
        PlanPurpose::RegionDiscovery {
            regions_path,
            region_name_path,
            ..
        } => Ok((regions_path, region_name_path)),
        PlanPurpose::Enumeration
        | PlanPurpose::AccountIdentity { .. }
        | PlanPurpose::EndpointDiscovery
        | PlanPurpose::TagEndpoint(_) => Err(SweepError::Operation(
            "region discovery plan purpose changed",
        )),
    }
}

async fn execute(
    context: &BootstrapContext<'_, '_, impl CredentialSource>,
    plan: &CallablePlan<'_>,
    account: Option<&AccountId>,
) -> Result<call::DecodedResponse, SweepError> {
    let region = Region::Regional(context.home.clone());
    let endpoint = resolve_endpoint(
        context.catalog,
        plan,
        context.home,
        context.resolved_endpoints,
    )?;
    let base = input::root_bindings(plan, account, Some(&region))?;
    call::Call {
        services: context.services.as_ref(),
        context: context.client,
        executor: context.executor,
        plan,
        endpoint: &endpoint,
        endpoint_override: if context.client.requires_regional_scope() {
            None
        } else {
            context.config.endpoint_override()?
        },
        endpoint_url: None,
        base: &base,
        fields: &[],
        metrics: context.metrics,
        account: account.map_or(crate::bucket::BOOTSTRAP_ACCOUNT, AccountId::as_str),
        scope: &region,
    }
    .run()
    .await
}

pub(super) fn resolve_endpoint(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    region: &RegionId,
    endpoints: &resolved_endpoints::ResolvedEndpoints,
) -> Result<std::sync::Arc<inventory_core::catalog::runtime::ResolvedEndpoint>, SweepError> {
    endpoints.resolve(catalog, plan, region)
}

#[cfg(test)]
#[path = "bootstrap/wire_tests.rs"]
mod wire_tests;
