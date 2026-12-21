#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/webs06/checks.rs"]
mod webs06;
#[path = "../../crates/assessment/src/waste/webs06/flux_core.rs"]
mod flux_core;

use vstd::prelude::*;
use webs06::*;

verus! {

fn standard_vol(gib: i128) -> (r: VolumeEvidence)
    ensures
        r == (VolumeEvidence {
            volume_id: VolumeId(1),
            volume_type: VolumeType::Standard,
            provisioned_gib: gib,
            guest_filesystem: None,
            lookback_hours: 24,
            protection: Protection::Unprotected,
        }),
{
    VolumeEvidence {
        volume_id: VolumeId(1),
        volume_type: VolumeType::Standard,
        provisioned_gib: gib,
        guest_filesystem: None,
        lookback_hours: 24,
        protection: Protection::Unprotected,
    }
}

fn gp3_vol(gib: i128, used: Option<i128>, protection: Protection) -> (r: VolumeEvidence)
    ensures
        r == (VolumeEvidence {
            volume_id: VolumeId(2),
            volume_type: VolumeType::Gp3,
            provisioned_gib: gib,
            guest_filesystem: match used {
                Some(u) => Some(FilesystemObservation { used_gib: u, window_complete: true }),
                None => None,
            },
            lookback_hours: 24,
            protection: protection,
        }),
{
    VolumeEvidence {
        volume_id: VolumeId(2),
        volume_type: VolumeType::Gp3,
        provisioned_gib: gib,
        guest_filesystem: match used {
            Some(u) => Some(FilesystemObservation { used_gib: u, window_complete: true }),
            None => None,
        },
        lookback_hours: 24,
        protection: protection,
    }
}

fn rates_all() -> (r: EbsRates)
    ensures
        r == EbsRates::fully_proven(),
{
    EbsRates::fully_proven()
}

/// Deployed legacy example: 100 GiB standard @10/GiB-mo, gp3 @8/GiB-mo
/// => gap 2 × 100 = 200 >= 100 threshold => Priced(200, actionable).
fn witness_legacy_priced() {
    let vol = VolumeEvidence { volume_id: VolumeId(0x0abc1234), ..standard_vol(100) };
    let result = classify(CheckId::LegacyMagneticRateGap, vol, rates_all(), 100);
    assert(result == Classification::Priced {
        monthly_savings: 200,
        guidance: Guidance::Actionable,
    });
}

/// A 721-hour positive interval remains assessable; 720 is only the finite TLA model boundary.
fn witness_lookback_above_model_boundary() {
    let vol = VolumeEvidence { lookback_hours: 721, ..standard_vol(100) };
    let result = classify(CheckId::LegacyMagneticRateGap, vol, rates_all(), 100);
    assert(result == Classification::Priced {
        monthly_savings: 200,
        guidance: Guidance::Actionable,
    });
}

/// Deployed oversized example: used 100 of 1000 GiB, gp3 @8
/// => removable 885 GiB × 8 = 7080 >= 100 => Priced(7080, actionable).
fn witness_oversized_priced() {
    let vol = VolumeEvidence { volume_id: VolumeId(0x0abc1234), ..gp3_vol(1000, Some(100), Protection::Unprotected) };
    let result = classify(
        CheckId::OversizedFilesystem,
        vol,
        rates_all(),
        100,
    );
    assert(result == Classification::Priced {
        monthly_savings: 7080,
        guidance: Guidance::Actionable,
    });
}

/// Removing the magnetic source rate makes the legacy check NotAssessed
/// with MissingSourceRate — no savings claimed, no zero encoded.
fn witness_missing_rate_not_assessed() {
    let rates = EbsRates::without_magnetic_rate();
    let result = classify(CheckId::LegacyMagneticRateGap, standard_vol(100), rates, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingSourceRate));
}

