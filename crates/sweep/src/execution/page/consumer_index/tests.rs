use super::ConsumerIndex;
#[path = "tests/skips.rs"]
mod skips;
use crate::consumer_fixture as fixture;
use fixture::TestResult;
use inventory_core::catalog::runtime::{BindingSource, CallablePlan, RuntimeCatalog};
use std::collections::BTreeSet;

fn names(index: &ConsumerIndex<'_, '_>, service: &str, operation: &str) -> BTreeSet<String> {
    index
        .candidates_for_branch(service, operation, None)
        .map(|plan| plan.operation_name().to_owned())
        .collect()
}

#[test]
fn given_correlated_analyzer_consumers_when_indexed_then_only_direct_producers_fan_out_once()
-> TestResult {
    let compiled = fixture::compile(
        "accessanalyzer",
        "2019-11-01",
        &["ListAnalyzers", "ListArchiveRules", "GetArchiveRule"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let index = ConsumerIndex::build(&catalog)?;
    assert_eq!(
        names(&index, "accessanalyzer", "ListAnalyzers"),
        BTreeSet::from(["ListArchiveRules".to_owned()])
    );
    assert_eq!(
        names(&index, "accessanalyzer", "ListArchiveRules"),
        BTreeSet::from(["GetArchiveRule".to_owned()])
    );
    assert_eq!(
        index
            .candidates_for_branch("accessanalyzer", "ListArchiveRules", None)
            .count(),
        1,
        "request-context and selected-item inputs must not schedule the same child twice"
    );
    assert_eq!(
        index
            .candidates_for_branch("accessanalyzer", "GetArchiveRule", None)
            .count(),
        0
    );
    assert_eq!(
        index
            .candidates_for_branch("unrelated-service", "ListArchiveRules", None)
            .count(),
        0
    );
    assert_eq!(
        index
            .candidates_for_branch("accessanalyzer", "UnrelatedOperation", None)
            .count(),
        0
    );
    Ok(())
}

#[test]
fn given_transformed_zone_binding_when_indexed_then_original_producer_selects_borrowed_child()
-> TestResult {
    let compiled = fixture::compile(
        "route-53",
        "2013-04-01",
        &["ListHostedZones", "GetHostedZone", "ListHealthChecks"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let index = ConsumerIndex::build(&catalog)?;
    let child = catalog
        .lookup("route-53", "GetHostedZone")
        .ok_or("hosted zone child missing")?;
    assert!(
        child
            .bindings()
            .iter()
            .any(|binding| matches!(binding.source, BindingSource::Transformed { .. }))
    );
    let candidates = index
        .candidates_for_branch("route-53", "ListHostedZones", None)
        .collect::<Vec<_>>();
    assert_eq!(candidates.len(), 1);
    assert!(
        candidates
            .first()
            .is_some_and(|candidate| std::ptr::eq(*candidate, child)),
        "the index must borrow the original plan and branch metadata"
    );
    assert_eq!(
        index
            .candidates_for_branch("route-53", "ListHealthChecks", None)
            .count(),
        0
    );
    assert_eq!(
        index
            .candidates_for_branch("other-service", "ListHostedZones", None)
            .count(),
        0
    );
    Ok(())
}

#[test]
fn given_role_tag_target_when_indexed_then_only_reviewed_parent_operation_selects_it() -> TestResult
{
    let compiled = fixture::compile(
        "iam",
        "2010-05-08",
        &["ListRoles", "GetRole", "ListRoleTags"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let index = ConsumerIndex::build(&catalog)?;
    let role_tags = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("role tags missing")?;
    assert_eq!(
        names(&index, "iam", "ListRoles"),
        BTreeSet::from(["GetRole".to_owned(), "ListRoleTags".to_owned()])
    );
    let expected = catalog
        .plans()
        .iter()
        .filter(|plan| matches!(plan.operation_name(), "GetRole" | "ListRoleTags"))
        .map(CallablePlan::operation_name)
        .collect::<Vec<_>>();
    assert_eq!(
        index
            .candidates_for_branch("iam", "ListRoles", None)
            .map(CallablePlan::operation_name)
            .collect::<Vec<_>>(),
        expected
    );
    assert!(
        index
            .candidates_for_branch("iam", "ListRoles", None)
            .any(|plan| std::ptr::eq(plan, role_tags))
    );
    assert_eq!(
        index.candidates_for_branch("iam", "GetRole", None).count(),
        0,
        "sharing the resource kind is not authority to become a tag target"
    );
    assert_eq!(
        index
            .candidates_for_branch("another-service", "ListRoles", None)
            .count(),
        0
    );
    Ok(())
}

#[test]
fn given_branched_root_when_indexed_then_fixed_branch_inputs_do_not_invent_row_consumers()
-> TestResult {
    let compiled = fixture::compile(
        "cloudwatch-logs",
        "2014-03-28",
        &["DescribeResourcePolicies"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let root = catalog
        .lookup("cloudwatch-logs", "DescribeResourcePolicies")
        .ok_or("policy plan absent")?;
    assert_eq!(
        root.branches()
            .iter()
            .map(|branch| branch.discriminator.as_str())
            .collect::<Vec<_>>(),
        vec!["ACCOUNT", "RESOURCE"]
    );
    let index = ConsumerIndex::build(&catalog)?;
    assert_eq!(
        index
            .candidates_for_branch("cloudwatch-logs", "DescribeResourcePolicies", None)
            .count(),
        0
    );
    assert_eq!(
        index
            .candidates_for_branch("unrelated", "ListItems", None)
            .count(),
        0
    );
    assert_eq!(
        root.branches().len(),
        2,
        "branch expansion remains with the existing scheduler"
    );
    Ok(())
}
