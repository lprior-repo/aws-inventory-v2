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

#[path = "support/bindings.rs"]
mod fixture;
#[allow(dead_code, reason = "KindLoss is exercised by skip_validation only")]
#[path = "support/skip_runtime.rs"]
mod skips;

use catalog_tool::overlay::{self, Binding, ContextSource};
use fixture::TestResult;
use inventory_core::catalog::runtime::{
    ExecutionIndex, ExecutionIndexError, ExecutionIndexLimits, PlanScope, RuntimeCatalog,
};
use std::collections::BTreeMap;

#[test]
fn alternative_producers_are_deduplicated_and_roots_do_not_include_children() -> TestResult {
    let bytes = fixture::compiled(8, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let index = ExecutionIndex::build(&catalog)?;
    assert_eq!(index.roots().len(), 8);
    assert_eq!(index.stats().plans, 9);
    assert_eq!(index.stats().dependency_edges, 8);
    assert_eq!(index.stats().consumer_links, 8);
    let child = index
        .plan_id("bindings", "ListChildren")
        .ok_or("child missing")?;
    for producer in index.roots() {
        assert_eq!(index.consumers(*producer).collect::<Vec<_>>(), vec![child]);
    }
    let stage = index
        .stage_id("bindings", "ListChildren", None)
        .ok_or("stage missing")?;
    assert_eq!(index.parents(stage).len(), 8);
    assert_eq!(index.stage(stage).ok_or("stage missing")?.depth(), 1);
    assert!(index.requires_region_discovery());
    assert!(index.bootstrap().account_identity.is_none());
    Ok(())
}

#[test]
fn branches_keep_effective_inputs_and_exact_stage_dependencies() -> TestResult {
    let branches = stages()?;
    let bytes = fixture::compiled(1, |child| child.branches = branches)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let index = ExecutionIndex::build(&catalog)?;
    let parent = index
        .stage_id("bindings", "ListParents0", None)
        .ok_or("parent absent")?;
    let major = index
        .stage_id("bindings", "ListChildren", Some("majors"))
        .ok_or("major absent")?;
    let minor = index
        .stage_id("bindings", "ListChildren", Some("minors"))
        .ok_or("minor absent")?;
    assert_eq!(index.roots(), &[parent]);
    assert_eq!(index.parents(major), &[parent]);
    assert_eq!(index.parents(minor), &[major]);
    assert_eq!(index.stage(major).ok_or("major absent")?.depth(), 1);
    assert_eq!(index.stage(minor).ok_or("minor absent")?.depth(), 2);
    assert_eq!(
        index.stage(minor).ok_or("minor absent")?.scope(),
        PlanScope::Region
    );
    let child = index
        .plan_id("bindings", "ListChildren")
        .ok_or("child absent")?;
    assert_eq!(index.consumers(major).collect::<Vec<_>>(), vec![child]);
    assert!(index.consumers(minor).next().is_none());
    assert!(index.stage_id("bindings", "ListChildren", None).is_none());
    assert!(
        index
            .stage_id("bindings", "ListChildren", Some("missing"))
            .is_none()
    );
    Ok(())
}

#[test]
fn stage_and_link_budgets_are_exact_before_deduplication() -> TestResult {
    let bytes = fixture::compiled(2, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let limits = ExecutionIndexLimits {
        max_plans: 3,
        max_stages: 3,
        max_dependency_edges: 4,
        max_consumer_links: 4,
    };
    assert!(ExecutionIndex::with_limits(&catalog, limits).is_ok());
    for current_limits in [
        ExecutionIndexLimits {
            max_plans: 2,
            ..limits
        },
        ExecutionIndexLimits {
            max_stages: 2,
            ..limits
        },
        ExecutionIndexLimits {
            max_dependency_edges: 3,
            ..limits
        },
        ExecutionIndexLimits {
            max_consumer_links: 3,
            ..limits
        },
    ] {
        assert!(matches!(
            ExecutionIndex::with_limits(&catalog, current_limits),
            Err(ExecutionIndexError::Bounds(_))
        ));
    }
    Ok(())
}

#[test]
fn reviewed_skips_filter_only_execution_candidates_and_keep_binding_authority() -> TestResult {
    for (case, expected) in [
        (skips::Case::Ordinary, 1),
        (skips::Case::Skipped, 0),
        (skips::Case::AdditionalEmission, 0),
    ] {
        let bytes = skips::catalog(case)?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let index = ExecutionIndex::build(&catalog)?;
        assert_eq!(
            index
                .candidates_for_branch("skipruntime", "ListThings", None)
                .count(),
            expected
        );
        assert_eq!(
            index
                .binding_candidates_for_branch("skipruntime", "ListThings", None)
                .count(),
            1
        );
        assert!(index.bootstrap().account_identity.is_some());
        assert!(index.bootstrap().region_discovery.is_some());
    }
    Ok(())
}

#[test]
fn same_named_cross_service_consumers_are_not_removed_by_a_local_skip() -> TestResult {
    let bytes = skips::catalog(skips::Case::CrossService)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let index = ExecutionIndex::build(&catalog)?;
    let consumers = index
        .candidates_for_branch("skipruntime", "ListThings", None)
        .map(|plan| (plan.service_name(), plan.operation_name()))
        .collect::<Vec<_>>();
    assert_eq!(consumers, vec![("otherskip", "DescribeThing")]);
    Ok(())
}

fn stages() -> TestResult<Vec<overlay::ExecutionBranch>> {
    let child = overlay::OperationName::new("ListChildren")?;
    Ok(vec![
        overlay::ExecutionBranch {
            discriminator: "majors".into(),
            fixed: BTreeMap::new(),
            bind: BTreeMap::new(),
            emission: Some(overlay::Emission::DiscoveryOnly),
            row_policy: None,
            scope: overlay::Scope::Region,
            request_region: None,
        },
        overlay::ExecutionBranch {
            discriminator: "minors".into(),
            fixed: BTreeMap::new(),
            bind: BTreeMap::from([
                (
                    overlay::MemberPath::new("EntityId")?,
                    Binding::FromBranch {
                        operation: child.clone(),
                        branch: "majors".into(),
                        path: overlay::MemberPath::selected("Id")?,
                    },
                ),
                (
                    overlay::MemberPath::new("OrganizationId")?,
                    Binding::ContextFromBranch {
                        operation: child,
                        branch: "majors".into(),
                        source: ContextSource::Request,
                        path: overlay::MemberPath::new("OrganizationId")?,
                    },
                ),
            ]),
            emission: Some(overlay::Emission::EmitMetadata),
            row_policy: None,
            scope: overlay::Scope::Region,
            request_region: None,
        },
    ])
}
