use super::{
    AccountId, ApiExecutor, CallablePlan, Context, PlanPurpose, Probe, ProbeScope, Record,
    RuntimeCatalog, SweepError, call, input, metrics, probe_services, record, routing,
    validate_probe,
};
use crate::execution::page::{child, consumer_index::ConsumerIndex, cursor::Cursor};
use inventory_core::{
    catalog::runtime::{BindingSource, ExecutionBranch},
    inventory::{DiscoveryContext, DiscoveryFrame, OperationId, ScopeKey, ServiceId},
};
use inventory_engine::inventory::SweepId;

#[derive(Debug)]
#[non_exhaustive]
pub struct ProbePage {
    base: Record,
    request: Record,
    response: Record,
    pub items: Vec<Record>,
    continuation: Option<Record>,
}

pub struct ProbeSession<'a, 'catalog> {
    probe: Probe<'a, 'catalog>,
    parent_branch: Option<&'a ExecutionBranch>,
    child_branch: Option<&'a ExecutionBranch>,
    consumers: ConsumerIndex<'a, 'catalog>,
    sweep: SweepId,
}

impl<'a, 'catalog> ProbeSession<'a, 'catalog> {
    pub fn new(
        catalog: &'a RuntimeCatalog<'catalog>,
        context: &'a Context,
        executor: &'a ApiExecutor,
        plan: &'a CallablePlan<'catalog>,
        scope: ProbeScope<'a>,
    ) -> Result<Self, SweepError> {
        let services = probe_services(catalog)?;
        Ok(Self {
            probe: Probe {
                catalog,
                services,
                context,
                executor,
                plan,
                scope,
            },
            parent_branch: plan.branches().first(),
            child_branch: None,
            consumers: ConsumerIndex::build(catalog).map_err(|_| {
                SweepError::Operation("comparison consumer index construction failed")
            })?,
            sweep: SweepId::new("equivalence-probe".to_owned())?,
        })
    }

    #[must_use]
    pub fn for_branches(
        mut self,
        parent: Option<&'a ExecutionBranch>,
        child: Option<&'a ExecutionBranch>,
    ) -> Self {
        self.parent_branch = parent;
        self.child_branch = child;
        self
    }

    #[must_use]
    pub fn is_bound_child(&self, child: &CallablePlan<'_>) -> bool {
        validate_child(&self.probe, self.parent_branch, self.child_branch, child).is_ok()
    }

