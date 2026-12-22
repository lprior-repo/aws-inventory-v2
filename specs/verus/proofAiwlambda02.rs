#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wlambda02.rs"]
mod wlambda02;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {

use wlambda02::*;

pub const FUNCTION_DIGEST: [u8; 32] = [
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
];

pub const VERSION_DIGEST: [u8; 32] = [
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
    9,
];

exec fn fn_evidence(invocations: Option<i128>, lookback: Option<i128>) -> (result: LambdaEvidence)
    ensures
        result.resource_kind == ResourceKind::Function,
        result.invocations_over_lookback == invocations,
        result.lookback_days == lookback,
        result.alias_references == None,
        result.invocation_targets == None,
        result.version_size_kib == None,
        result.storage_rate_per_gib_month == None,
        !result.protected,
        result.deployed_resource_digest == Some(
            [
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
                7,
            ],
        ),
{
    LambdaEvidence {
        resource_kind: ResourceKind::Function,
        invocations_over_lookback: invocations,
        lookback_days: lookback,
        alias_references: None,
        invocation_targets: None,
        version_size_kib: None,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some(FUNCTION_DIGEST),
    }
}

exec fn ver_evidence(
    references: Option<i128>,
    size_kib: Option<i128>,
    rate: Option<i128>,
) -> (result: LambdaEvidence)
    ensures
        result.resource_kind == ResourceKind::Version,
        result.invocations_over_lookback == None,
        result.lookback_days == None,
        result.alias_references == references,
        result.invocation_targets == Some(0),
        result.version_size_kib == size_kib,
        result.storage_rate_per_gib_month == rate,
        !result.protected,
        result.deployed_resource_digest == Some(VERSION_DIGEST),
{
    version_evidence_with_targets(references, Some(0), size_kib, rate)
}

exec fn version_evidence_with_targets(
    references: Option<i128>,
    targets: Option<i128>,
    size_kib: Option<i128>,
    rate: Option<i128>,
) -> (result: LambdaEvidence)
    ensures
        result.resource_kind == ResourceKind::Version,
        result.invocations_over_lookback == None,
        result.lookback_days == None,
        result.alias_references == references,
        result.invocation_targets == targets,
        result.version_size_kib == size_kib,
        result.storage_rate_per_gib_month == rate,
        !result.protected,
        result.deployed_resource_digest == Some(VERSION_DIGEST),
{
    LambdaEvidence {
        resource_kind: ResourceKind::Version,
        invocations_over_lookback: None,
        lookback_days: None,
        alias_references: references,
        invocation_targets: targets,
        version_size_kib: size_kib,
        storage_rate_per_gib_month: rate,
        protected: false,
        deployed_resource_digest: Some(VERSION_DIGEST),
    }
}

exec fn proves_unused_function_flagged_executable() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(0), Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::Flagged);
}

exec fn witness_classifier_only_missing_price_with_zero_references_and_targets() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = version_evidence_with_targets(Some(0), Some(0), Some(262_144), None);
    assert(evidence.alias_references == Some(0));
    assert(evidence.invocation_targets == Some(0));
    assert(evidence.version_size_kib == Some(262_144));
    assert(evidence.storage_rate_per_gib_month == None);
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate));
}

exec fn witness_unused_function_flagged() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(0), Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::Flagged);
}

exec fn witness_unreferenced_version_without_billed_storage_evidence() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = ver_evidence(Some(0), Some(262_144), Some(400));
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingBilledStorageEvidence));
}

exec fn witness_missing_invocations_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(None, Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingInvocations));
}

exec fn witness_missing_lookback_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(0), None);
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

exec fn witness_missing_references_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = ver_evidence(None, Some(262_144), Some(400));
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

exec fn witness_missing_version_size_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = ver_evidence(Some(0), None, None);
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingVersionSize));
}

exec fn witness_missing_version_specific_invocation_evidence_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = version_evidence_with_targets(Some(0), None, Some(262_144), Some(400));
    assert(evidence.invocation_targets == None);
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == classify_spec(CheckId::UnreferencedPublishedVersion, evidence, 30, 100));
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets));
}

exec fn witness_invoked_function_not_eligible() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(1), Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::NotEligible);
}

exec fn witness_referenced_version_not_eligible() {
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = ver_evidence(Some(1), Some(262_144), None);
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotEligible);
}

