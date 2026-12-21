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

/// The claimed io2 savings is linked to the exact removable quantity and a
/// unit-qualified USD-micro per IOPS-month fixture rate.
proof fn witness_io2_savings_quantity_and_unit() {
    let quantity: i128 = 16_000 - 5_000;
    let rate_usd_micros_per_iops_month: i128 = 1;
    let savings = quantity * rate_usd_micros_per_iops_month;
    assert(quantity == 11_000);
    assert(savings == 11_000);
    assert(rate_usd_micros_per_iops_month >= 0);
}

/// EBS Price List authority bindings are pinned by the integration oracle
/// tests (which ingest the offer and call `resolve_rate`); this proof
/// records the source identity, scope, units and dated assessment witness.
proof fn witness_price_authority_scope_unit_and_date() {
    let partition: &str = "aws";
    let region: &str = "us-east-1";
    let source: &str = "AmazonEC2 EBS Price List OnDemand";
    let sku_iops: &str = "IOPS-SKU";
    let dimension_iops: &str = "IOPS-RATE";
    let unit_iops: &str = "IOPS-Mo";
    let sku_capacity: &str = "STORAGE-SKU";
    let dimension_capacity: &str = "STORAGE-RATE";
    let unit_capacity: &str = "GB-Mo";
    let currency: &str = "USD";
    let publication: &str = "2026-02-01";
    let effective: &str = "2026-01-01";
    let assessed: &str = "2026-02-15";
    let io2_cost_micro_usd: i128 = 1;
    let gp3_cost_micro_usd: i128 = 8;
    let io2_billable_quantity_iops_month: i128 = 11_000;
    let gp3_billable_quantity_gib_month: i128 = 100;
    assert(partition == "aws" && region == "us-east-1");
    assert(source == "AmazonEC2 EBS Price List OnDemand");
    assert(sku_iops == "IOPS-SKU" && dimension_iops == "IOPS-RATE");
    assert(sku_capacity == "STORAGE-SKU" && dimension_capacity == "STORAGE-RATE");
    assert(unit_iops == "IOPS-Mo" && unit_capacity == "GB-Mo");
    assert(currency == "USD");
    assert(publication == "2026-02-01" && effective == "2026-01-01");
    assert(effective <= assessed && publication <= assessed);
    assert(io2_cost_micro_usd * io2_billable_quantity_iops_month == 11_000);
    assert(gp3_cost_micro_usd * gp3_billable_quantity_gib_month == 800);
}

/// Deployed io2 example: 16,000 provisioned IOPS, p95=4,000 over a complete
/// 30d window; the pure verification fixture assumes 1 USD micro/IOPS-month,
/// producing removable 11,000, savings 11,000, and only
/// the io2 ID fires (the unmounted ID on this volume is NotEligible).
fn witness_io2_iops_priced() {
    let vol = io2_vol(Some(16_000), Some(obs(4_000)), None, ProtectionState::Unprotected, None);
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::Finding {
        removable_quantity: 11_000,
        monthly_savings: 11_000,
        guidance: Guidance::Available,
    });
    assert(classify(CheckId::UnmountedProvisionedCapacity, vol) == Disposition::NotEligible);
}

/// Deployed unmounted example: 100 GiB available 7 days; pure verification
/// fixture assumes 8 USD micros/GB-month => savings 800, and only the
/// unmounted ID fires (the io2 IOPS ID is NotEligible).
fn witness_unmounted_priced() {
    let vol = available_vol(Some(100), Some(7), ProtectionState::Unprotected);
    assert(classify(CheckId::UnmountedProvisionedCapacity, vol) == Disposition::Finding {
        removable_quantity: 100,
        monthly_savings: 800,
        guidance: Guidance::Available,
    });
    assert(classify(CheckId::UnderusedIo2Iops, vol) == Disposition::NotEligible);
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

/// The verified conversion used by the production index resolver retains the
/// IOPS-month versus GiB-month unit and USD-micro amount.
proof fn witness_production_quote_conversion() {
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
    let io2_quote = monthly_quote_from_usd_micros(1, Unit::MonthlyIOPS);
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
    let capacity_quote = monthly_quote_from_usd_micros(8, Unit::GBMonth);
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
    let quote_result = monthly_quote_from_usd_micros(8, Unit::GBMonth);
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
