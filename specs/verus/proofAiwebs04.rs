#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs04.rs"]
mod webs04;

use vstd::prelude::*;
use webs04::*;

verus! {

pub open spec fn io2_vol(
    prov_iops: Option<i128>,
    obs_iops: Option<UtilizationObservation>,
    unattached_days: Option<i128>,
    protection: ProtectionState,
    gib: Option<i128>,
) -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-0webs04"),
        volume_type: VolumeType::Io2,
        state: VolumeState::InUse,
        provisioned_gib: gib,
        provisioned_iops: prov_iops,
        observed_iops_p95: obs_iops,
        unattached_days,
        protection,
        iops_rate_per_unit_month: Some(1),
        storage_rate_per_gib_month: Some(8),
    }
}

pub open spec fn available_vol(
    gib: Option<i128>,
    unattached_days: Option<i128>,
    protection: ProtectionState,
) -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-1webs04"),
        volume_type: VolumeType::Io2,
        state: VolumeState::Available,
        provisioned_gib: gib,
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days,
        protection,
        iops_rate_per_unit_month: Some(1),
        storage_rate_per_gib_month: Some(8),
    }
}

pub open spec fn obs(p95: i128) -> UtilizationObservation {
    UtilizationObservation { p95, window_complete_30d: true }
}

/// Boundary exactness either side for io2 IOPS: provisioned at the target is
/// no finding; one IOPS above is a finding of exactly 1.
fn witness_iops_boundary_either_side() {
    let at = io2_vol(Some(5_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnderusedIo2Iops, at) == Disposition::NoFinding(
        NoFindingReason::NoRemovableCapacity,
    ));
    let one_above = io2_vol(
        Some(5_001),
        Some(obs(4_000)),
        None,
        ProtectionState::Unprotected,
        None,
    );
    assert(classify(CheckId::UnderusedIo2Iops, one_above) == Disposition::Finding {
        removable_quantity: 1,
        monthly_savings: 1,
        guidance: Guidance::Available,
    });
}

/// Boundary exactness either side for unmounted capacity: 6 days no finding,
/// 7 days priced.
fn witness_unmounted_boundary_either_side() {
    let six = available_vol(Some(100), Some(6), ProtectionState::Unprotected);
    assert(classify(CheckId::UnmountedProvisionedCapacity, six) == Disposition::NoFinding(
        NoFindingReason::NoRemovableCapacity,
    ));
    let seven = available_vol(Some(100), Some(7), ProtectionState::Unprotected);
    assert(classify(CheckId::UnmountedProvisionedCapacity, seven) == Disposition::Finding {
        removable_quantity: 100,
        monthly_savings: 800,
        guidance: Guidance::Available,
    });
}

/// Removing the required observation makes the io2 check not assessed; no
/// savings is fabricated.
fn witness_missing_observation_not_assessed() {
    let vol = io2_vol(Some(16_000), None, None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NotAssessed(
        NotAssessedReason::MissingUtilizationEvidence,
    ));
}

/// Removing the required observation interval (unattached_days) makes the
/// unmounted check not assessed; no savings is fabricated.
fn witness_missing_interval_not_assessed() {
    let vol = available_vol(Some(100), None, ProtectionState::Unprotected);
    assert(classify(CheckId::UnmountedProvisionedCapacity, vol) == Disposition::NotAssessed(
        NotAssessedReason::MissingObservationInterval,
    ));
}

/// Missing mandatory quantities for either eligible check remain not assessed.
fn witness_missing_required_fields_not_assessed() {
    let missing_iops = io2_vol(None, Some(obs(4_000)), None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnderusedIo2Iops, missing_iops) == Disposition::NotAssessed(
        NotAssessedReason::MissingRequiredField,
    ));
    let missing_gib = available_vol(None, Some(7), ProtectionState::Unprotected);
    assert(classify(CheckId::UnmountedProvisionedCapacity, missing_gib) == Disposition::NotAssessed(
        NotAssessedReason::MissingRequiredField,
    ));
}

/// Active io2 use at or above provisioned IOPS is not a waste finding.
fn witness_active_usage_no_match() {
    let vol = io2_vol(Some(7_500), Some(obs(6_000)), None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NoFinding(
        NoFindingReason::NoRemovableCapacity,
    ));
}