/// Active counterexample: a gp3 volume through the legacy magnetic check
/// is NotEligible, so no savings is fabricated for the wrong class.
fn witness_wrong_class_not_eligible() {
    let result = classify(
        CheckId::LegacyMagneticRateGap,
        gp3_vol(1000, Some(100), Protection::Unprotected),
        rates_all(),
        100,
    );
    assert(result == Classification::NotEligible);
}

/// An incomplete guest observation window is ObservationIncomplete, never
/// priced from a partial series.
fn witness_incomplete_window_not_assessed() {
    let vol = VolumeEvidence {
        volume_id: VolumeId(3),
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000,
        guest_filesystem: Some(FilesystemObservation { used_gib: 100, window_complete: false }),
        lookback_hours: 24,
        protection: Protection::Unprotected,
    };
    let result = classify(CheckId::OversizedFilesystem, vol, rates_all(), 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::ObservationIncomplete));
}

/// Missing guest observation is MissingUsageObservation: unknown is never
/// zero.
fn witness_missing_usage_not_assessed() {
    let vol = VolumeEvidence { volume_id: VolumeId(0x0abc1234), ..gp3_vol(1000, None, Protection::Unprotected) };
    let result = classify(
        CheckId::OversizedFilesystem,
        vol,
        rates_all(),
        100,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUsageObservation));
}

/// Boundary exactness on concrete values: == flags, one below does not.
fn witness_threshold_boundary() {
    let exact = threshold_classification(100i128, 100i128, Guidance::Actionable);
    let below = threshold_classification(99i128, 100i128, Guidance::Actionable);
    let above = threshold_classification(101i128, 100i128, Guidance::Actionable);
    assert(exact == Classification::Priced {
        monthly_savings: 100,
        guidance: Guidance::Actionable,
    });
    assert(below == Classification::BelowThreshold { delta: 99 });
    assert(above == Classification::Priced {
        monthly_savings: 101,
        guidance: Guidance::Actionable,
    });
}

/// A non-positive threshold never turns a zero or a loss into a claim.
fn witness_zero_delta_zero_threshold() {
    let zero_delta: i128 = 0;
    let zero_threshold: i128 = 0;
    let loss: i128 = -5;
    let negative_threshold: i128 = -10;
    let zero_result = threshold_classification(zero_delta, zero_threshold, Guidance::Actionable);
    let loss_result = threshold_classification(loss, negative_threshold, Guidance::Blocked);
    assert(zero_result == Classification::BelowThreshold { delta: zero_delta });
    assert(loss_result == Classification::BelowThreshold { delta: loss });
}

/// Protection evidence is checked by the production classifier for each blocking state.
fn witness_protection_blocks_guidance() {
    let deletion_protected = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::DeletionProtected, ..standard_vol(100) },
        rates_all(),
        100,
    );
    let retained = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::Retained, ..standard_vol(100) },
        rates_all(),
        100,
    );
    let unobserved = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::Unobserved, ..standard_vol(100) },
        rates_all(),
        100,
    );
    assert(deletion_protected == Classification::Priced {
        monthly_savings: 200,
        guidance: Guidance::Blocked,
    });
    assert(retained == Classification::Priced {
        monthly_savings: 200,
        guidance: Guidance::Blocked,
    });
    assert(unobserved == Classification::Priced {
        monthly_savings: 200,
        guidance: Guidance::Blocked,
    });
}

/// Negative quantities and rates are rejected, never priced.
fn witness_negative_inputs_invalid() {
    let negative_used: i128 = -1;
    let used_result = classify(
        CheckId::OversizedFilesystem,
        gp3_vol(1000, Some(negative_used), Protection::Unprotected),
        rates_all(),
        100,
    );
    assert(used_result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let negative_rate: i128 = -10;
    let rates = EbsRates::with_rates(negative_rate, 8);
    let rate_result = classify(CheckId::LegacyMagneticRateGap, standard_vol(100), rates, 100);
    assert(rate_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

fn main() {
}

} // verus!
