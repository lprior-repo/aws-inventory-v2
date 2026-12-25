#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda02.rs"]
mod wlambda02;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {

use wlambda02::*;

/// Deployed function digest for spec evidence; Verus cannot elaborate `[x; 32]` in spec mode.
pub open spec fn function_digest_spec() -> [u8; 32] {
    [
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
        7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8, 7u8,
    ]
}

/// Deployed version digest for spec evidence.
pub open spec fn version_digest_spec() -> [u8; 32] {
    [
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
        9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8, 9u8,
    ]
}

/// Complete hygiene evidence for a deployed function with the given observations.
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

/// Complete unreferenced-version evidence with the given alias count and size.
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

/// Executable hygiene evidence; every field the classifier reads is fixed by the contract.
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

/// Executable unreferenced-version evidence with the given alias count and size.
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

/// Executable linkage: the cargo body of `classify` (verified via its
/// ensures `result == classify_spec(...)`) returns Flagged for the deployed
/// unused-function witness at the 90-day floor. ONE executable body serves both compilers.
fn proves_unused_function_flagged_executable() {
    let result = classify(CheckId::UnusedFunctionHygiene, fn_evidence(Some(0), Some(90)), 90);
    assert(result == Classification::Flagged);
}

/// Executable linkage: a complete unreferenced version is flagged without a
/// price through the same single executable body.
fn proves_unreferenced_version_flagged_executable() {
    let result = classify(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence(Some(0), Some(262_144)),
        90,
    );
    assert(result == Classification::Flagged);
}

/// Deployed unused-function example: 0 invocations over a complete 90-day
/// lookback (== the floor) with complete closures => Flagged. The hygiene
/// flag never prices.
proof fn witness_unused_function_flagged() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(90)), 90)
        == Classification::Flagged);
}

/// Exact boundary: one day short of the 90-day floor is an incomplete lookback.
proof fn witness_one_day_short_lookback_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(89)), 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteLookback));
}

/// Deployed unreferenced-version example: complete structural evidence is a
/// cleanup flag with no savings claim.
proof fn witness_unreferenced_version_flagged() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(262_144)),
        90,
    ) == Classification::Flagged);
}

/// Zero KiB is admissible evidence: a complete unreferenced version stays flagged.
proof fn witness_zero_kib_version_flagged() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(0)),
        90,
    ) == Classification::Flagged);
}

/// Negative size is an invalid quantity, never a flag.
proof fn witness_negative_kib_version_invalid() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(0), Some(-1i128)),
        90,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Negative lookback is an invalid quantity, never a flag.
proof fn witness_negative_lookback_invalid() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), Some(-1i128)), 90)
        == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Removing a required field: no invocation observation makes the hygiene
/// check NotAssessed(MissingInvocations) — unknown, no savings.
proof fn witness_missing_invocations_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(None, Some(90)), 90)
        == Classification::NotAssessed(NotAssessedReason::MissingInvocations));
}

/// Removing the observation interval: no lookback makes the hygiene check
/// NotAssessed(MissingLookback) — unknown, no savings.
proof fn witness_missing_lookback_not_assessed() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(0), None), 90)
        == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

/// Removing the dependency scope: no alias-reference observation makes the
/// version check NotAssessed(MissingAliasReferences) — unknown, no savings.
proof fn witness_missing_references_not_assessed() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(None, Some(262_144)),
        90,
    ) == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

/// A version whose version-ARN closure is known incomplete is not flagged.
proof fn witness_incomplete_version_closure_not_assessed() {
    let incomplete = LambdaEvidence {
        version_reference_closure_complete: Some(false),
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, incomplete, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteVersionReferenceClosure));
}

/// Hygiene lookback completeness: a missing observation fails closed.
proof fn witness_hygiene_missing_lookback_completeness_not_assessed() {
    let e = LambdaEvidence { lookback_complete: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingLookbackCompleteness));
}

/// Hygiene lookback completeness: a known-incomplete lookback is not flagged.
proof fn witness_hygiene_incomplete_lookback_not_assessed() {
    let e = LambdaEvidence { lookback_complete: Some(false), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteLookback));
}