/// Unknown state is never assessed for either ID; no savings is claimed.
fn witness_unknown_state_not_assessed() {
    let vol = VolumeEvidence {
        state: VolumeState::Unknown,
        ..available_vol(Some(100), Some(7), ProtectionState::Unprotected)
    };
    assert(classify(CheckId::UnmountedProvisionedCapacity, vol) == Disposition::NotAssessed(
        NotAssessedReason::StateUnknown,
    ));
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NotAssessed(
        NotAssessedReason::StateUnknown,
    ));
}

/// Active counterexample: an in-use io2 volume run through the unmounted
/// check, and an available gp3 volume run through the io2 check, are both
/// NotEligible — no savings fabricated for the wrong class.
fn witness_wrong_class_not_eligible() {
    let vol = io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnmountedProvisionedCapacity, vol) == Disposition::NotEligible);
    let gp3 = VolumeEvidence { volume_type: VolumeType::Gp3, state: VolumeState::InUse, ..vol };
    assert(classify(CheckId::UnderusedIo2Iops, gp3) == Disposition::NotEligible);
}

/// The indexed resolver's Rate fields retain monthly unit and USD-micro scale.
proof fn witness_production_quote_conversion() {
    assert(monthly_quote_from_indexed_rate(80_001, Unit::GBMonth, true, Unit::GBMonth) == Err(
        NotAssessedReason::UnrepresentablePrice,
    ));
    assert(monthly_quote_from_indexed_rate(80_000, Unit::MonthlyIOPS, true, Unit::GBMonth) == Err(
        NotAssessedReason::InvalidPriceUnitOrCurrency,
    ));
    assert(monthly_quote_from_indexed_rate(-10_000, Unit::MonthlyIOPS, true, Unit::MonthlyIOPS)
        == Err(NotAssessedReason::UnrepresentablePrice));
    assert(monthly_quote_from_usd_micros(8, Unit::GBMonth) == Ok(
        EbsMonthlyQuote {
            amount_micros_per_unit_month: 8,
            unit: EbsQuoteUnit::GibMonth,
            currency_is_usd: true,
        },
    ));
    assert(monthly_quote_from_usd_micros(1, Unit::MonthlyIOPS) == Ok(
        EbsMonthlyQuote {
            amount_micros_per_unit_month: 1,
            unit: EbsQuoteUnit::IopsMonth,
            currency_is_usd: true,
        },
    ));
}

/// The production quote conversion is consumed by the same classifier the
/// Price List resolver calls for both pricing units.
proof fn witness_production_quote_bridge_both_eligible_units() {
    let io2 = io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None);
    let io2_quote = monthly_quote_from_indexed_rate(
        10_000,
        Unit::MonthlyIOPS,
        true,
        Unit::MonthlyIOPS,
    );
    assert(io2_quote == Ok(
        EbsMonthlyQuote {
            amount_micros_per_unit_month: 1,
            unit: EbsQuoteUnit::IopsMonth,
            currency_is_usd: true,
        },
    ));
    let io2_accepted = match io2_quote {
        Ok(value) => value,
        Err(_) => EbsMonthlyQuote {
            amount_micros_per_unit_month: 0,
            unit: EbsQuoteUnit::IopsMonth,
            currency_is_usd: false,
        },
    };
    assert(classify_with_monthly_quote(CheckId::UnderusedIo2Iops, &io2, Some(io2_accepted))
        == classify_with_rates(CheckId::UnderusedIo2Iops, &io2, Some(1)));
    let bad_unit = EbsMonthlyQuote { unit: EbsQuoteUnit::GibMonth, ..io2_accepted };
    assert(classify_with_monthly_quote(CheckId::UnderusedIo2Iops, &io2, Some(bad_unit))
        == Disposition::NotAssessed(NotAssessedReason::InvalidPriceUnitOrCurrency));
    let bad_currency = EbsMonthlyQuote { currency_is_usd: false, ..io2_accepted };
    assert(classify_with_monthly_quote(CheckId::UnderusedIo2Iops, &io2, Some(bad_currency))
        == Disposition::NotAssessed(NotAssessedReason::InvalidPriceUnitOrCurrency));

    let available = available_vol(Some(100), Some(7), ProtectionState::Unprotected);
    let capacity_quote = monthly_quote_from_indexed_rate(
        80_000,
        Unit::GBMonth,
        true,
        Unit::GBMonth,
    );
    assert(capacity_quote == Ok(
        EbsMonthlyQuote {
            amount_micros_per_unit_month: 8,
            unit: EbsQuoteUnit::GibMonth,
            currency_is_usd: true,
        },
    ));
    let capacity_accepted = match capacity_quote {
        Ok(value) => value,
        Err(_) => EbsMonthlyQuote {
            amount_micros_per_unit_month: 0,
            unit: EbsQuoteUnit::GibMonth,
            currency_is_usd: false,
        },
    };
    assert(classify_with_monthly_quote(
        CheckId::UnmountedProvisionedCapacity,
        &available,
        Some(capacity_accepted),
    ) == classify_with_rates(CheckId::UnmountedProvisionedCapacity, &available, Some(8)));
    assert(classify_with_monthly_quote(
        CheckId::UnderusedIo2Iops,
        &available,
        Some(capacity_accepted),
    ) == Disposition::NotEligible);
}

