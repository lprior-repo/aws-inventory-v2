mod pair;
use crate::{
    SweepError, call,
    execution::{discovery, routing},
    input, metrics, record,
};
use inventory_core::{
    catalog::runtime::{
        CallablePlan, ExecutionBranch, PlanPurpose, PlanScope, RequestRouting, ResolvedEndpoint,
        RuntimeCatalog,
    },
    inventory::{AccountId, DiscoveryContext, OperationId, Region, RegionId, ServiceId},
    record::Record,
};
use inventory_engine::limiter::ApiExecutor;
use inventory_sdk_runtime::Context;
pub use pair::{ProbePage, ProbeSession, probe_pair};
use std::borrow::Cow;

mod children;
pub use children::{ChildProbeOutcome, ChildProbeSamples, ProbeChildren, probe_children};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProbeAnswer {
    pub items: u64,
    pub http_version: Option<http::Version>,
    pub account: Option<AccountId>,
    page: RetainedPage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RetainedPage {
    service: ServiceId,
    operation: OperationId,
    request: Record,
    response: Record,
    region: Region,
    branch: Option<usize>,
    ancestry: DiscoveryContext,
}

impl ProbeAnswer {
    #[must_use]
    pub fn requires_parent(plan: &CallablePlan<'_>) -> bool {
        matches!(plan.purpose(), PlanPurpose::TagEndpoint(_))
            || input::requires_parent_branch(plan, plan.branches().first())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProbeScope<'a> {
    pub region: &'a RegionId,
    pub account: Option<&'a AccountId>,
    pub endpoint_override: Option<&'a str>,
}

pub async fn call_once(
    catalog: &RuntimeCatalog<'_>,
    context: &Context,
    executor: &ApiExecutor,
    plan: &CallablePlan<'_>,
    scope: ProbeScope<'_>,
) -> Result<ProbeAnswer, SweepError> {
    crate::execution::validate_sdk_plan(catalog, plan)?;
    #[cfg(not(feature = "sdk-clients"))]
    let services = probe_services(catalog)?;
    Probe {
        catalog,
        #[cfg(not(feature = "sdk-clients"))]
        services,
        context,
        executor,
        plan,
        scope,
    }
    .run()
    .await
}

#[cfg(not(feature = "sdk-clients"))]
fn probe_services<'catalog>(
    catalog: &RuntimeCatalog<'catalog>,
) -> Result<std::sync::Arc<inventory_wire::Services<'catalog>>, SweepError> {
    inventory_wire::Services::from_runtime(catalog)
        .map(std::sync::Arc::new)
        .map_err(|_| SweepError::Operation("wire service catalog could not be initialized"))
}

struct Probe<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    #[cfg(not(feature = "sdk-clients"))]
    services: std::sync::Arc<inventory_wire::Services<'catalog>>,
    context: &'a Context,
    executor: &'a ApiExecutor,
    plan: &'a CallablePlan<'catalog>,
    scope: ProbeScope<'a>,
}

impl Probe<'_, '_> {
    async fn run(&self) -> Result<ProbeAnswer, SweepError> {
        self.validate()?;
        let scope = self.scope();
        let branch = self.plan.branches().first();
        let region = routing::request_region(
            self.plan,
            &scope,
            self.scope.region,
            branch.map(|branch| branch.discriminator.as_str()),
        )?;
        let endpoint = routing::resolve(self.plan, &region)?;
        let base =
            input::root_bindings_branch(self.plan, branch, self.scope.account, Some(&scope))?;
        self.first_page(
            &endpoint,
            base,
            scope,
            branch.map(|_| 0),
            DiscoveryContext::empty(),
        )
        .await
    }