/// Hygiene reference closure: a missing closure observation fails closed.
proof fn witness_hygiene_missing_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure));
}

/// Hygiene reference closure: a known-incomplete closure is not flagged.
proof fn witness_hygiene_incomplete_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: Some(false), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure));
}

/// Hygiene invocation targets: a missing target observation fails closed.
proof fn witness_hygiene_missing_invocation_targets_not_assessed() {
    let e = LambdaEvidence { invocation_targets: None, ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets));
}

/// Hygiene invocation targets: a function that is a target is NotEligible.
proof fn witness_hygiene_invocation_target_not_eligible() {
    let e = LambdaEvidence { invocation_targets: Some(1), ..fn_evidence_spec(Some(0), Some(90)) };
    assert(classify_spec(CheckId::UnusedFunctionHygiene, e, 90) == Classification::NotEligible);
}

/// Version reference closure: a missing closure observation fails closed.
proof fn witness_version_missing_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: None, ..ver_evidence_spec(Some(0), Some(262_144)) };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure));
}

/// Version reference closure: a known-incomplete closure is not flagged.
proof fn witness_version_incomplete_reference_closure_not_assessed() {
    let e = LambdaEvidence { reference_closure_complete: Some(false), ..ver_evidence_spec(Some(0), Some(262_144)) };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::IncompleteReferenceClosure));
}

/// Version ARN closure: a missing version-closure observation fails closed.
proof fn witness_version_missing_version_closure_not_assessed() {
    let e = LambdaEvidence {
        version_reference_closure_complete: None,
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, e, 90)
        == Classification::NotAssessed(NotAssessedReason::MissingVersionReferenceClosure));
}

/// Active counterexample: an invoked function is NotEligible — no match,
/// no savings fabricated for the wrong subject.
proof fn witness_invoked_function_not_eligible() {
    assert(classify_spec(CheckId::UnusedFunctionHygiene, fn_evidence_spec(Some(1), Some(90)), 90)
        == Classification::NotEligible);
}

/// Active counterexample: a referenced version is NotEligible.
proof fn witness_referenced_version_not_eligible() {
    assert(classify_spec(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence_spec(Some(1), Some(262_144)),
        90,
    ) == Classification::NotEligible);
}

/// `$LATEST` with zero references is never a published-version flag.
proof fn witness_latest_version_not_eligible() {
    let latest = LambdaEvidence {
        resource_kind: ResourceKind::LatestVersion,
        ..ver_evidence_spec(Some(0), Some(262_144))
    };
    assert(classify_spec(CheckId::UnreferencedPublishedVersion, latest, 90)
        == Classification::NotEligible);
}

/// Check isolation: one subject matches only its own ID; the version check
/// is NotEligible for a function subject and vice versa.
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

/// Classification is never a billing claim.
pub open spec fn never_priced(check: CheckId, e: LambdaEvidence, min_lookback: i128) -> bool {
    match classify_spec(check, e, min_lookback) {
        Classification::Priced { .. } => false,
        _ => true,
    }
}

/// No classifier produces a Priced result, for every check and evidence
/// combination and every minimum lookback: a hygiene or cleanup flag never
/// becomes a billing claim.
pub fn witness_never_prices() {
    assert(forall|check: CheckId, e: LambdaEvidence, min_lookback: i128|
        #[trigger] never_priced(check, e, min_lookback));
}

/// Protection/retention blocks cleanup guidance for both IDs.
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

/// Executable linkage for the fail-closed adverse case: the single
/// executable body returns NotAssessed when the alias-reference
/// observation is removed — never a flag.
fn proves_missing_references_fail_closed_executable() {
    let result = classify(
        CheckId::UnreferencedPublishedVersion,
        ver_evidence(None, Some(262_144)),
        90,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

/// Executable linkage for the active counterexample: an invoked function
/// is NotEligible through the same single executable body.
fn proves_invoked_function_not_eligible_executable() {
    let result = classify(CheckId::UnusedFunctionHygiene, fn_evidence(Some(1), Some(90)), 90);
    assert(result == Classification::NotEligible);
}

fn main() {
}

} // verus!
