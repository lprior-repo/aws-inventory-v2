mod cache;
mod lease;

use super::{InventoryStore, RuntimeContext};
use crate::{CredentialSource, SweepError, call, input, record};
pub(crate) use cache::EndpointCache;
use inventory_core::{
    catalog::runtime::{CallablePlan, RequestRouting, ResolvedEndpoint, RuntimeCatalog},
    record::{Record, ValueRef},
};
use inventory_engine::limiter::{ApiError, ApiExecutor};
pub(crate) use lease::lease;
use std::{sync::Arc, time::Duration};

const MAX_ENDPOINTS: usize = 16;
const MAX_TTL_MINUTES: i64 = 1440;

pub(super) struct RequestEndpoint {
    pub(super) modeled: Arc<ResolvedEndpoint>,
    discovered_url: Option<Arc<str>>,
}

impl RequestEndpoint {
    pub(super) fn discovered_url(&self) -> Option<&str> {
        self.discovered_url.as_deref()
    }
}

pub(super) async fn resolve(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    endpoint: Arc<ResolvedEndpoint>,
) -> Result<RequestEndpoint, SweepError> {
    let RequestRouting::Discovered { operation, .. } = plan.routing() else {
        return Ok(RequestEndpoint {
            modeled: endpoint,
            discovered_url: None,
        });
    };
    let key = crate::lookup::Key(
        plan.service_name(),
        context.account.as_str(),
        &endpoint.signing_region,
    );
    let discovered = context.endpoints.resolve_borrowed(
        &key,
        context.bootstrap.client.cancellation(),
        || async {
            let response = discover(context, plan, operation, &endpoint).await?;
            endpoint_lease(plan, &response.record, &endpoint.signing_region)
        },
    );
    let url = until_cancelled(context.bootstrap.executor, discovered).await?;
    Ok(RequestEndpoint {
        modeled: endpoint,
        discovered_url: Some(url),
    })
}

async fn until_cancelled<T>(
    executor: &ApiExecutor,
    work: impl Future<Output = Result<T, SweepError>>,
) -> Result<T, SweepError> {
    tokio::select! {
        biased;
        () = executor.cancelled() => Err(ApiError::Cancelled.into()),
        result = work => result,
    }
}

async fn discover(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    operation: &str,
    endpoint: &ResolvedEndpoint,
) -> Result<call::DecodedResponse, SweepError> {
    let discovery = lookup(context.bootstrap.catalog, plan, operation)?;
    let region = inventory_core::inventory::RegionId::parse(&endpoint.signing_region)?;
    let next_endpoint = resolve_endpoint(
        context.bootstrap.catalog,
        discovery,
        &region,
        context.bootstrap.resolved_endpoints,
    )?;
    discovery_call(context, discovery, &next_endpoint, region).await
}

pub(crate) fn lookup<'a, 'catalog>(
    catalog: &'a RuntimeCatalog<'catalog>,
    plan: &CallablePlan<'_>,
    operation: &str,
) -> Result<&'a CallablePlan<'catalog>, SweepError> {
    catalog
        .lookup(plan.service_name(), operation)
        .ok_or(SweepError::Operation(
            "reviewed endpoint discovery operation is missing",
        ))
}

pub(super) fn resolve_endpoint(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    region: &inventory_core::inventory::RegionId,
    endpoints: &super::resolved_endpoints::ResolvedEndpoints,
) -> Result<Arc<ResolvedEndpoint>, SweepError> {
    endpoints.resolve(catalog, plan, region)
}

async fn discovery_call(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    endpoint: &ResolvedEndpoint,
    region: inventory_core::inventory::RegionId,
) -> Result<call::DecodedResponse, SweepError> {
    let bootstrap = &context.bootstrap;
    let regional_region = inventory_core::inventory::Region::Regional(region);
    let base = input::root_bindings(plan, Some(&context.account), Some(&regional_region))?;
    call::Call {
        services: bootstrap.services.as_ref(),
        context: bootstrap.client,
        executor: bootstrap.executor,
        plan,
        endpoint,
        endpoint_override: if bootstrap.client.requires_regional_scope() {
            None
        } else {
            bootstrap.config.endpoint_override()?
        },
        endpoint_url: None,
        base: &base,
        fields: &[],
        metrics: bootstrap.metrics,
        account: context.account.as_str(),
        scope: &regional_region,
    }
    .run()
    .await
}

pub(crate) fn endpoint_lease(
    plan: &CallablePlan<'_>,
    response: &Record,
    region: &str,
) -> Result<(String, Duration), SweepError> {
    match plan.routing() {
        RequestRouting::Discovered {
            endpoints_path,
            address_path,
            cache_minutes_path,
            trusted_dns_suffix,
            ..
        } => lease(
            response,
            endpoints_path,
            address_path,
            cache_minutes_path,
            &trusted_dns_suffix.replace("{region}", region),
        ),
        RequestRouting::Regional
        | RequestRouting::FixedRegion { .. }
        | RequestRouting::S3
        | RequestRouting::S3MultiRegionAccessPoint { .. }
        | RequestRouting::S3Control
        | RequestRouting::S3Outposts
        | RequestRouting::S3ExpressControl => {
            Err(SweepError::Operation("endpoint discovery routing changed"))
        }
    }
}

#[cfg(test)]
mod tests;
