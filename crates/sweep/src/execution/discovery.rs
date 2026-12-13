mod lease;
use super::{InventoryStore, RuntimeContext};
use crate::{CredentialSource, SweepError, call, input, record};
use inventory_core::{
    catalog::runtime::{CallablePlan, RequestRouting, ResolvedEndpoint, RuntimeCatalog},
    record::{Record, ValueRef},
};
pub(crate) use lease::lease;
use std::{
    collections::BTreeMap,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, OnceCell};

const MAX_LEASES: usize = 256;
const MAX_ENDPOINTS: usize = 16;
const MAX_TTL_MINUTES: i64 = 1440;

#[derive(Default)]
pub(crate) struct EndpointCache(Mutex<BTreeMap<EndpointKey, Arc<EndpointEntry>>>);

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct EndpointKey {
    account: String,
    service: String,
    region: String,
}

struct Lease {
    endpoint: Arc<str>,
    expires: Instant,
}

struct EndpointEntry {
    lease: OnceCell<Lease>,
    created: Instant,
}

impl EndpointCache {
    async fn get_or_discover<F, Fut>(
        &self,
        key: EndpointKey,
        now: Instant,
        discover: F,
    ) -> Result<Arc<str>, SweepError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<(Arc<str>, Duration), SweepError>>,
    {
        let Some(entry) = self.entry(key, now).await else {
            let (endpoint, ttl) = discover().await?;
            now.checked_add(ttl)
                .ok_or(SweepError::Operation("endpoint lease expiry overflow"))?;
            return Ok(endpoint);
        };
        let lease = entry
            .lease
            .get_or_try_init(|| async move {
                let (endpoint, ttl) = discover().await?;
                let expires = now
                    .checked_add(ttl)
                    .ok_or(SweepError::Operation("endpoint lease expiry overflow"))?;
                Ok::<_, SweepError>(Lease { endpoint, expires })
            })
            .await?;
        Ok(Arc::clone(&lease.endpoint))
    }

    async fn entry(&self, key: EndpointKey, now: Instant) -> Option<Arc<EndpointEntry>> {
        let mut cache = self.0.lock().await;
        if let Some(entry) = cache.get(&key).cloned() {
            if entry.lease.get().is_some_and(|lease| lease.expires <= now) {
                if Arc::strong_count(&entry) == 2 {
                    cache.remove(&key);
                } else {
                    return None;
                }
            } else {
                return Some(entry);
            }
        }

        if cache.len() >= MAX_LEASES {
            let oldest = cache
                .iter()
                .filter(|(_, entry)| Arc::strong_count(entry) == 1)
                .min_by_key(|(_, entry)| {
                    entry
                        .lease
                        .get()
                        .map_or(entry.created, |lease| lease.expires)
                })
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                cache.remove(&oldest);
            } else {
                return None;
            }
        }
        let entry = Arc::new(EndpointEntry {
            lease: OnceCell::new(),
            created: now,
        });
        cache.insert(key, Arc::clone(&entry));
        Some(entry)
    }
}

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
    let key = cache_key(context, plan, &endpoint);
    let now = Instant::now();
    let url = context
        .endpoints
        .get_or_discover(key, now, || async {
            let response = discover(context, plan, operation, &endpoint).await?;
            let (url, ttl) = endpoint_lease(plan, &response.record, &endpoint.signing_region)?;
            Ok((Arc::<str>::from(url), ttl))
        })
        .await?;
    Ok(RequestEndpoint {
        modeled: endpoint,
        discovered_url: Some(url),
    })
}

fn cache_key(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    endpoint: &ResolvedEndpoint,
) -> EndpointKey {
    EndpointKey {
        account: context.account.as_str().to_owned(),
        service: plan.service_name().to_owned(),
        region: endpoint.signing_region.clone(),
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
    let endpoint = resolve_endpoint(
        context.bootstrap.catalog,
        discovery,
        &region,
        context.bootstrap.resolved_endpoints,
    )
    .await?;
    discovery_call(context, discovery, &endpoint, region).await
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

pub(super) async fn resolve_endpoint(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    region: &inventory_core::inventory::RegionId,
    endpoints: &super::resolved_endpoints::ResolvedEndpoints,
) -> Result<Arc<ResolvedEndpoint>, SweepError> {
    endpoints.resolve(catalog, plan, region).await
}

async fn discovery_call(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    plan: &CallablePlan<'_>,
    endpoint: &ResolvedEndpoint,
    region: inventory_core::inventory::RegionId,
) -> Result<call::DecodedResponse, SweepError> {
    let bootstrap = &context.bootstrap;
    let region = inventory_core::inventory::Region::Regional(region);
    let base = input::root_bindings(plan, Some(&context.account), Some(&region))?;
    call::Call {
        context: bootstrap.client,
        executor: bootstrap.executor,
        plan,
        endpoint,
        endpoint_override: bootstrap.config.endpoint_override()?,
        endpoint_url: None,
        base: &base,
        fields: &[],
        metrics: bootstrap.metrics,
        account: context.account.as_str(),
        scope: &region,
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
        _ => Err(SweepError::Operation("endpoint discovery routing changed")),
    }
}

#[cfg(test)]
mod tests;
