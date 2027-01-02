#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws304.rs"]
mod ws304;

use vstd::prelude::*;
use ws304::*;

verus! {

pub fn cold_fixture() -> (result: ObjectEvidence)
    ensures
        result.storage_class == StorageClass::StandardIa,
        result.scope_complete,
        result.object_age_days == Some(30),
        result.access_log_days_complete == Some(90),
        result.accesses_in_window == Some(0),
        result.retrieval_log_days_complete == Some(90),
        result.retrieval_volume_milligi_b == Some(0),
        result.billed_gib_month_milli == Some(1000),
        result.current_rate_micros_per_gib_month == Some(20_000),
        result.candidate_rate_micros_per_gib_month == Some(12_000),
        result.retrieval_rate_micros_per_gib == Some(10_000),
        result.minimum_duration_days == Some(30),
        result.remaining_minimum_charge_micros == Some(0),
        !result.retention_locked,
{
    ObjectEvidence {
        subject_id: 1,
        storage_class: StorageClass::StandardIa,
        scope_complete: true,
        object_age_days: Some(30),
        access_log_days_complete: Some(90),
        accesses_in_window: Some(0),
        retrieval_log_days_complete: Some(90),
        retrieval_volume_milligi_b: Some(0),
        billed_gib_month_milli: Some(1000),
        current_rate_micros_per_gib_month: Some(20_000),
        candidate_rate_micros_per_gib_month: Some(12_000),
        retrieval_rate_micros_per_gib: Some(10_000),
        minimum_duration_days: Some(30),
        remaining_minimum_charge_micros: Some(0),
        retention_locked: false,
    }
}

pub fn archive_fixture() -> (result: ObjectEvidence)
    ensures
        result.storage_class == StorageClass::DeepArchive,
        result.scope_complete,
        result.object_age_days == Some(91),
        result.retrieval_log_days_complete == Some(90),
        result.retrieval_volume_milligi_b == Some(100),
        result.billed_gib_month_milli == Some(1000),
        result.current_rate_micros_per_gib_month == Some(20_000),
        result.candidate_rate_micros_per_gib_month == Some(4_000),
        result.retrieval_rate_micros_per_gib == Some(10_000),
        result.minimum_duration_days == Some(90),
        result.remaining_minimum_charge_micros == Some(0),
        !result.retention_locked,
{
    ObjectEvidence {
        storage_class: StorageClass::DeepArchive,
        object_age_days: Some(91),
        candidate_rate_micros_per_gib_month: Some(4_000),
        retrieval_volume_milligi_b: Some(100),
        minimum_duration_days: Some(90),
        ..cold_fixture()
    }
}

fn witness_cold_positive_contract() {
    let result = evaluate_check(CheckId::ColdIaObjects, cold_fixture());
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
    });
    assert(result.economic_effect == EconomicEffect::AvoidableSavings {
        amount_micros: 8_000,
        quote_source: QuoteSource::SyntheticFixture,
    });
    assert(result.remediation == Some(Remediation::CompareStandardIa));
}

fn witness_cold_oldest_bucket_access_is_adverse() {
    let evidence = ObjectEvidence {
        accesses_in_window: Some(1),
        ..cold_fixture()
    };
    let result = evaluate_check(CheckId::ColdIaObjects, evidence);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
    assert(result.remediation.is_none());
}

fn witness_cold_incomplete_window_is_unknown() {
    let evidence = ObjectEvidence {
        access_log_days_complete: Some(89),
        ..cold_fixture()
    };
    let result = evaluate_check(CheckId::ColdIaObjects, evidence);
    assert(result.disposition == Disposition::NotAssessed(
        NotAssessedReason::IncompleteAccessLogs {
            required_days: 90,
            complete_days: 89,
        },
    ));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
}

fn witness_cold_zero_retrieval_has_no_retrieval_fee() {
    let result = evaluate_check(CheckId::ColdIaObjects, ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..cold_fixture()
    });
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
    });
    assert(result.economic_effect == EconomicEffect::AvoidableSavings {
        amount_micros: 8_000,
        quote_source: QuoteSource::SyntheticFixture,
    });
}

