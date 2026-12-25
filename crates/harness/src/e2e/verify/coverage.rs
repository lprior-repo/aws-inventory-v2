use super::coverage_status::Plans;
mod report;
use crate::{
    HarnessError,
    inventory_seed::{SeedError, command::directory, load_labeled},
};
use inventory_core::{
    catalog::runtime::{
        BindingSource, ExecutionBranch, PlanPurpose, PlanScope, ReviewDisposition, RuntimeCatalog,
    },
    inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId},
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct Coverage {
    callable: Plans,
    scope_plans: BTreeMap<String, Vec<ScopePlan>>,
    deferred: BTreeMap<String, String>,
    steps: BTreeMap<String, String>,
}

pub struct SweepCoverageInput<'a> {
    pub database: &'a str,
    pub work: &'a Path,
    pub oracle: &'a Path,
    pub home_region: &'a str,
    pub sweep: &'a str,
    pub enabled_regions: &'a BTreeSet<String>,
    pub reported_child_census: (u64, [u8; 32], [u8; 32]),
}

#[derive(Clone)]
struct ScopePlan {
    service: String,
    operation: String,
    scope: PlanScope,
    branch: Option<String>,
}

impl Coverage {
    pub fn load(catalog: &Path, seeds: &Path, services: &[String]) -> Result<Self, HarnessError> {
        load(catalog, seeds, services)
            .map_err(|error| HarnessError::invalid(format!("verification catalog: {error}")))
    }

    pub(super) fn reason(&self, kind: &str) -> Result<Option<&str>, HarnessError> {
        if self.callable.contains_key(kind) {
            return Ok(None);
        }
        self.deferred
            .get(kind)
            .map(|reason| Some(reason.as_str()))
            .ok_or_else(|| HarnessError::invalid(format!("no recipe/catalog evidence for {kind}")))
    }

    pub async fn verify_scope_coverage(
        &self,
        database: &str,
        oracle: &Path,
        home_region: &str,
        enabled_regions: &BTreeSet<String>,
    ) -> Result<(), HarnessError> {
        let expected = super::oracle_keys(&super::read_text(oracle)?)?;
        let selection = super::coverage_status::Selection::default();
        let work = oracle
            .parent()
            .ok_or_else(|| HarnessError::invalid("oracle path has no work directory"))?;
        self.report(
            database,
            work,
            &expected,
            selection,
            home_region,
            enabled_regions,
        )
        .await
    }