/// An unmounted item rejected for missing quote never carries stale savings;
/// a later accepted GiB-month quote recovers using this production helper.
proof fn witness_unmounted_quote_rejection_and_recovery() {
    let vol = available_vol(Some(100), Some(7), ProtectionState::Unprotected);
    assert(classify_with_monthly_quote(CheckId::UnmountedProvisionedCapacity, &vol, None)
        == Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence));
    let quote_result = monthly_quote_from_indexed_rate(80_000, Unit::GBMonth, true, Unit::GBMonth);
    assert(quote_result == Ok(
        EbsMonthlyQuote {
            amount_micros_per_unit_month: 8,
            unit: EbsQuoteUnit::GibMonth,
            currency_is_usd: true,
        },
    ));
    let accepted = match quote_result {
        Ok(value) => value,
        Err(_) => EbsMonthlyQuote {
            amount_micros_per_unit_month: 0,
            unit: EbsQuoteUnit::GibMonth,
            currency_is_usd: false,
        },
    };
    assert(accepted.amount_micros_per_unit_month == 8);
    assert(accepted.unit == EbsQuoteUnit::GibMonth);
    assert(accepted.currency_is_usd);
    assert(classify_with_monthly_quote(CheckId::UnmountedProvisionedCapacity, &vol, Some(accepted))
        == Disposition::Finding {
        removable_quantity: 100,
        monthly_savings: 800,
        guidance: Guidance::Available,
    });
}

/// A positive removable quantity without a resolved rate is NoEconomicClaim
/// (MissingPriceQuote) — no savings figure is guessed.
fn witness_unresolved_rate_no_economic_claim() {
    let vol = VolumeEvidence {
        iops_rate_per_unit_month: None,
        ..io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None)
    };
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NoEconomicClaim(
        NoEconomicReason::MissingPriceQuote,
    ));
}

/// A zero rate cannot be represented as positive monthly savings.
fn witness_zero_rate_no_economic_claim() {
    let vol = VolumeEvidence {
        iops_rate_per_unit_month: Some(0),
        ..io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None)
    };
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NoEconomicClaim(
        NoEconomicReason::ZeroMonthlySavings,
    ));
}

/// Protection and retention keep the priced finding but block guidance.
fn witness_protection_blocks_guidance() {
    let protected = io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Protected, None);
    assert(classify(CheckId::UnderusedIo2Iops, protected) == Disposition::Finding {
        removable_quantity: 11_000,
        monthly_savings: 11_000,
        guidance: Guidance::BlockedBy(ProtectionState::Protected),
    });
    let retained = io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Retained, None);
    assert(classify(CheckId::UnderusedIo2Iops, retained) == Disposition::Finding {
        removable_quantity: 11_000,
        monthly_savings: 11_000,
        guidance: Guidance::BlockedBy(ProtectionState::Retained),
    });
}

fn main() {
}

} // verus!
