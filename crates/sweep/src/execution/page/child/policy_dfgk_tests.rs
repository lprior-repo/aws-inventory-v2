mod accelerators;
pub(super) mod complete_df;
mod ecr_images;
mod final_integrations;
mod firehose_names;
mod iot_names;
mod scenario;
mod schemas_registries;

use super::super::{consumer_index::ConsumerIndex, cursor, rows as page_rows};
use super::*;
use crate::{execution::routing, record::policy_dfgk_tests::fixture, resource_projection};
use inventory_core::{
    catalog::runtime::{Emission, PlanScope, RuntimeCatalog},
    inventory::UnresolvedReference,
};
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, WorkLease};
use inventory_harness::postgres::TestDatabase;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(crate) fn project_children(
    catalog: &RuntimeCatalog<'_>,
    context: &Context<'_, '_>,
    scope: &ScopeKey,
    request: &Record,
    response: &Record,
    ancestry: &DiscoveryContext,
) -> TestResult<(Vec<Observation>, Vec<WorkSpec>)> {
    let plan = context.parent_plan;
    let items = selected_items(plan, scope.branch(), request, response)?;
    let mut budget = PageContextBudget::new(ancestry, items.len())?;
    let contexts = contexts_from(
        Rows {
            items: &items,
            offset: 0,
        },
        &PageSources::new(plan, request, response, ancestry, scope),
        &mut budget,
    )?;
    let region = routing::request_region(plan, scope.region(), context.home, scope.branch())?;
    let branch = routing::execution_branch(plan, scope.branch())?;
    let observations = if plan.effective_emission(branch) == Emission::DiscoveryOnly {
        Vec::new()
    } else {
        items
            .iter()
            .zip(&contexts)
            .map(|(row, item_ancestry)| {
                page_rows::observation(
                    page_rows::IdentityScope {
                        catalog,
                        identity_context: record::IdentityContext {
                            account: context.account,
                            region: &region,
                        },
                        plan,
                        region: scope.region(),
                        request,
                    },
                    row.clone(),
                    item_ancestry,
                )
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    let (children, _) = work_with_row_children(ChildWorkContext {
        context,
        rows: &items,
        batch: WorkBatch {
            observations: &observations,
            request,
            contexts: &contexts,
            scope,
        },
        budget: &mut budget,
        observe: |_, _, _| Ok(()),
    })?;
    Ok((observations, children))
}

pub(crate) fn projected_references(
    catalog: &RuntimeCatalog<'_>,
    context: &Context<'_, '_>,
    scope: &ScopeKey,
    request: &Record,
    response: &Record,
    observations: &[Observation],
) -> TestResult<Vec<UnresolvedReference>> {
    let items = selected_items(context.parent_plan, scope.branch(), request, response)?;
    let region = routing::request_region(
        context.parent_plan,
        scope.region(),
        context.home,
        scope.branch(),
    )?;
    Ok(page_rows::references(
        &page_rows::ReferenceScope {
            catalog,
            plan: context.parent_plan,
            home: &region,
            request,
            parent: scope.parent(),
        },
        &items,
        observations,
    )?)
}

fn selected_items(
    plan: &CallablePlan<'_>,
    scope_branch: Option<&str>,
    request: &Record,
    response: &Record,
) -> TestResult<Vec<Record>> {
    let branch = routing::execution_branch(plan, scope_branch)?;
    let mut items = Vec::new();
    for row in record::item_records(response, plan.items())? {
        if crate::row_policy::selected(plan, branch, &row, request, response)? {
            items.push(resource_projection::project(plan, &row)?);
        }
    }
    Ok(items)
}

fn projected_items(plan: &CallablePlan<'_>, response: &Record) -> TestResult<Vec<Record>> {
    record::item_records(response, plan.items())?
        .iter()
        .map(|row| resource_projection::project(plan, row).map_err(Into::into))
        .collect()
}

struct Scenario<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    database: TestDatabase,
    store: PgStore,
    sweep: SweepId,
    account: AccountId,
    home: RegionId,
    consumers: ConsumerIndex<'a, 'catalog>,
}

fn text<'a>(value: &'a Json, name: &str) -> TestResult<&'a str> {
    value
        .get(name)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("encoded request omitted {name}").into())
}