    fn selected_child_branch<'b>(
        &'b self,
        plan: &'b CallablePlan<'_>,
    ) -> Option<&'b ExecutionBranch> {
        self.child_branch.or_else(|| plan.branches().first())
    }

    pub async fn root_page(&self) -> Result<ProbePage, SweepError> {
        validate_probe(self.probe.catalog, self.probe.plan)?;
        if !matches!(self.probe.plan.purpose(), PlanPurpose::Enumeration) {
            return Err(SweepError::InvalidConfig(
                "comparison parent must enumerate resources",
            ));
        }
        if !valid_branch(self.probe.plan, self.parent_branch) {
            return Err(SweepError::InvalidConfig(
                "comparison parent branch is not from this plan",
            ));
        }
        let scope = self.probe.scope();
        let branch = self.parent_branch;
        let base = input::root_bindings_branch(
            self.probe.plan,
            branch,
            self.probe.scope.account,
            Some(&scope),
        )?;
        self.page(
            self.probe.plan,
            branch,
            base.clone(),
            base,
            Cursor::default(),
        )
        .await
    }

    pub async fn next_page(&self, page: &ProbePage) -> Result<Option<ProbePage>, SweepError> {
        let Some(token) = page.continuation.as_ref() else {
            return Ok(None);
        };
        let cursor = Cursor::decode(Some(token.as_bytes()))?;
        let fields = cursor.request_fields(self.probe.plan.pagination())?;
        let request = continuation_request(page, &fields)?;
        self.page(
            self.probe.plan,
            self.parent_branch,
            page.base.clone(),
            request,
            cursor,
        )
        .await
        .map(Some)
    }
    async fn describe(
        &self,
        plan: &CallablePlan<'catalog>,
        page: &ProbePage,
        row: &Record,
    ) -> Result<ProbePage, SweepError> {
        validate_child(&self.probe, self.parent_branch, self.child_branch, plan)?;
        let account = self.probe.scope.account.ok_or(SweepError::InvalidConfig(
            "comparison requires account identity",
        ))?;
        let context = child::Context::new(
            self.probe.plan,
            &self.sweep,
            account,
            self.probe.scope.region,
            &self.consumers,
        );
        let scope = self.parent_scope(account)?;
        let ancestry = self.ancestry(page, row, &scope)?;
        let inner_row = child::RowContext {
            row,
            parent: None,
            scope: &scope,
            ancestry: &ancestry,
        };
        let branch = self.selected_child_branch(plan);
        let fields = plan
            .effective_bindings(branch)
            .map(|binding| {
                let (_, value) = child::resolve_binding(
                    &context,
                    self.probe.scope.region,
                    &inner_row,
                    &binding.source,
                )?;
                Ok(input::InputField {
                    path: binding.path.clone(),
                    value: value
                        .ok_or(SweepError::Operation("comparison child binding is missing"))?,
                })
            })
            .collect::<Result<Vec<_>, SweepError>>()?;
        let empty = Record::encode(&inventory_core::record::Value::Map(Default::default()))?;
        let request = input::merge_input(&empty, &fields)?;
        self.page(plan, branch, request.clone(), request, Cursor::default())
            .await
    }

    async fn page(
        &self,
        plan: &CallablePlan<'catalog>,
        branch: Option<&ExecutionBranch>,
        base: Record,
        request: Record,
        cursor: Cursor,
    ) -> Result<ProbePage, SweepError> {
        bounded_bytes(&request)?;
        let response = self.raw_request(plan, branch, &request).await?;
        bounded_bytes(&response.record)?;
        let items = record::item_records(&response.record, plan.items())?;
        let total = items.iter().try_fold(0usize, |total, item| {
            total
                .checked_add(item.as_bytes().len())
                .ok_or(SweepError::Operation("comparison item byte count overflow"))
        })?;
        if total > 1_048_576 {
            return Err(SweepError::Operation(
                "comparison selected items exceed one MiB",
            ));
        }
        let continuation = continuation(plan, cursor, &response.record, &response.headers)?;
        Ok(ProbePage {
            base,
            request,
            response: response.record,
            items,
            continuation,
        })
    }

    async fn raw_request(
        &self,
        plan: &CallablePlan<'catalog>,
        branch: Option<&ExecutionBranch>,
        base: &Record,
    ) -> Result<call::DecodedResponse, SweepError> {
        let probe = &self.probe;
        let scope = probe.scope();
        let region = routing::request_region(
            plan,
            &scope,
            probe.scope.region,
            branch.map(|item_branch| item_branch.discriminator.as_str()),
        )?;
        let endpoint = routing::resolve(plan, &region)?;
        let fields = super::first_page_fields(plan);
        let metrics = metrics::Accumulators::default();
        call::Call {
            services: &probe.services,
            context: probe.context,
            executor: probe.executor,
            plan,
            endpoint: &endpoint,
            endpoint_override: probe.scope.endpoint_override,
            endpoint_url: None,
            base,
            fields: &fields,
            metrics: &metrics,
            account: probe
                .scope
                .account
                .map_or(crate::bucket::BOOTSTRAP_ACCOUNT, AccountId::as_str),
            scope: &scope,
        }
        .run_raw()
        .await
    }
    fn parent_scope(&self, account: &AccountId) -> Result<ScopeKey, SweepError> {
        let scope = ScopeKey::new(
            account.clone(),
            self.probe.scope(),
            ServiceId::parse(self.probe.plan.service_name())?,
            OperationId::parse(self.probe.plan.operation_name())?,
            None,
        )?;
        match self.parent_branch {
            Some(branch) => Ok(scope.with_branch(branch.discriminator.to_string())?),
            None => Ok(scope),
        }
    }

    fn ancestry(
        &self,
        page: &ProbePage,
        row: &Record,
        scope: &ScopeKey,
    ) -> Result<DiscoveryContext, SweepError> {
        let frame = DiscoveryFrame::project(
            &inventory_core::inventory::DiscoveryFrameIdentity {
                service: scope.service().clone(),
                operation: scope.operation().clone(),
                ordinal: 0,
                branch: scope.branch(),
            },
            self.probe.plan.context_projection(),
            row,
            &page.response,
            &page.request,
        )
        .map_err(|_| SweepError::Operation("comparison discovery projection failed"))?;
        DiscoveryContext::empty()
            .push(frame)
            .map_err(|_| SweepError::Operation("comparison discovery context exceeds bound"))
    }
}

fn continuation_request(
    page: &ProbePage,
    fields: &[input::InputField],
) -> Result<Record, SweepError> {
    input::merge_input(&page.base, fields)
}

pub async fn probe_pair<'row, 'catalog>(
    session: &ProbeSession<'_, 'catalog>,
    child: &CallablePlan<'catalog>,
    page: &ProbePage,
    row: &'row Record,
) -> Result<(&'row Record, Record), SweepError> {
    bounded_bytes(row)?;
    if !page.items.iter().any(|item| std::ptr::eq(item, row)) {
        return Err(SweepError::InvalidConfig(
            "comparison row does not belong to its parent page",
        ));
    }
    let response = session.describe(child, page, row).await?;
    if response.items.len() != 1 || response.continuation.is_some() {
        return Err(SweepError::Operation(
            "comparison describe must return exactly one structure",
        ));
    }
    let item = response
        .items
        .into_iter()
        .next()
        .ok_or(SweepError::Operation("comparison describe item is missing"))?;
    Ok((row, item))
}