    async fn first_page(
        &self,
        endpoint: &ResolvedEndpoint,
        base: Record,
        scope: Region,
        branch: Option<usize>,
        ancestry: DiscoveryContext,
    ) -> Result<ProbeAnswer, SweepError> {
        let discovered_url = self.discover_endpoint(endpoint).await?;
        let fields = first_page_fields(self.plan);
        let response = self
            .request(
                self.plan,
                endpoint,
                &base,
                &fields,
                &scope,
                discovered_url.as_deref(),
            )
            .await?;
        let (count, _) = record::item_selection(&response.record, self.plan.items())?;
        let account = self.account(&response.record)?;
        let request = if fields.is_empty() {
            base
        } else {
            input::merge_input(&base, &fields)?
        };
        Ok(ProbeAnswer {
            items: u64::try_from(count)
                .map_err(|_| SweepError::Operation("probe item count overflow"))?,
            http_version: response.http_version,
            account,
            page: RetainedPage {
                service: ServiceId::parse(self.plan.service_name())?,
                operation: OperationId::parse(self.plan.operation_name())?,
                request,
                response: response.record,
                region: scope,
                branch,
                ancestry,
            },
        })
    }

    fn validate(&self) -> Result<(), SweepError> {
        let found = self
            .catalog
            .lookup(self.plan.service_name(), self.plan.operation_name());
        if !found.is_some_and(|plan| std::ptr::eq(plan, self.plan))
            || ProbeAnswer::requires_parent(self.plan)
        {
            return Err(SweepError::InvalidConfig(
                "probe requires a root callable from this catalog",
            ));
        }
        Ok(())
    }

    fn scope(&self) -> Region {
        match self.plan.scope() {
            PlanScope::Account => Region::Global,
            PlanScope::Region | PlanScope::HomeRegion => {
                Region::Regional(self.scope.region.clone())
            }
        }
    }

    fn account(&self, response: &Record) -> Result<Option<AccountId>, SweepError> {
        match self.plan.purpose() {
            PlanPurpose::AccountIdentity { account_path } => {
                crate::execution::bootstrap::account_id(response, account_path).map(Some)
            }
            _ => Ok(None),
        }
    }

    async fn discover_endpoint<'a>(
        &self,
        endpoint: &'a ResolvedEndpoint,
    ) -> Result<Option<Cow<'a, str>>, SweepError> {
        let RequestRouting::Discovered { operation, .. } = self.plan.routing() else {
            return Ok(None);
        };
        let plan = discovery::lookup(self.catalog, self.plan, operation)?;
        let region = RegionId::parse(&endpoint.signing_region)?;
        let bootstrap = routing::resolve(plan, &region)?;
        let scope = Region::Regional(region);
        let base = input::root_bindings(plan, self.scope.account, Some(&scope))?;
        let response = self
            .request(plan, &bootstrap, &base, &[], &scope, Some(&bootstrap.url))
            .await?;
        let (url, _) =
            discovery::endpoint_lease(self.plan, &response.record, &endpoint.signing_region)?;
        Ok(Some(Cow::Owned(url)))
    }

    async fn request(
        &self,
        plan: &CallablePlan<'_>,
        endpoint: &ResolvedEndpoint,
        base: &Record,
        fields: &[input::InputField],
        scope: &Region,
        endpoint_url: Option<&str>,
    ) -> Result<call::DecodedResponse, SweepError> {
        let metrics = metrics::Accumulators::default();
        call::Call {
            #[cfg(not(feature = "sdk-clients"))]
            services: &self.services,
            context: self.context,
            executor: self.executor,
            plan,
            endpoint,
            endpoint_override: self.scope.endpoint_override,
            endpoint_url,
            base,
            fields,
            metrics: &metrics,
            account: self
                .scope
                .account
                .map_or(crate::bucket::BOOTSTRAP_ACCOUNT, AccountId::as_str),
            scope,
        }
        .run()
        .await
    }
}

fn branch_at<'a>(
    plan: &'a CallablePlan<'_>,
    ordinal: Option<usize>,
) -> Option<&'a ExecutionBranch> {
    ordinal.and_then(|ordinal| plan.branches().get(ordinal))
}

fn first_page_fields(plan: &CallablePlan<'_>) -> Vec<input::InputField> {
    plan.pagination()
        .page_size
        .iter()
        .map(|size| input::InputField {
            path: size.path.clone(),
            value: size.value(),
        })
        .collect()
}
