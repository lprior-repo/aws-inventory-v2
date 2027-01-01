#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/base_catalog.rs"]
mod base_catalog;
#[path = "../examples/execution_index_bench/legacy.rs"]
mod legacy;

use inventory_core::catalog::runtime::{
    BindingSource, CallablePlan, ExecutionIndex, ExecutionIndexError, ExecutionIndexLimits,
    PlanPurpose, PlanScope, RuntimeCatalog,
};
use std::collections::BTreeSet;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn every_compiled_producer_keeps_the_legacy_consumer_set_and_order() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
    let prepared = ExecutionIndex::build(&catalog)?;
    let legacy = legacy::ConsumerIndex::build(&catalog)?;
    for plan in catalog.plans() {
        for branch in plan
            .branches()
            .iter()
            .map(|branch| Some(branch.discriminator.as_str()))
            .chain(std::iter::once(None))
        {
            let names = |next_plan: &CallablePlan<'_>| {
                (
                    next_plan.service_name().to_owned(),
                    next_plan.operation_name().to_owned(),
                )
            };
            let actual = prepared
                .candidates_for_branch(plan.service_name(), plan.operation_name(), branch)
                .map(names)
                .collect::<Vec<_>>();
            let expected = legacy
                .candidates_for_branch(plan.service_name(), plan.operation_name(), branch)
                .map(names)
                .collect::<Vec<_>>();
            assert_eq!(
                actual,
                expected,
                "{}:{} {branch:?}",
                plan.service_name(),
                plan.operation_name()
            );
            let next_actual = prepared
                .binding_candidates_for_branch(plan.service_name(), plan.operation_name(), branch)
                .map(names)
                .collect::<Vec<_>>();
            let next_expected = legacy
                .binding_candidates_for_branch(plan.service_name(), plan.operation_name(), branch)
                .map(names)
                .collect::<Vec<_>>();
            assert_eq!(next_actual, next_expected, "binding consumers changed");
        }
    }
    assert_eq!(
        prepared
            .candidates_for_branch("absent", "ListAbsent", None)
            .count(),
        legacy
            .candidates_for_branch("absent", "ListAbsent", None)
            .count()
    );
    Ok(())
}

#[test]
fn roots_and_branch_depths_match_existing_plan_semantics() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
    let index = ExecutionIndex::build(&catalog)?;
    let roots = index.roots().iter().copied().collect::<BTreeSet<_>>();
    assert_eq!(roots.len(), index.roots().len());
    for plan in catalog.plans() {
        let id = index
            .plan_id(plan.service_name(), plan.operation_name())
            .ok_or("plan absent")?;
        assert!(std::ptr::eq(index.plan(id).ok_or("plan absent")?, plan));
        let mut maximum_depth = 0;
        for stage in index.stages_for_plan(id) {
            let dependent = plan
                .effective_bindings(stage.branch())
                .any(|binding| dependent(&binding.source));
            assert_eq!(stage.requires_parent(), dependent);
            assert_eq!(
                roots.contains(&stage.id()),
                !dependent && matches!(plan.purpose(), PlanPurpose::Enumeration)
            );
            assert_eq!(
                stage.scope(),
                stage.branch().map_or(plan.scope(), |branch| branch.scope)
            );
            maximum_depth = maximum_depth.max(stage.depth());
            let branch = stage.branch().map(|branch| branch.discriminator.as_str());
            assert_eq!(
                index.stage_id(plan.service_name(), plan.operation_name(), branch),
                Some(stage.id())
            );
        }
        assert_eq!(
            maximum_depth,
            plan.facet_precedence(),
            "{}:{}",
            plan.service_name(),
            plan.operation_name()
        );
    }
    assert_eq!(
        index.requires_region_discovery(),
        index
            .roots()
            .iter()
            .filter_map(|id| index.stage(*id))
            .any(|stage| stage.scope() == PlanScope::Region)
    );
    Ok(())
}

fn dependent(source: &BindingSource) -> bool {
    let inner_source = match source {
        BindingSource::Transformed {
            source: matched_source,
            ..
        } => matched_source.as_ref(),
        _ => source,
    };
    !matches!(
        inner_source,
        BindingSource::Account
            | BindingSource::AccountList
            | BindingSource::Region
            | BindingSource::RegionList
            | BindingSource::Fixed(_)
    )
}

#[test]
fn topology_is_total_unique_and_orders_every_binding_edge() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
    let index = ExecutionIndex::build(&catalog)?;
    let order = index
        .topology()
        .iter()
        .copied()
        .enumerate()
        .map(|(rank, id)| (id, rank))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(order.len(), index.stages().len());
    for stage in index.stages() {
        for parent in index.parents(stage.id()) {
            assert!(order.get(parent) < order.get(&stage.id()));
            assert!(index.dependents(*parent).contains(&stage.id()));
        }
        let names = index
            .candidates_for_branch(
                index
                    .plan(stage.plan_id())
                    .ok_or("plan absent")?
                    .service_name(),
                index
                    .plan(stage.plan_id())
                    .ok_or("plan absent")?
                    .operation_name(),
                stage.branch().map(|branch| branch.discriminator.as_str()),
            )
            .map(CallablePlan::operation_name)
            .collect::<Vec<_>>();
        let ids = index
            .consumers(stage.id())
            .filter_map(|id| index.plan(id))
            .map(CallablePlan::operation_name)
            .collect::<Vec<_>>();
        assert_eq!(ids, names);
    }
    Ok(())
}

#[test]
fn selected_catalog_has_local_ids_and_an_explicit_bootstrap_registry() -> TestResult {
    let bytes = base_catalog::base()?;
    let first = RuntimeCatalog::from_bytes(bytes)?.select_services(&["iam".to_owned()])?;
    let second = RuntimeCatalog::from_bytes(bytes)?.select_services(&["iam".to_owned()])?;
    let index = ExecutionIndex::build(&first)?;
    assert!(index.matches_catalog(&first));
    assert!(!index.matches_catalog(&second));
    assert!(std::ptr::eq(index.catalog(), &first));
    assert!(!index.requires_region_discovery());
    let identity = index
        .bootstrap()
        .account_identity
        .and_then(|id| index.plan(id))
        .ok_or("identity absent")?;
    assert!(matches!(
        identity.purpose(),
        PlanPurpose::AccountIdentity { .. }
    ));
    let regions = index
        .bootstrap()
        .region_discovery
        .and_then(|id| index.plan(id))
        .ok_or("regions absent")?;
    assert!(matches!(
        regions.purpose(),
        PlanPurpose::RegionDiscovery { .. }
    ));
    assert!(
        index
            .roots()
            .iter()
            .filter_map(|id| index.stage(*id))
            .all(|stage| stage.scope() != PlanScope::Region)
    );
    Ok(())
}

#[test]
fn construction_caps_fail_instead_of_truncating_the_execution_graph() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
    for limits in [
        ExecutionIndexLimits {
            max_plans: 1,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_stages: 1,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_dependency_edges: 0,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_consumer_links: 0,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            ExecutionIndex::with_limits(&catalog, limits),
            Err(ExecutionIndexError::Bounds(_))
        ));
    }
    Ok(())
}