fn witness_archive_positive_contract() {
    let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, archive_fixture());
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
    });
    assert(result.economic_effect == EconomicEffect::AvoidableSavings {
        amount_micros: 15_000,
        quote_source: QuoteSource::SyntheticFixture,
    });
    assert(result.remediation == Some(Remediation::CompareArchiveAndRestore));
}

fn witness_archive_retrieval_rate_near_miss() {
    let evidence = ObjectEvidence {
        retrieval_rate_micros_per_gib: Some(170_000),
        ..archive_fixture()
    };
    let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, evidence);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::NoPositiveSavings));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoPositiveSavings,
    ));
    assert(result.remediation.is_none());
}

fn witness_archive_missing_retrieval_rate_is_unknown() {
    let evidence = ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..archive_fixture()
    };
    let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, evidence);
    assert(result.disposition == Disposition::NotAssessed(
        NotAssessedReason::MissingRetrievalRate,
    ));
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
}

fn witness_archive_minimum_duration_boundary() {
    let evidence = ObjectEvidence {
        object_age_days: Some(90),
        ..archive_fixture()
    };
    let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, evidence);
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
    });
    let evidence = ObjectEvidence {
        object_age_days: Some(89),
        ..archive_fixture()
    };
    let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, evidence);
    assert(result.disposition == Disposition::NoFinding(NoFindingReason::PredicateFalse));
}

fn witness_retention_blocks_economic_claim_and_remediation() {
    let evidence = ObjectEvidence {
        retention_locked: true,
        ..cold_fixture()
    };
    let result = evaluate_check(CheckId::ColdIaObjects, evidence);
    assert(result.disposition == Disposition::Finding {
        class: FindingClass::Waste,
    });
    assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
        NoEconomicClaimReason::NoVerifiedOpportunity,
    ));
    assert(result.remediation.is_none());
}

fn witness_real_core_pricing_contract(check: CheckId, evidence: ObjectEvidence) {
    let result = evaluate_check(check, evidence);
    match result.economic_effect {
        EconomicEffect::AvoidableSavings { amount_micros, .. } => {
            assert(amount_micros > 0);
            assert(!evidence.retention_locked);
            assert(result.remediation.is_some());
        },
        EconomicEffect::NoEconomicClaim(_) => {},
    }
    match check {
        CheckId::ColdIaObjects => {
            if !evidence.scope_complete
                || evidence.object_age_days.is_none()
                || evidence.access_log_days_complete.is_none()
                || match evidence.access_log_days_complete {
                    Some(days) => days < 90u8,
                    None => false,
                }
                || evidence.accesses_in_window.is_none()
                || evidence.retrieval_log_days_complete.is_none()
                || match evidence.retrieval_log_days_complete {
                    Some(days) => days < 90u8,
                    None => false,
                }
                || evidence.retrieval_volume_milligi_b.is_none()
                || evidence.billed_gib_month_milli.is_none()
                || evidence.current_rate_micros_per_gib_month.is_none()
                || evidence.candidate_rate_micros_per_gib_month.is_none()
                || evidence.remaining_minimum_charge_micros.is_none()
                || (evidence.retrieval_volume_milligi_b != Some(0u64)
                    && evidence.retrieval_rate_micros_per_gib.is_none()) {
                assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity));
                assert(result.remediation.is_none());
            }
        },
        CheckId::ArchiveRetrievalBreakeven => {
            if !evidence.scope_complete
                || evidence.object_age_days.is_none()
                || evidence.minimum_duration_days.is_none()
                || evidence.retrieval_log_days_complete.is_none()
                || evidence.retrieval_volume_milligi_b.is_none()
                || evidence.retrieval_rate_micros_per_gib.is_none()
                || evidence.billed_gib_month_milli.is_none()
                || evidence.current_rate_micros_per_gib_month.is_none()
                || evidence.candidate_rate_micros_per_gib_month.is_none()
                || evidence.remaining_minimum_charge_micros.is_none() {
                assert(result.economic_effect == EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity));
                assert(result.remediation.is_none());
            }
        },
    }
}

fn main() {}

}
