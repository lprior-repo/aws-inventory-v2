#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws308.rs"]
mod ws308;

use vstd::prelude::*;
use ws308::*;

verus! {
fn witness_positive_exact_cur_cost() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(90),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.id == CheckId::EarlyDeletionFees);
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
        reason: FindingReason::EarlyDeletionFee,
    });
    assert(result.evidence.age_days == Some(10));
    assert(10 < EARLY_DELETION_MINIMUM_AGE_DAYS);
    assert(result.economic_effect == EconomicEffect::IncurredCost {
        observed_charge_minor: 1,
        currency: CURRENCY,
        period: BILLING_PERIOD,
    });
}

fn witness_minimum_age_is_no_finding() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(70),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse {
        observed: PredicateObserved::AgeDays(30),
        threshold_or_counterexample: PredicateObserved::MinimumAgeDays(EARLY_DELETION_MINIMUM_AGE_DAYS),
    }));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
}

fn witness_zero_fee_is_not_a_finding() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(90),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(0),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::NoObservedFee));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity));
}

fn witness_missing_create_is_not_assessed() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Missing,
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NotAssessed(NotAssessedReason::MissingCreatedAt));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity));
}

fn witness_missing_delete_is_not_assessed() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(90),
        deleted_at_epoch_day: Observed::Missing,
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NotAssessed(NotAssessedReason::MissingDeletedAt));
}

fn witness_missing_cur_is_not_assessed() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(90),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Missing,
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NotAssessed(NotAssessedReason::MissingCurCharge));
}

fn witness_invalid_timeline_is_not_assessed() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(101),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NotAssessed(NotAssessedReason::InvalidObservation));
}

fn witness_deleted_outside_lookback_is_not_assessed() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(90),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 467,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: Observed::Known(1),
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NotAssessed(NotAssessedReason::OutsideLookback));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
}

fn witness_standard_is_not_eligible() {
    let ev = S3Evidence {
        created_at_epoch_day: Observed::Known(70),
        deleted_at_epoch_day: Observed::Known(100),
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::Standard),
        cur_charge_minor: Observed::Missing,
        complete_evidence: true,
    };
    let result = classify(ev);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::NotEligible));
}

fn main() {}
}