fn bounded_bytes(record: &Record) -> Result<(), SweepError> {
    if record.as_bytes().len() > 1_048_576 {
        return Err(SweepError::Operation("comparison response exceeds one MiB"));
    }
    Ok(())
}

fn validate_child(
    probe: &Probe<'_, '_>,
    parent_branch: Option<&ExecutionBranch>,
    selected_branch: Option<&ExecutionBranch>,
    child: &CallablePlan<'_>,
) -> Result<(), SweepError> {
    let found = probe
        .catalog
        .lookup(child.service_name(), child.operation_name());
    let child_branch = selected_branch.or_else(|| child.branches().first());
    let inner_parent_branch = parent_branch.map(|stage| stage.discriminator.as_str());
    if !found.is_some_and(|plan| std::ptr::eq(plan, child))
        || child.service_name() != probe.plan.service_name()
        || !valid_branch(child, child_branch)
        || !child.has_exclusive_skip_bindings(probe.plan, child_branch)
        || child.effective_bindings(child_branch).any(|binding| {
            matches!(&binding.source, BindingSource::ContextFromBranch { branch, .. }
                if Some(branch.as_ref()) != inner_parent_branch)
        })
    {
        return Err(SweepError::InvalidConfig(
            "comparison requires a bound child from the same catalog",
        ));
    }
    Ok(())
}

fn valid_branch(plan: &CallablePlan<'_>, branch: Option<&ExecutionBranch>) -> bool {
    match branch {
        None => plan.branches().is_empty(),
        Some(present_branch) => plan
            .branches()
            .iter()
            .any(|candidate| std::ptr::eq(candidate, present_branch)),
    }
}

fn continuation(
    plan: &CallablePlan<'_>,
    mut cursor: Cursor,
    response: &Record,
    headers: &http::HeaderMap,
) -> Result<Option<Record>, SweepError> {
    let previous = cursor.current.take();
    let Some(advance) = cursor.next(plan.pagination(), response, headers, 1024)? else {
        return Ok(None);
    };
    let next = Cursor::decode(Some(advance.cursor.as_bytes()))?;
    if next.partial
        || previous
            .as_ref()
            .zip(next.current.as_ref())
            .is_some_and(|(item_previous, item_next)| {
                item_previous.as_bytes() == item_next.as_bytes()
            })
    {
        return Err(SweepError::Operation(
            "comparison pagination repeats or exceeds its bound",
        ));
    }
    Ok(Some(advance.cursor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{FieldId, Key, Value};
    use std::collections::BTreeMap;

    #[test]
    fn oversized_raw_record_is_an_error_not_a_truncation() -> Result<(), Box<dyn std::error::Error>>
    {
        let oversized = Record::encode(&Value::Map(
            [(
                Key::Name("value".into()),
                Value::Text("x".repeat(1_048_576)),
            )]
            .into(),
        ))?;
        assert!(bounded_bytes(&oversized).is_err());
        let small = Record::encode(&Value::Map(Default::default()))?;
        assert!(bounded_bytes(&small).is_ok());
        Ok(())
    }

    fn record(entries: &[(u32, &str)]) -> Result<Record, Box<dyn std::error::Error>> {
        let mut map = BTreeMap::new();
        for (field, text) in entries {
            map.insert(
                Key::Field(FieldId::new(*field)?),
                Value::Text((*text).to_owned()),
            );
        }
        Ok(Record::encode(&Value::Map(map))?)
    }

    #[test]
    fn continuation_drops_optional_tokens_absent_from_the_latest_continuation() {
        let outcome = || -> Result<(Record, Record), Box<dyn std::error::Error>> {
            let page = ProbePage {
                base: record(&[(1, "filter")])?,
                request: record(&[(1, "filter"), (2, "token-1"), (3, "marker-1")])?,
                response: record(&[])?,
                items: Vec::new(),
                continuation: None,
            };
            let fields = vec![input::InputField {
                path: vec![FieldId::new(2)?].into_boxed_slice(),
                value: Value::Text("token-2".to_owned()),
            }];
            Ok((
                continuation_request(&page, &fields)?,
                record(&[(1, "filter"), (2, "token-2")])?,
            ))
        };
        let inner_outcome = outcome();
        assert!(
            inner_outcome
                .as_ref()
                .is_ok_and(|(actual, expected)| actual == expected),
            "{inner_outcome:?}"
        );
    }
}
