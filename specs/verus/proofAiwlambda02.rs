#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda02.rs"]
mod wlambda02;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {

use wlambda02::*;

pub open spec fn function_digest_spec() -> [u8; 32] {
    [
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
    ]
}

pub open spec fn version_digest_spec() -> [u8; 32] {
    [
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
    ]
}

pub open spec fn fn_evidence_spec(invocations: Option<i128>, lookback: Option<i128>) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::Function,
        invocations_over_lookback: invocations,
        lookback_days: lookback,
        lookback_complete: Some(true),
        reference_closure_complete: Some(true),
        alias_references: Some(0),
        invocation_targets: Some(0),
        version_reference_closure_complete: Some(true),
        version_size_kib: None,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some(function_digest_spec()),
    }
}

pub open spec fn ver_evidence_spec(references: Option<i128>, size_kib: Option<i128>) -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::Version,
        invocations_over_lookback: None,
        lookback_days: None,
        lookback_complete: None,
        reference_closure_complete: Some(true),
        alias_references: references,
        invocation_targets: Some(0),
        version_reference_closure_complete: Some(true),
        version_size_kib: size_kib,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some(version_digest_spec()),
    }
}

pub exec fn fn_evidence(invocations: Option<i128>, lookback: Option<i128>) -> (result:
    LambdaEvidence)
    ensures
        result.resource_kind == ResourceKind::Function,
        result.invocations_over_lookback == invocations,
        result.lookback_days == lookback,
        result.lookback_complete == Some(true),
        result.reference_closure_complete == Some(true),
        result.alias_references == Some(0i128),
        result.invocation_targets == Some(0i128),
        result.version_reference_closure_complete == Some(true),
        result.version_size_kib == None::<i128>,
        !result.protected,
        result.deployed_resource_digest.is_some(),
{
    LambdaEvidence {
        resource_kind: ResourceKind::Function,
        invocations_over_lookback: invocations,
        lookback_days: lookback,
        lookback_complete: Some(true),
        reference_closure_complete: Some(true),
        alias_references: Some(0),
        invocation_targets: Some(0),
        version_reference_closure_complete: Some(true),
        version_size_kib: None,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some([7u8;32]),
    }
}

pub exec fn ver_evidence(references: Option<i128>, size_kib: Option<i128>) -> (result:
    LambdaEvidence)
    ensures
        result.resource_kind == ResourceKind::Version,
        result.invocations_over_lookback == None::<i128>,
        result.lookback_days == None::<i128>,
        result.alias_references == references,
        result.reference_closure_complete == Some(true),
        result.invocation_targets == Some(0i128),
        result.version_reference_closure_complete == Some(true),
        result.version_size_kib == size_kib,
        !result.protected,
        result.deployed_resource_digest.is_some(),
{
    LambdaEvidence {
        resource_kind: ResourceKind::Version,
        invocations_over_lookback: None,
        lookback_days: None,
        lookback_complete: None,
        reference_closure_complete: Some(true),
        alias_references: references,
        invocation_targets: Some(0),
        version_reference_closure_complete: Some(true),
        version_size_kib: size_kib,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some([9u8;32]),
    }
}

fn proves_unused_function_flagged_executable() {
    let result = classify(CheckId::UnusedFunctionHygiene, fn_evidence(Some(0), Some(90)), 90);
    assert(result == Classification::Flagged);
}

fn proves_unreferenced_version_flagged_executable() {
    let result = classify(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence(Some(0), Some(262_144)),
        90,
    );
    assert(result == Classification::Flagged);
}

proof fn witness_unused_function_flagged() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(90)), 90)
        == Classification::Flagged);
}

proof fn witness_one_day_short_lookback_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(89)), 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteLookback));
}

proof fn witness_unreferenced_version_flagged() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(262_144)),
        90,
    ) == Classification::Flagged);
}

proof fn witness_zero_kib_version_flagged() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(0)),
        90,
    ) == Classification::Flagged);
}

proof fn witness_negative_kib_version_invalid() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(-1i128)),
        90,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

proof fn witness_negative_lookback_invalid() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(-1i128)), 90)
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

proof fn witness_missing_invocations_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(None, Some(90)), 90)
        == Classification::NotAssessed(NotAssessedReason::MissingInvocations));
}

proof fn witness_missing_lookback_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), None), 90)
        == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

proof fn witness_missing_references_not_assessed() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(None, Some(262_144)),
        90,
    ) == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

proof fn witness_incomplete_version_closure_not_assessed() {
    let incomplete = LambdaEvidence {
        version_reference_closure_complete: Some(false),
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, incomplete, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure));
}

proof fn witness_hygiene_missing_lookback_completeness_not_assessed() {
    let e = LambdaEvidence { lookback_complete: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness));
}

proof fn witness_hygiene_incomplete_lookback_not_assessed() {
    let e = LambdaEvidence { lookback_complete: Some(false), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteLookback));
}

proof fn witness_hygiene_missing_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure));
}

proof fn witness_hygiene_incomplete_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: Some(false), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure));
}

proof fn witness_hygiene_missing_invocation_targets_not_assessed() {
    let e = LambdaEvidence { invocation_targets: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets));
}

proof fn witness_hygiene_invocation_target_not_eligible() {
    let e = LambdaEvidence { invocation_targets: Some(1), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90) == Classification::NotEligible);
}

proof fn witness_version_missing_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: None, ..ver_evidence_spec(Some(0), Some(262_144)) };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure));
}

proof fn witness_version_incomplete_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: Some(false), ..ver_evidence_spec(Some(0), Some(262_144)) };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure));
}

proof fn witness_version_missing_version_closure_not_assessed() {
    let e = LambdaEvidence {
        version_reference_closure_complete: None,
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure));
}

proof fn witness_invoked_function_not_eligible() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(1), Some(90)), 90)
        == Classification::NotEligible);
}

proof fn witness_referenced_version_not_eligible() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(1), Some(262_144)),
        90,
    ) == Classification::NotEligible);
}

proof fn witness_latest_version_not_eligible() {
    let latest = LambdaEvidence {
        resource_kind: ResourceKind::LatestVersion,
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, latest, 90)
        == Classification::NotEligible);
}

proof fn witness_check_isolation() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        fn_evidence_spec(Some(0), Some(90)),
        90,
    ) == Classification::NotEligible);
    assert(classify_spec(
        CheckId::UnusedFunctionHygiene,
        ver_evidence_spec(Some(0), Some(262_144)),
        90,
    ) == Classification::NotEligible);
}

pub open spec fn never_priced(check: CheckId, e: LambdaEvidence, min_lookback: i128) -> bool {
    match classify_spec(check, e, min_lookback) {
        Classification::Priced { .. } => false,
        _ => true,
    }
}

pub fn witness_never_prices() {
    assert(forall|check: CheckId, e: LambdaEvidence, min_lookback: i128|
        #[trigger] never_priced(check, e, min_lookback));
}

proof fn witness_protected_blocked() {
    let protected_fn = LambdaEvidence { protected: true, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, protected_fn, 90)
        == Classification::NotEligible);
    let protected_ver = LambdaEvidence {
        protected: true,
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, protected_ver, 90)
        == Classification::NotEligible);
}

fn proves_missing_references_fail_closed_executable() {
    let result = classify(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence(None, Some(262_144)),
        90,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

fn proves_invoked_function_not_eligible_executable() {
    let result = classify(CheckId::UnusedFunctionHygiene, fn_evidence(Some(1), Some(90)), 90);
    assert(result == Classification::NotEligible);
}

fn main() {
}

}