    pub async fn verify_scope_coverage_for_sweep(
        &self,
        input: SweepCoverageInput<'_>,
    ) -> Result<(), HarnessError> {
        let expected = super::oracle_keys(&super::read_text(input.oracle)?)?;
        let selection = super::coverage_status::Selection::default();
        let contexts = report::scope_contexts(input.database, input.sweep).await?;
        let obligations = self.scope_obligations(
            &expected,
            selection,
            input.home_region,
            &contexts,
            input.enabled_regions,
        )?;
        let mut evidence = self
            .report_with_obligations(
                input.database,
                &expected,
                obligations,
                selection,
                input.sweep,
            )
            .await?;
        report::validate_child_scope_evidence(
            input.database,
            input.sweep,
            input.reported_child_census,
        )
        .await?;
        self.publish_evidence(input.work, selection, &mut evidence)
            .await?;
        super::coverage_status::publish_strict(
            &input.work.join("coverage-status.report"),
            &self.callable,
            &evidence,
            selection,
        )
    }
    pub(super) async fn publish_evidence(
        &self,
        work: &Path,
        selection: super::coverage_status::Selection<'_>,
        evidence: &mut super::coverage_status::Evidence,
    ) -> Result<(), HarnessError> {
        self.rejected(&super::read_text(&work.join("seed-matrix.tsv"))?, evidence)?;
        super::coverage_status::publish(
            &work.join("coverage-status.report"),
            &self.callable,
            evidence,
            selection,
        )
    }
    pub(super) fn scope_obligations(
        &self,
        expected: &super::Keys,
        selection: super::coverage_status::Selection<'_>,
        home_region: &str,
        sweep_contexts: &BTreeSet<(String, String)>,
        enabled_regions: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, BTreeSet<ScopeKey>>, HarnessError> {
        let expected_operations: BTreeSet<_> = if selection.requested.is_empty() {
            self.scope_plans.keys().cloned().collect()
        } else {
            expected
                .keys()
                .filter_map(|kind| self.callable.get(kind))
                .flatten()
                .cloned()
                .collect()
        };
        if expected_operations.is_empty() {
            return Err(HarnessError::invalid(
                "oracle has no callable scope obligations",
            ));
        }
        let planned: BTreeSet<_> = self
            .scope_plans
            .keys()
            .filter(|operation| expected_operations.contains(*operation))
            .cloned()
            .collect();
        if planned != expected_operations {
            return Err(HarnessError::invalid(
                "callable oracle operation lacks independent scope plan",
            ));
        }
        let operations: BTreeSet<_> = planned
            .into_iter()
            .filter(|operation| selection.includes(operation))
            .collect();
        if operations.is_empty() {
            return Err(HarnessError::invalid(
                "selection contains no planned callable scope obligations",
            ));
        }
        operations
            .into_iter()
            .try_fold(BTreeMap::new(), |mut obligations, operation| {
                let scopes = obligations
                    .entry(operation.clone())
                    .or_insert_with(BTreeSet::new);
                let plans = self.scope_plans.get(&operation).ok_or_else(|| {
                    HarnessError::invalid(format!(
                        "callable operation has no planned scopes: {operation}"
                    ))
                })?;
                let accounts: BTreeSet<_> = sweep_contexts
                    .iter()
                    .map(|(account, _)| account.clone())
                    .chain(
                        expected
                            .values()
                            .flatten()
                            .map(|(account, _, _)| account.clone()),
                    )
                    .collect();
                if accounts.is_empty() {
                    return Err(HarnessError::invalid(format!(
                        "oracle identities absent for {operation}"
                    )));
                }
                if plans.iter().any(|plan| plan.scope == PlanScope::Region) {
                    if enabled_regions.is_empty() {
                        return Err(HarnessError::invalid(
                            "validated enabled-region universe is empty",
                        ));
                    }
                    enabled_regions.iter().try_for_each(|region| {
                        inventory_core::inventory::RegionId::parse(region)
                            .map(|_| ())
                            .map_err(scope_error("validated enabled region"))
                    })?;
                }
                for plan in plans {
                    for account in &accounts {
                        insert_planned_scopes(scopes, plan, account, enabled_regions, home_region)?;
                    }
                }
                if scopes.is_empty() {
                    return Err(HarnessError::invalid(format!(
                        "callable operation has no applicable scope context: {operation}"
                    )));
                }
                Ok(obligations)
            })
    }
}

fn insert_planned_scopes(
    scopes: &mut BTreeSet<ScopeKey>,
    plan: &ScopePlan,
    account: &str,
    enabled_regions: &BTreeSet<String>,
    home_region: &str,
) -> Result<(), HarnessError> {
    match plan.scope {
        PlanScope::Region => enabled_regions
            .iter()
            .filter(|region| region.as_str() != "global")
            .try_for_each(|region| {
                scopes.insert(make_scope(plan, account, region)?);
                Ok(())
            }),
        PlanScope::Account => {
            scopes.insert(make_scope(plan, account, "global")?);
            Ok(())
        }
        PlanScope::HomeRegion => {
            scopes.insert(make_scope(plan, account, home_region)?);
            Ok(())
        }
    }
}

fn make_scope(plan: &ScopePlan, account: &str, region: &str) -> Result<ScopeKey, HarnessError> {
    let account = AccountId::parse(account).map_err(scope_error("oracle account"))?;
    let region = Region::parse(region).map_err(scope_error("planned region"))?;
    let service = ServiceId::parse(&plan.service).map_err(scope_error("catalog service"))?;
    let operation =
        OperationId::parse(&plan.operation).map_err(scope_error("catalog operation"))?;
    let scope = ScopeKey::new(account, region, service, operation, None)
        .map_err(scope_error("planned scope"))?;
    plan.branch.as_ref().map_or(Ok(scope.clone()), |branch| {
        scope
            .with_branch(branch.clone())
            .map_err(scope_error("planned branch"))
    })
}

fn scope_error(
    label: &'static str,
) -> impl FnOnce(inventory_core::inventory::InventoryError) -> HarnessError {
    move |error| HarnessError::invalid(format!("{label}: {error}"))
}

fn load(catalog: &Path, seeds: &Path, services: &[String]) -> Result<Coverage, SeedError> {
    let bytes = directory::read_bounded(catalog, 67_108_864)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let callable = callable_kinds(&catalog);
    let scope_plans = scope_plans(&catalog);
    let files = directory::select(directory::files(seeds)?, services)?;
    files.into_iter().try_fold(
        Coverage {
            callable,
            scope_plans,
            deferred: BTreeMap::new(),
            steps: BTreeMap::new(),
        },
        |mut coverage, path| {
            recipe_kinds(&catalog, &path, &mut coverage)?;
            Ok(coverage)
        },
    )
}

fn recipe_kinds(
    catalog: &RuntimeCatalog<'_>,
    path: &Path,
    coverage: &mut Coverage,
) -> Result<(), SeedError> {
    let bytes = directory::read_bounded(path, 1_048_576)?;
    let text =
        std::str::from_utf8(&bytes).map_err(|_| SeedError::Invalid("seed recipe is not UTF-8"))?;
    let (scenario, labels) = load_labeled(text)?;
    scenario
        .steps()
        .iter()
        .zip(labels)
        .try_for_each(|(step, label)| {
            let key = format!("{}\t{}\t{label}", step.service, step.operation);
            let kind = coverage
                .steps
                .entry(key)
                .or_insert_with(|| step.kind.clone());
            if *kind != step.kind {
                return Err(SeedError::Invalid(
                    "seed matrix label is ambiguous across recipes",
                ));
            }
            if !kind.is_empty() && !coverage.callable.contains_key(kind) {
                coverage
                    .deferred
                    .entry(kind.clone())
                    .or_insert_with(|| deferred_reason(catalog, &step.service));
            }
            Ok(())
        })
}

fn scope_plans(catalog: &RuntimeCatalog<'_>) -> BTreeMap<String, Vec<ScopePlan>> {
    catalog
        .plans()
        .iter()
        .filter(|plan| matches!(plan.purpose(), PlanPurpose::Enumeration))
        .fold(BTreeMap::new(), |mut plans, plan| {
            if plan.branches().is_empty() {
                add_root_scope_plan(&mut plans, plan, None);
            } else {
                plan.branches().iter().for_each(|branch| {
                    add_root_scope_plan(&mut plans, plan, Some(branch));
                });
            }
            plans
        })
}

fn add_root_scope_plan(
    plans: &mut BTreeMap<String, Vec<ScopePlan>>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
) {
    if plan
        .effective_bindings(branch)
        .any(|binding| dependent(&binding.source))
    {
        return;
    }
    add_scope_plan(
        plans,
        plan.service_name(),
        plan.operation_name(),
        branch.map_or(plan.scope(), |branch| branch.scope),
        branch.map(|branch| branch.discriminator.as_ref()),
    );
}

fn dependent(source: &BindingSource) -> bool {
    let mut source = source;
    loop {
        match source {
            BindingSource::Transformed { source: inner, .. } => source = inner.as_ref(),
            BindingSource::Account
            | BindingSource::AccountList
            | BindingSource::Region
            | BindingSource::RegionList
            | BindingSource::Fixed(_) => return false,
            BindingSource::Alternatives(_)
            | BindingSource::ContextFromBranch { .. }
            | BindingSource::ParentIdentity { .. }
            | BindingSource::Operation { .. }
            | BindingSource::OperationArn { .. }
            | BindingSource::OperationUrl { .. }
            | BindingSource::Context { .. } => return true,
        }
    }
}

fn add_scope_plan(
    plans: &mut BTreeMap<String, Vec<ScopePlan>>,
    service: &str,
    operation: &str,
    scope: PlanScope,
    branch: Option<&str>,
) {
    plans
        .entry(format!("{service}:{operation}"))
        .or_default()
        .push(ScopePlan {
            service: service.to_owned(),
            operation: operation.to_owned(),
            scope,
            branch: branch.map(str::to_owned),
        });
}

fn callable_kinds(catalog: &RuntimeCatalog<'_>) -> Plans {
    catalog
        .plans()
        .iter()
        .fold(Plans::new(), |mut kinds, plan| {
            let operation = format!("{}:{}", plan.service_name(), plan.operation_name());
            plan.resource_emissions()
                .iter()
                .flat_map(|emission| {
                    std::iter::once(emission.kind()).chain(
                        emission
                            .classification()
                            .into_iter()
                            .flat_map(|classification| {
                                classification.variants.iter().map(|(_, kind)| kind)
                            }),
                    )
                })
                .for_each(|kind| {
                    kinds
                        .entry(kind.as_str().to_owned())
                        .or_default()
                        .insert(operation.clone());
                });
            kinds
        })
}

fn deferred_reason(catalog: &RuntimeCatalog<'_>, service: &str) -> String {
    let reasons = catalog
        .decisions()
        .iter()
        .filter(|decision| decision.service == service)
        .filter_map(|decision| match &decision.disposition {
            ReviewDisposition::Deferred { reason } => Some(format!(
                "{}:{}: {reason}",
                decision.service, decision.operation
            )),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("; ");
    if reasons.is_empty() {
        return "no callable resource emission and no service-level deferred review decision"
            .into();
    }
    format!("no callable resource emission; service-level overlay review decisions: {reasons}")
}

#[cfg(test)]
mod tests;
