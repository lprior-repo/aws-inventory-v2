#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/webs06/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[path = "../../crates/assessment/src/waste/webs06/checks.rs"]
mod webs06;

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use webs06::*;

#[cfg(inventory_verus)]
verus! {

fn standard_vol(gib: i128) -> (r: VolumeEvidence)
    ensures
        r == (VolumeEvidence {
            volume_id: VolumeId(1i128),
            volume_type: VolumeType::Standard,
            provisioned_gib: gib,
            guest_filesystem: None,
            supported_target_gib: None,
            documented_performance: Some(true),
            attached: Some(false),
            mounted: Some(false),
            in_ami_chain: Some(false),
            stopped_recovery_asset: Some(false),
            kubernetes_claim: Some(false),
            compliance_retention: Some(false),
            lookback_hours: 24i128,
            protection: Protection::Unprotected,
        }),
{
    VolumeEvidence {
        volume_id: VolumeId(1i128),
        volume_type: VolumeType::Standard,
        provisioned_gib: gib,
        guest_filesystem: None,
        supported_target_gib: None,
        documented_performance: Some(true),
        attached: Some(false),
        mounted: Some(false),
        in_ami_chain: Some(false),
        stopped_recovery_asset: Some(false),
        kubernetes_claim: Some(false),
        compliance_retention: Some(false),
        lookback_hours: 24i128,
        protection: Protection::Unprotected,
    }
}

fn gp3_vol(gib: i128, used: Option<i128>, protection: Protection) -> (r: VolumeEvidence)
    ensures
        r == (VolumeEvidence {
            volume_id: VolumeId(2i128),
            volume_type: VolumeType::Gp3,
            provisioned_gib: gib,
            guest_filesystem: match used {
                Some(u) => Some(FilesystemObservation { used_gib: u, allocated_gib: gib, window_complete: true }),
                None => None,
            },
            supported_target_gib: match used { Some(u) => Some(if u > 0 { u } else { 1 }), None => None },
            documented_performance: None,
            attached: Some(false),
            mounted: Some(false),
            in_ami_chain: Some(false),
            stopped_recovery_asset: Some(false),
            kubernetes_claim: Some(false),
            compliance_retention: Some(false),
            lookback_hours: 720i128,
            protection: protection,
        }),
{
    VolumeEvidence {
        volume_id: VolumeId(2i128),
        volume_type: VolumeType::Gp3,
        provisioned_gib: gib,
        guest_filesystem: match used {
            Some(u) => Some(FilesystemObservation { used_gib: u, allocated_gib: gib, window_complete: true }),
            None => None,
        },
        supported_target_gib: match used { Some(u) => Some(if u > 0 { u } else { 1 }), None => None },
        documented_performance: None,
        attached: Some(false),
        mounted: Some(false),
        in_ami_chain: Some(false),
        stopped_recovery_asset: Some(false),
        kubernetes_claim: Some(false),
        compliance_retention: Some(false),
        lookback_hours: 720i128,
        protection: protection,
    }
}

fn rates_all() -> (r: EbsRates)
    ensures
        webs06::spec_ebs_magnetic_rate_scaled(r) == Some(100_000i128),
        webs06::spec_ebs_gp3_rate_scaled(r) == Some(80_000i128),
{
    webs06::proof_rates_all()
}

fn witness_legacy_priced() {
    let vol = VolumeEvidence { volume_id: VolumeId(0x0abc1234i128), ..standard_vol(100i128) };
    let rates = rates_all();
    let result = classify(CheckId::LegacyMagneticRateGap, vol, rates, 100i128);
    assert(result == Classification::Priced {
        monthly_savings: 200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_lookback_above_model_boundary() {
    let vol = VolumeEvidence { lookback_hours: 721i128, ..standard_vol(100i128) };
    let result = classify(CheckId::LegacyMagneticRateGap, vol, rates_all(), 100i128);
    assert(result == Classification::Priced {
        monthly_savings: 200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_public_legacy_priced() {
    let volume = VolumeEvidence { volume_id: VolumeId(0x0abc1234i128), ..standard_vol(100i128) };
    let result = classify(CheckId::LegacyMagneticRateGap, volume, rates_all(), 100i128);
    assert(result == Classification::Priced {
        monthly_savings: 200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_public_oversized_priced() {
    let volume = VolumeEvidence {
        volume_id: VolumeId(0x0abc1234i128),
        ..gp3_vol(1000i128, Some(100i128), Protection::Unprotected)
    };
    let result = classify(CheckId::OversizedFilesystem, volume, rates_all(), 100i128);
    assert(result == Classification::Priced {
        monthly_savings: 7200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_oversized_priced() {
    let vol = VolumeEvidence {
        volume_id: VolumeId(0x0abc1234i128),
        ..gp3_vol(1000i128, Some(100i128), Protection::Unprotected)
    };
    let result = classify(CheckId::OversizedFilesystem, vol, rates_all(), 100i128);
    assert(result == Classification::Priced {
        monthly_savings: 7200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_missing_rate_not_assessed() {
    let rates = webs06::proof_rates_without_magnetic();
    let result = classify(CheckId::LegacyMagneticRateGap, standard_vol(100i128), rates, 100i128);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingSourceRate));
}

fn witness_wrong_class_not_eligible() {
    let result = classify(
        CheckId::LegacyMagneticRateGap,
        gp3_vol(1000i128, Some(100i128), Protection::Unprotected),
        rates_all(),
        100i128,
    );
    assert(result == Classification::NotEligible);
}

fn witness_incomplete_window_not_assessed() {
    let vol = VolumeEvidence {
        volume_id: VolumeId(3i128),
        volume_type: VolumeType::Gp3,
        provisioned_gib: 1000i128,
        guest_filesystem: Some(FilesystemObservation { used_gib: 100i128, allocated_gib: 1000i128, window_complete: false }),
        ..gp3_vol(1000i128, Some(100i128), Protection::Unprotected)
    };
    let result = classify(CheckId::OversizedFilesystem, vol, rates_all(), 100i128);
    assert(result == Classification::NotAssessed(NotAssessedReason::ObservationIncomplete));
}

fn witness_missing_usage_not_assessed() {
    let vol = VolumeEvidence {
        volume_id: VolumeId(0x0abc1234i128),
        ..gp3_vol(1000i128, None, Protection::Unprotected)
    };
    let result = classify(CheckId::OversizedFilesystem, vol, rates_all(), 100i128);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUsageObservation));
}

fn witness_threshold_boundary() {
    let exact = threshold_classification(100i128, 100i128, Guidance::Actionable);
    let below = threshold_classification(99i128, 100i128, Guidance::Actionable);
    let above = threshold_classification(101i128, 100i128, Guidance::Actionable);
    assert(exact == Classification::Priced {
        monthly_savings: 100i128,
        guidance: Guidance::Actionable,
    });
    assert(below == Classification::Priced { monthly_savings: 99i128, guidance: Guidance::Actionable });
    assert(above == Classification::Priced {
        monthly_savings: 101i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_zero_delta_zero_threshold() {
    let zero_delta: i128 = 0i128;
    let zero_threshold: i128 = 0i128;
    let loss: i128 = -5i128;
    let negative_threshold: i128 = -10i128;
    let zero_result = threshold_classification(zero_delta, zero_threshold, Guidance::Actionable);
    let loss_result = threshold_classification(loss, negative_threshold, Guidance::Blocked);
    assert(zero_result == Classification::BelowThreshold { delta: zero_delta });
    assert(loss_result == Classification::BelowThreshold { delta: loss });
}

fn witness_protection_blocks_guidance() {
    let deletion_protected = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::DeletionProtected, ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    let retained = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::Retained, ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    let unobserved = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { protection: Protection::Unobserved, ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    assert(deletion_protected == Classification::NotEligible);
    assert(retained == Classification::NotEligible);
    assert(unobserved == Classification::NotAssessed(NotAssessedReason::ObservationIncomplete));
}

fn witness_public_supported_target_controls() {
    let base = gp3_vol(1000i128, Some(100i128), Protection::Unprotected);
    let independent = classify(
        CheckId::OversizedFilesystem,
        VolumeEvidence { supported_target_gib: Some(200i128), ..base },
        rates_all(),
        100i128,
    );
    let below_usage = classify(
        CheckId::OversizedFilesystem,
        VolumeEvidence { supported_target_gib: Some(99i128), ..base },
        rates_all(),
        100i128,
    );
    let zero = classify(
        CheckId::OversizedFilesystem,
        VolumeEvidence { supported_target_gib: Some(0i128), ..base },
        rates_all(),
        100i128,
    );
    let beyond_provisioned = classify(
        CheckId::OversizedFilesystem,
        VolumeEvidence { supported_target_gib: Some(1001i128), ..base },
        rates_all(),
        100i128,
    );
    assert(independent == Classification::Priced {
        monthly_savings: 6400i128,
        guidance: Guidance::Actionable,
    });
    assert(below_usage == Classification::NotAssessed(NotAssessedReason::UnsupportedTargetSize));
    assert(zero == Classification::NotAssessed(NotAssessedReason::UnsupportedTargetSize));
    assert(beyond_provisioned == Classification::NotAssessed(NotAssessedReason::UnsupportedTargetSize));
}

fn witness_legacy_documented_performance_controls() {
    let missing = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { documented_performance: None, ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    let incompatible = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { documented_performance: Some(false), ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    let compatible = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { documented_performance: Some(true), ..standard_vol(100i128) },
        rates_all(),
        100i128,
    );
    assert(missing == Classification::NotAssessed(NotAssessedReason::ObservationIncomplete));
    assert(incompatible == Classification::NotEligible);
    assert(compatible == Classification::Priced {
        monthly_savings: 200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_exclusion_evidence_controls() {
    let baseline = standard_vol(100i128);
    let incomplete = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { attached: None, ..baseline },
        rates_all(),
        100i128,
    );
    let excluded = classify(
        CheckId::LegacyMagneticRateGap,
        VolumeEvidence { compliance_retention: Some(true), ..baseline },
        rates_all(),
        100i128,
    );
    let eligible = classify(CheckId::LegacyMagneticRateGap, baseline, rates_all(), 100i128);
    assert(incomplete == Classification::NotAssessed(NotAssessedReason::ExcludedResource));
    assert(excluded == Classification::NotEligible);
    assert(eligible == Classification::Priced {
        monthly_savings: 200i128,
        guidance: Guidance::Actionable,
    });
}

fn witness_negative_inputs_invalid() {
    let negative_used: i128 = -1i128;
    let used_result = classify(
        CheckId::OversizedFilesystem,
        gp3_vol(1000i128, Some(negative_used), Protection::Unprotected),
        rates_all(),
        100i128,
    );
    assert(used_result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let negative_rate: i128 = -10i128;
    let rates = webs06::proof_rates_with_values(negative_rate, 80_000i128);
    let rate_result = classify(
        CheckId::LegacyMagneticRateGap,
        standard_vol(100i128),
        rates,
        100i128,
    );
    assert(rate_result == Classification::NotAssessed(NotAssessedReason::InvalidRate));
}

fn witness_public_classifier_complete_guest_accepts_then_rejects_and_recovers() {
    let volume = VolumeEvidence {
        volume_id: VolumeId(0x0abc1234i128),
        ..gp3_vol(1000i128, Some(100i128), Protection::Unprotected)
    };
    let rates = rates_all();
    let accepted = classify(CheckId::OversizedFilesystem, volume, rates, 100i128);
    assert(accepted == Classification::Priced {
        monthly_savings: 7200i128,
        guidance: Guidance::Actionable,
    });

    let rejected_volume = VolumeEvidence {
        guest_filesystem: Some(FilesystemObservation { used_gib: 100i128, allocated_gib: 1000i128, window_complete: false }),
        ..volume
    };
    let rejected = classify(CheckId::OversizedFilesystem, rejected_volume, rates, 100i128);
    assert(rejected == Classification::NotAssessed(NotAssessedReason::ObservationIncomplete));

    let recovered = classify(CheckId::OversizedFilesystem, volume, rates, 100i128);
    assert(recovered == Classification::Priced {
        monthly_savings: 7200i128,
        guidance: Guidance::Actionable,
    });
}

fn main() {
}

}