exec fn witness_active_invocation_target_blocks_version() {
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = LambdaEvidence {
        invocation_targets: Some(1),
        ..ver_evidence(Some(0), Some(262_144), None)
    };
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotEligible);
}

exec fn witness_missing_aggregate_invocation_inventory_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = LambdaEvidence {
        invocation_targets: None,
        ..ver_evidence(Some(0), Some(262_144), Some(400))
    };
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets));
}

exec fn witness_check_isolation() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let function = fn_evidence(Some(0), Some(30));
    let version_on_function = classify(CheckId::UnreferencedPublishedVersion, function, 30, 100);
    assert(version_on_function == Classification::NotEligible);
    let version = ver_evidence(Some(0), Some(262_144), None);
    let hygiene_on_version = classify(CheckId::UnusedFunctionHygiene, version, 30, 100);
    assert(hygiene_on_version == Classification::NotEligible);
}

pub exec fn witness_hygiene_never_prices() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(0), Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::Flagged);
}

exec fn witness_threshold_either_side_symbolic() {
    let equality = threshold_classification(100, 100);
    proof {
        reveal(threshold_classification_spec);
    }
    assert(equality == Classification::Priced { monthly_savings: 100 });
    let below = threshold_classification(99, 100);
    assert(below == Classification::BelowThreshold { delta: 99 });
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let version = version_evidence_with_targets(Some(0), None, Some(262_144), Some(400));
    assert(version.invocation_targets == None);
    assert(version.version_size_kib == Some(262_144));
    let classification = classify(CheckId::UnreferencedPublishedVersion, version, 30, 100);
    assert(classification == classify_spec(
        CheckId::UnreferencedPublishedVersion,
        version,
        30,
        100,
    ));
    assert(classification == Classification::NotAssessed(
        NotAssessedReason::MissingInvocationTargets,
    ));
}

exec fn witness_threshold_boundary() {
    let exact = threshold_classification(100, 100);
    proof {
        reveal(threshold_classification_spec);
    }
    assert(exact == Classification::Priced { monthly_savings: 100 });
    let below = threshold_classification(99, 100);
    assert(below == Classification::BelowThreshold { delta: 99 });
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let version = version_evidence_with_targets(Some(0), None, Some(262_144), Some(400));
    assert(version.invocation_targets == None);
    assert(version.version_size_kib == Some(262_144));
    let version_result = classify(CheckId::UnreferencedPublishedVersion, version, 30, 100);
    assert(version_result == classify_spec(
        CheckId::UnreferencedPublishedVersion,
        version,
        30,
        100,
    ));
    assert(version_result == Classification::NotAssessed(
        NotAssessedReason::MissingInvocationTargets,
    ));
}

exec fn witness_protected_blocked() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let protected_fn = LambdaEvidence { protected: true, ..fn_evidence(Some(0), Some(30)) };
    let fn_result = classify(CheckId::UnusedFunctionHygiene, protected_fn, 30, 100);
    assert(fn_result == Classification::NotEligible);
    let protected_ver = LambdaEvidence {
        protected: true,
        ..ver_evidence(Some(0), Some(262_144), None)
    };
    let version_result = classify(CheckId::UnreferencedPublishedVersion, protected_ver, 30, 100);
    assert(version_result == Classification::NotEligible);
}

exec fn witness_zero_delta_zero_threshold() {
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = version_evidence_with_targets(Some(0), None, Some(0), Some(400));
    assert(evidence.invocation_targets == None);
    assert(evidence.version_size_kib == Some(0));
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 0);
    assert(result == classify_spec(CheckId::UnreferencedPublishedVersion, evidence, 30, 0));
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingInvocationTargets));
}

exec fn proves_missing_references_fail_closed_executable() {
    proof {
        reveal(classify_spec);
        reveal(classify_version_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = ver_evidence(None, Some(262_144), Some(400));
    let result = classify(CheckId::UnreferencedPublishedVersion, evidence, 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAliasReferences));
}

exec fn proves_invoked_function_not_eligible_executable() {
    proof {
        reveal(classify_spec);
        reveal(classify_hygiene_spec);
        reveal(quantities_valid_spec);
        reveal(opt_nonnegative_spec);
    }
    let evidence = fn_evidence(Some(1), Some(30));
    let result = classify(CheckId::UnusedFunctionHygiene, evidence, 30, 100);
    assert(result == Classification::NotEligible);
}

fn main() {
}

}
