#[cfg(inventory_verus)]
use self::flux_core::{iops_rule_spec, rule_for_spec, throughput_rule_spec};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
mod deployment;
#[cfg(not(inventory_verus))]
pub use deployment::*;
#[cfg(inventory_verus)]
#[path = "webs03/verus_proofs.rs"]
mod verus_proofs;

#[path = "webs03/flux_core.rs"]
pub(crate) mod flux_core;

#[cfg(not(inventory_verus))]
pub(crate) use flux_core::quantities_valid;
pub use flux_core::{
    AwsSource, CheckId, DependencyScope, DeploymentEvidence, EvidenceUnit, ExcessPrice, ExcessRate,
    Exclusion, Gp3Baseline, NotAssessedReason, ProtectionStatus, Remediation, RetentionStatus,
    Rule, Unpriced, VolumeEvidence, VolumeKind, baseline_default, check_id_str, iops_rule,
    rule_for, throughput_rule,
};
#[cfg(not(inventory_verus))]
pub use flux_core::{RULES, excess_of, qualifies};
pub(crate) use flux_core::{checked_excess, qualifies_values, quantities_valid_values};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { excess: i128, monthly_micros: i128 },
    Unpriced { excess: i128, reason: Unpriced },
    BelowThreshold,
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment {
    Priced { excess: i128, monthly_micros: i128 },
    Unpriced { excess: i128, reason: Unpriced },
    BelowThreshold,
    Excluded(Exclusion),
    NotAssessed(NotAssessedReason),
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, vol: VolumeEvidence, rate: Option<ExcessRate>) -> Classification {
    let rule = rule_for(check);
    if !quantities_valid(vol) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if rate.is_some_and(|r| r.micros_per_unit_month < 0) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let Some(_observed) = vol.max_observed else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    };
    if vol
        .lookback_days
        .is_none_or(|days| days < rule.lookback_days)
    {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if !qualifies(vol, rule.threshold) {
        return Classification::BelowThreshold;
    }
    let excess = match checked_excess(vol.provisioned, rule.threshold) {
        Some(value) => value,
        None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    match rate {
        Some(r) => {
            if r.priced_quantity != excess {
                return Classification::Unpriced {
                    excess,
                    reason: Unpriced::QuantityMismatch,
                };
            }
            match r.micros_per_unit_month.checked_mul(excess) {
                Some(monthly_micros) => Classification::Priced {
                    excess,
                    monthly_micros,
                },
                None => Classification::Unpriced {
                    excess,
                    reason: Unpriced::ArithmeticOverflow,
                },
            }
        }
        None => Classification::Unpriced {
            excess,
            reason: Unpriced::NoProvenRate,
        },
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn deployed_fields_valid(check: CheckId, evidence: DeploymentEvidence) -> bool {
        evidence.kind.is_some()
            && evidence.config_source.is_some()
            && evidence.metric_source.is_some()
            && evidence.unit.is_some()
            && evidence.kind == Some(rule_for_spec(check).eligible_kind)
            && evidence.config_source == Some(rule_for_spec(check).config_source)
            && evidence.metric_source == Some(rule_for_spec(check).metric_source)
            && evidence.unit == Some(rule_for_spec(check).unit)
    }

    pub open spec fn deployed_amounts_valid(
        evidence: DeploymentEvidence,
        price: Option<ExcessPrice>,
    ) -> bool {
        0 <= evidence.volume.provisioned
            && match evidence.volume.max_observed {
                Some(observed) => 0 <= observed,
                None => true,
            }
            && match price {
                Some(p) => 0 <= p.priced_quantity && 0 <= p.monthly_micros,
                None => true,
            }
    }

    pub open spec fn deployed_observation_valid(
        check: CheckId,
        evidence: DeploymentEvidence,
    ) -> bool {
        evidence.volume.max_observed.is_some()
            && match evidence.volume.lookback_days {
                Some(days) => days >= rule_for_spec(check).lookback_days,
                None => false,
            }
    }

    pub open spec fn deployed_scope_valid(evidence: DeploymentEvidence) -> bool {
        evidence.scope == DependencyScope::Known
            && evidence.protection != ProtectionStatus::Unknown
            && evidence.retention != RetentionStatus::Unknown
    }

    pub open spec fn deployed_difference_fits(check: CheckId, evidence: DeploymentEvidence) -> bool {
        i128::MIN <= evidence.volume.provisioned as int - rule_for_spec(check).threshold as int
            && evidence.volume.provisioned as int - rule_for_spec(check).threshold as int <= i128::MAX
    }
    pub open spec fn deployed_qualifying(
        check: CheckId,
        evidence: DeploymentEvidence,
        price: Option<ExcessPrice>,
    ) -> bool {
        deployed_fields_valid(check, evidence)
            && deployed_amounts_valid(evidence, price)
            && deployed_observation_valid(check, evidence)
            && evidence.kind == Some(rule_for_spec(check).eligible_kind)
            && evidence.config_source == Some(rule_for_spec(check).config_source)
            && evidence.metric_source == Some(rule_for_spec(check).metric_source)
            && evidence.unit == Some(rule_for_spec(check).unit)
            && deployed_scope_valid(evidence)
            && evidence.protection == ProtectionStatus::Unprotected
            && evidence.retention == RetentionStatus::None
            && evidence.volume.provisioned > rule_for_spec(check).threshold
            && deployed_difference_fits(check, evidence)
            && match evidence.volume.max_observed {
                Some(observed) => observed <= rule_for_spec(check).threshold,
                None => false,
            }
    }

    pub open spec fn deployed_excluded(check: CheckId, evidence: DeploymentEvidence) -> bool {
        deployed_fields_valid(check, evidence)
            && deployed_amounts_valid(evidence, None)
            && deployed_observation_valid(check, evidence)
            && evidence.kind == Some(rule_for_spec(check).eligible_kind)
            && evidence.config_source == Some(rule_for_spec(check).config_source)
            && evidence.metric_source == Some(rule_for_spec(check).metric_source)
            && evidence.unit == Some(rule_for_spec(check).unit)
            && evidence.scope == DependencyScope::Known
            && evidence.protection != ProtectionStatus::Unknown
            && evidence.retention != RetentionStatus::Unknown
            && (evidence.protection == ProtectionStatus::Protected
                || evidence.retention == RetentionStatus::Retained)
    }

    pub open spec fn deployed_ready(
        check: CheckId,
        evidence: DeploymentEvidence,
        price: Option<ExcessPrice>,
    ) -> bool {
        deployed_fields_valid(check, evidence)
            && evidence.kind == Some(rule_for_spec(check).eligible_kind)
            && evidence.config_source == Some(rule_for_spec(check).config_source)
            && evidence.metric_source == Some(rule_for_spec(check).metric_source)
            && evidence.unit == Some(rule_for_spec(check).unit)
            && deployed_amounts_valid(evidence, price)
            && deployed_observation_valid(check, evidence)
            && deployed_scope_valid(evidence)
            && evidence.protection == ProtectionStatus::Unprotected
            && evidence.retention == RetentionStatus::None
    }
    pub open spec fn deployed_qualifies(check: CheckId, evidence: DeploymentEvidence) -> bool {
        deployed_fields_valid(check, evidence)
            && evidence.volume.provisioned > rule_for_spec(check).threshold
            && match evidence.volume.max_observed {
                Some(observed) => observed <= rule_for_spec(check).threshold,
                None => false,
            }
    }

    pub open spec fn deployed_active_counterexample(check: CheckId, evidence: DeploymentEvidence) -> bool {
        evidence.volume.max_observed.is_some()
            && match evidence.volume.max_observed {
                Some(observed) => observed > rule_for_spec(check).threshold,
                None => false,
            }
    }
    pub open spec fn deployed_invalid(
        check: CheckId,
        evidence: DeploymentEvidence,
        price: Option<ExcessPrice>,
    ) -> bool {
        !deployed_fields_valid(check, evidence)
            || !deployed_amounts_valid(evidence, price)
            || !deployed_observation_valid(check, evidence)
            || evidence.kind != Some(rule_for_spec(check).eligible_kind)
            || evidence.config_source != Some(rule_for_spec(check).config_source)
            || evidence.metric_source != Some(rule_for_spec(check).metric_source)
            || evidence.unit != Some(rule_for_spec(check).unit)
            || evidence.scope == DependencyScope::Unknown
            || evidence.protection == ProtectionStatus::Unknown
            || evidence.retention == RetentionStatus::Unknown
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Assessment::Priced { excess, monthly_micros } =>
            deployed_qualifying(check, evidence, price)
            && excess == evidence.volume.provisioned - rule_for_spec(check).threshold
            && match price {
                Some(p) => p.priced_quantity == excess && p.monthly_micros == monthly_micros,
                None => false,
            },
        Assessment::Unpriced { excess, reason } =>
            deployed_qualifying(check, evidence, price)
            && excess == evidence.volume.provisioned - rule_for_spec(check).threshold
            && match price {
                Some(p) => p.priced_quantity != excess && reason == Unpriced::QuantityMismatch,
                None => reason == Unpriced::NoProvenRate,
            },
        Assessment::BelowThreshold | Assessment::Excluded(_) | Assessment::NotAssessed(_) => true,
    }
    && ((deployed_invalid(check, evidence, price) || deployed_excluded(check, evidence)) ==>
        match result {
            Assessment::NotAssessed(_) | Assessment::Excluded(_) => true,
            _ => false,
        })
    && (deployed_invalid(check, evidence, price) ==>
        match result {
            Assessment::NotAssessed(_) => true,
            _ => false,
        })
    && (deployed_ready(check, evidence, price)
        && deployed_active_counterexample(check, evidence) ==>
        result == Assessment::BelowThreshold)
    && (deployed_ready(check, evidence, price)
        && !deployed_excluded(check, evidence)
        && evidence.volume.provisioned <= rule_for_spec(check).threshold ==>
        result == Assessment::BelowThreshold)
    && (deployed_ready(check, evidence, price)
        && !deployed_excluded(check, evidence)
        && evidence.volume.provisioned > rule_for_spec(check).threshold
        && match evidence.volume.max_observed {
            Some(observed) => observed > rule_for_spec(check).threshold,
            None => false,
        } ==>
        result == Assessment::BelowThreshold)
    && (result == Assessment::Excluded(Exclusion::Protection) ==>
        evidence.protection == ProtectionStatus::Protected)
    && (result == Assessment::Excluded(Exclusion::Retention) ==>
        evidence.retention == RetentionStatus::Retained
            && evidence.protection == ProtectionStatus::Unprotected)
    && (deployed_qualifying(check, evidence, price) ==>
        match price {
            None => match result {
                Assessment::Unpriced { excess, reason } =>
                    excess as int == evidence.volume.provisioned as int - rule_for_spec(check).threshold as int
                    && reason == Unpriced::NoProvenRate,
                _ => false,
            },
            Some(p) => if p.priced_quantity as int == evidence.volume.provisioned as int - rule_for_spec(check).threshold as int {
                match result {
                    Assessment::Priced { excess, monthly_micros } =>
                        excess == p.priced_quantity && monthly_micros == p.monthly_micros,
                    _ => false,
                }
            } else {
                match result {
                    Assessment::Unpriced { excess, reason } =>
                        excess as int == evidence.volume.provisioned as int - rule_for_spec(check).threshold as int
                        && reason == Unpriced::QuantityMismatch,
                    _ => false,
                }
            },
        })
))]
pub fn assess(
    check: CheckId,
    evidence: DeploymentEvidence,
    price: Option<ExcessPrice>,
) -> Assessment {
    let rule = rule_for(check);
    #[cfg(inventory_verus)]
    proof! {
        reveal(rule_for_spec);
        reveal(throughput_rule_spec);
        reveal(iops_rule_spec);
        assert(rule == rule_for_spec(check));
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(rule_for_spec);
        reveal(throughput_rule_spec);
        reveal(iops_rule_spec);
        reveal(deployed_fields_valid);
        reveal(deployed_difference_fits);
        reveal(deployed_amounts_valid);
        reveal(deployed_observation_valid);
        reveal(deployed_scope_valid);
        reveal(deployed_excluded);
        reveal(deployed_qualifying);
        reveal(deployed_invalid);
        reveal(deployed_ready);
        assert(rule == rule_for_spec(check));
    }
    let vol = evidence.volume;
    let kind = match evidence.kind {
        Some(kind) => kind,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    let config_source = match evidence.config_source {
        Some(source) => source,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    let metric_source = match evidence.metric_source {
        Some(source) => source,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    let unit = match evidence.unit {
        Some(unit) => unit,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingRequiredField),
    };
    match (kind, rule.eligible_kind) {
        (VolumeKind::Gp3, VolumeKind::Gp3) | (VolumeKind::Other, VolumeKind::Other) => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(rule_for_spec);
                assert(rule == rule_for_spec(check));
                assert(evidence.kind == Some(kind));
                match rule_for_spec(check).eligible_kind {
                    VolumeKind::Gp3 => assert(evidence.kind == Some(VolumeKind::Gp3)),
                    VolumeKind::Other => assert(evidence.kind == Some(VolumeKind::Other)),
                }
            }
        }
        (VolumeKind::Gp3, VolumeKind::Other) | (VolumeKind::Other, VolumeKind::Gp3) => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(rule_for_spec);
                assert(rule == rule_for_spec(check));
                assert(evidence.kind == Some(kind));
                match rule_for_spec(check).eligible_kind {
                    VolumeKind::Gp3 => assert(evidence.kind != Some(VolumeKind::Gp3)),
                    VolumeKind::Other => assert(evidence.kind != Some(VolumeKind::Other)),
                }
            }
            return Assessment::NotAssessed(NotAssessedReason::IneligibleKind);
        }
    }
    match (config_source, rule.config_source) {
        (AwsSource::Config, AwsSource::Config)
        | (AwsSource::CloudWatch, AwsSource::CloudWatch)
        | (AwsSource::Other, AwsSource::Other) => {}
        _ => return Assessment::NotAssessed(NotAssessedReason::MissingAwsSource),
    }
    match (metric_source, rule.metric_source) {
        (AwsSource::Config, AwsSource::Config)
        | (AwsSource::CloudWatch, AwsSource::CloudWatch)
        | (AwsSource::Other, AwsSource::Other) => {}
        _ => return Assessment::NotAssessed(NotAssessedReason::MissingAwsSource),
    }
    match (unit, rule.unit) {
        (EvidenceUnit::ThroughputMibs, EvidenceUnit::ThroughputMibs)
        | (EvidenceUnit::Iops, EvidenceUnit::Iops)
        | (EvidenceUnit::Other, EvidenceUnit::Other) => {}
        _ => return Assessment::NotAssessed(NotAssessedReason::UnitMismatch),
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(rule_for_spec);
        assert(rule == rule_for_spec(check));
        assert(evidence.kind == Some(kind));
        assert(evidence.config_source == Some(config_source));
        assert(evidence.metric_source == Some(metric_source));
        assert(evidence.unit == Some(unit));
    }
    if vol.provisioned < 0
        || match vol.max_observed {
            Some(observed) => !quantities_valid_values(observed, vol.provisioned),
            None => false,
        }
    {
        return Assessment::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if match price {
        Some(p) => p.priced_quantity < 0 || p.monthly_micros < 0,
        None => false,
    } {
        return Assessment::NotAssessed(NotAssessedReason::InvalidRate);
    }
    if vol.max_observed.is_none() {
        return Assessment::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if match vol.lookback_days {
        Some(days) => days < rule.lookback_days,
        None => true,
    } {
        return Assessment::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    match evidence.scope {
        DependencyScope::Unknown => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(deployed_invalid);
                assert(evidence.scope == DependencyScope::Unknown);
                assert(deployed_invalid(check, evidence, price));
            }
            return Assessment::NotAssessed(NotAssessedReason::UnknownDependencyScope);
        }
        DependencyScope::Known => {}
    }
    match evidence.protection {
        ProtectionStatus::Unknown => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(deployed_invalid);
                assert(evidence.protection == ProtectionStatus::Unknown);
                assert(deployed_invalid(check, evidence, price));
            }
            return Assessment::NotAssessed(NotAssessedReason::UnknownProtection);
        }
        ProtectionStatus::Protected => {
            match evidence.retention {
                RetentionStatus::Unknown => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(deployed_invalid);
                        assert(evidence.retention == RetentionStatus::Unknown);
                        assert(deployed_invalid(check, evidence, price));
                    }
                    return Assessment::NotAssessed(NotAssessedReason::UnknownRetention);
                }
                RetentionStatus::None | RetentionStatus::Retained => {}
            }
            #[cfg(inventory_verus)]
            proof! {
                reveal(rule_for_spec);
                reveal(deployed_ready);
                reveal(deployed_fields_valid);
                reveal(deployed_amounts_valid);
                reveal(deployed_observation_valid);
                reveal(deployed_scope_valid);
                assert(rule == rule_for_spec(check));
                assert(evidence.protection == ProtectionStatus::Protected);
                assert(evidence.kind == Some(kind));
                assert(evidence.config_source == Some(config_source));
                assert(evidence.metric_source == Some(metric_source));
                assert(evidence.unit == Some(unit));
                assert(kind == rule_for_spec(check).eligible_kind);
                assert(config_source == rule_for_spec(check).config_source);
                assert(metric_source == rule_for_spec(check).metric_source);
                assert(unit == rule_for_spec(check).unit);
                assert(evidence.kind == Some(rule_for_spec(check).eligible_kind));
                assert(evidence.config_source == Some(rule_for_spec(check).config_source));
                assert(evidence.metric_source == Some(rule_for_spec(check).metric_source));
                assert(evidence.unit == Some(rule_for_spec(check).unit));
                assert(deployed_fields_valid(check, evidence));
                assert(deployed_amounts_valid(evidence, None));
                assert(deployed_observation_valid(check, evidence));
                assert(evidence.scope == DependencyScope::Known);
                assert(evidence.protection != ProtectionStatus::Unknown);
                assert(evidence.retention != RetentionStatus::Unknown);
                assert(deployed_scope_valid(evidence));
                reveal(deployed_excluded);
                assert(deployed_excluded(check, evidence));
            }
            return Assessment::Excluded(Exclusion::Protection);
        }
        ProtectionStatus::Unprotected => {}
    }
    match evidence.retention {
        RetentionStatus::Unknown => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(deployed_invalid);
                assert(evidence.retention == RetentionStatus::Unknown);
                assert(deployed_invalid(check, evidence, price));
            }
            return Assessment::NotAssessed(NotAssessedReason::UnknownRetention);
        }
        RetentionStatus::Retained => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(rule_for_spec);
                reveal(deployed_ready);
                reveal(deployed_excluded);
                reveal(deployed_fields_valid);
                reveal(deployed_amounts_valid);
                reveal(deployed_observation_valid);
                reveal(deployed_scope_valid);
                assert(rule == rule_for_spec(check));
                assert(evidence.retention == RetentionStatus::Retained);
                assert(evidence.kind == Some(kind));
                assert(evidence.config_source == Some(config_source));
                assert(evidence.metric_source == Some(metric_source));
                assert(evidence.unit == Some(unit));
                assert(deployed_fields_valid(check, evidence));
                assert(deployed_amounts_valid(evidence, None));
                assert(deployed_observation_valid(check, evidence));
                assert(evidence.scope == DependencyScope::Known);
                assert(evidence.protection != ProtectionStatus::Unknown);
                assert(deployed_scope_valid(evidence));
                assert(deployed_excluded(check, evidence));
            }
            return Assessment::Excluded(Exclusion::Retention);
        }
        RetentionStatus::None => {}
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.protection == ProtectionStatus::Unprotected);
        assert(evidence.retention == RetentionStatus::None);
        reveal(deployed_excluded);
        assert(!deployed_excluded(check, evidence));
    }
    let observed = match vol.max_observed {
        Some(observed) => observed,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingObservation),
    };
    let qualifies = qualifies_values(observed, vol.provisioned, rule.threshold);
    if !qualifies {
        return Assessment::BelowThreshold;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(qualifies);
        assert(observed <= rule.threshold);
        assert(vol.provisioned > rule.threshold);
    }
    let excess_option = checked_excess(vol.provisioned, rule.threshold);
    let Some(excess) = excess_option else {
        #[cfg(inventory_verus)]
        proof! {
            if deployed_qualifying(check, evidence, price) {
                reveal(deployed_qualifying);
                reveal(deployed_difference_fits);
                assert(deployed_difference_fits(check, evidence));
                assert(i128::MIN as int <= vol.provisioned as int - rule.threshold as int);
                assert(vol.provisioned as int - rule.threshold as int <= i128::MAX as int);
                assert(excess_option.is_some());
                assert(false);
            }
        }
        return Assessment::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    match price {
        Some(price) if price.priced_quantity == excess => Assessment::Priced {
            excess,
            monthly_micros: price.monthly_micros,
        },
        Some(_) => Assessment::Unpriced {
            excess,
            reason: Unpriced::QuantityMismatch,
        },
        None => Assessment::Unpriced {
            excess,
            reason: Unpriced::NoProvenRate,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match assessment {
        Assessment::Priced { monthly_micros, .. } =>
            result == if monthly_micros >= 0 { Some(monthly_micros) } else { None },
        Assessment::Unpriced { .. } | Assessment::BelowThreshold |
        Assessment::Excluded(_) | Assessment::NotAssessed(_) => result.is_none(),
    },
))]
pub fn published_micros(assessment: Assessment) -> Option<i128> {
    match assessment {
        Assessment::Priced { monthly_micros, .. } if monthly_micros >= 0 => Some(monthly_micros),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gp3_vol(provisioned: i128, max_observed: Option<i128>) -> VolumeEvidence {
        VolumeEvidence {
            provisioned,
            max_observed,
            lookback_days: Some(30),
        }
    }

    fn gp3_vol_lookback(
        provisioned: i128,
        max_observed: Option<i128>,
        lookback_days: u16,
    ) -> VolumeEvidence {
        VolumeEvidence {
            provisioned,
            max_observed,
            lookback_days: Some(lookback_days),
        }
    }

    fn rate(micros: i128) -> Option<ExcessRate> {
        Some(ExcessRate {
            micros_per_unit_month: micros,
            priced_quantity: 0,
        })
    }

    #[test]
    fn excess_throughput_is_priced_on_proven_quantity() {
        let r = Some(ExcessRate {
            micros_per_unit_month: 7,
            priced_quantity: 375,
        });
        let c = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), r);
        assert_eq!(
            c,
            Classification::Priced {
                excess: 375,
                monthly_micros: 2625
            }
        );
    }

    #[test]
    fn excess_iops_is_priced_on_proven_quantity() {
        let r = Some(ExcessRate {
            micros_per_unit_month: 4,
            priced_quantity: 2000,
        });
        let c = classify(CheckId::ExcessIops, gp3_vol(5000, Some(2900)), r);
        assert_eq!(
            c,
            Classification::Priced {
                excess: 2000,
                monthly_micros: 8000
            }
        );
    }

    #[test]
    fn a_volume_matches_only_its_qualifying_dimension() {
        let vol = VolumeEvidence {
            provisioned: 500,
            max_observed: Some(120),
            lookback_days: Some(30),
        };
        let throughput = classify(CheckId::ExcessThroughput, vol, None);
        assert!(matches!(
            throughput,
            Classification::Unpriced { excess: 375, .. }
        ));
        let iops_vol = VolumeEvidence {
            provisioned: 5000,
            max_observed: Some(3500),
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessIops, iops_vol, None),
            Classification::BelowThreshold
        );
        let _ = rate(1);
    }

    #[test]
    fn unpriced_when_no_rate_resolved() {
        let c = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), None);
        assert_eq!(
            c,
            Classification::Unpriced {
                excess: 375,
                reason: Unpriced::NoProvenRate
            }
        );
    }

    #[test]
    fn quantity_mismatch_is_explicit_unpriced_not_priced() {
        let r = Some(ExcessRate {
            micros_per_unit_month: 7,
            priced_quantity: 374,
        });
        let c = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), r);
        assert_eq!(
            c,
            Classification::Unpriced {
                excess: 375,
                reason: Unpriced::QuantityMismatch
            }
        );
    }

    #[test]
    fn provisioned_at_baseline_does_not_flag() {
        assert_eq!(
            classify(CheckId::ExcessThroughput, gp3_vol(125, Some(120)), None),
            Classification::BelowThreshold
        );
    }

    #[test]
    fn provisioned_one_above_flags() {
        let c = classify(CheckId::ExcessThroughput, gp3_vol(126, Some(120)), None);
        assert!(matches!(c, Classification::Unpriced { excess: 1, .. }));
    }

    #[test]
    fn observed_at_baseline_still_flags() {
        let c = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(125)), None);
        assert!(matches!(c, Classification::Unpriced { excess: 375, .. }));
    }

    #[test]
    fn observed_one_above_baseline_disqualifies() {
        assert_eq!(
            classify(CheckId::ExcessThroughput, gp3_vol(500, Some(126)), None),
            Classification::BelowThreshold
        );
        assert_eq!(
            classify(CheckId::ExcessIops, gp3_vol(5000, Some(3001)), None),
            Classification::BelowThreshold
        );
    }

    #[test]
    fn iops_threshold_boundary_both_sides() {
        assert_eq!(
            classify(CheckId::ExcessIops, gp3_vol(3000, Some(2000)), None),
            Classification::BelowThreshold
        );
        let c = classify(CheckId::ExcessIops, gp3_vol(3001, Some(2000)), None);
        assert!(matches!(c, Classification::Unpriced { excess: 1, .. }));
    }

    #[test]
    fn missing_observation_is_not_assessed() {
        assert_eq!(
            classify(CheckId::ExcessThroughput, gp3_vol(500, None), None),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    #[test]
    fn short_lookback_is_not_assessed() {
        assert_eq!(
            classify(
                CheckId::ExcessThroughput,
                gp3_vol_lookback(500, Some(120), 29),
                None
            ),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
    }

    #[test]
    fn missing_lookback_is_insufficient() {
        let vol = VolumeEvidence {
            provisioned: 500,
            max_observed: Some(120),
            lookback_days: None,
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, vol, None),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
    }

    #[test]
    fn negative_quantities_are_invalid_not_assessed() {
        let neg_provisioned = VolumeEvidence {
            provisioned: -1,
            max_observed: Some(120),
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, neg_provisioned, None),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let neg_observed = VolumeEvidence {
            provisioned: 500,
            max_observed: Some(-1),
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, neg_observed, None),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_not_assessed() {
        let r = Some(ExcessRate {
            micros_per_unit_month: -7,
            priced_quantity: 375,
        });
        assert_eq!(
            classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), r),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn rate_product_overflow_is_explicit_unpriced() {
        let r = Some(ExcessRate {
            micros_per_unit_month: i128::MAX,
            priced_quantity: 2,
        });
        let c = classify(CheckId::ExcessIops, gp3_vol(3002, Some(2000)), r);
        assert_eq!(
            c,
            Classification::Unpriced {
                excess: 2,
                reason: Unpriced::ArithmeticOverflow
            }
        );
    }

    #[test]
    fn rule_table_ids_are_stable() {
        assert_eq!(
            CheckId::ExcessThroughput.as_str(),
            "webs03.excess_gp3_throughput"
        );
        assert_eq!(CheckId::ExcessIops.as_str(), "webs03.excess_gp3_iops");
        assert_eq!(RULES.len(), 2);
        assert!(matches!(RULES.first(), Some(rule) if rule.id() == "webs03.excess_gp3_throughput"));
        assert!(matches!(RULES.get(1), Some(rule) if rule.id() == "webs03.excess_gp3_iops"));
        assert_eq!(Rule::THROUGHPUT.threshold, 125);
        assert_eq!(Rule::IOPS.threshold, 3000);
        assert_eq!(Rule::THROUGHPUT.lookback_days, 30);
        assert_eq!(Rule::IOPS.lookback_days, 30);
        assert_eq!(Rule::THROUGHPUT.eligible_kind, VolumeKind::Gp3);
        assert_eq!(Rule::THROUGHPUT.config_source, AwsSource::Config);
        assert_eq!(Rule::THROUGHPUT.metric_source, AwsSource::CloudWatch);
        assert_eq!(Rule::THROUGHPUT.unit, EvidenceUnit::ThroughputMibs);
        assert_eq!(Rule::IOPS.unit, EvidenceUnit::Iops);
        assert!(Rule::THROUGHPUT.honor_protection && Rule::THROUGHPUT.honor_retention);
        assert!(Rule::IOPS.honor_protection && Rule::IOPS.honor_retention);
    }

    #[test]
    fn baseline_defaults_match_aws_published_inclusions() {
        assert_eq!(Gp3Baseline::aws_default().included_throughput_mibs, 125);
        assert_eq!(Gp3Baseline::aws_default().included_iops, 3000);
    }

    #[test]
    fn adverse_after_success_yields_no_stale_claim() {
        let r = Some(ExcessRate {
            micros_per_unit_month: 7,
            priced_quantity: 375,
        });
        let accepted = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), r);
        assert!(matches!(accepted, Classification::Priced { .. }));
        let lost = VolumeEvidence {
            provisioned: 500,
            max_observed: None,
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, lost, r),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let active = VolumeEvidence {
            provisioned: 500,
            max_observed: Some(126),
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, active, r),
            Classification::BelowThreshold
        );
    }

    fn deployed_evidence(volume: VolumeEvidence, check: CheckId) -> DeploymentEvidence {
        DeploymentEvidence {
            volume,
            kind: Some(VolumeKind::Gp3),
            config_source: Some(AwsSource::Config),
            metric_source: Some(AwsSource::CloudWatch),
            unit: Some(rule_for(check).unit),
            scope: DependencyScope::Known,
            protection: ProtectionStatus::Unprotected,
            retention: RetentionStatus::None,
        }
    }

    #[test]
    fn deployed_throughput_and_iops_isolate_their_own_ids_and_prices() {
        let throughput = assess(
            CheckId::ExcessThroughput,
            deployed_evidence(gp3_vol(500, Some(120)), CheckId::ExcessThroughput),
            Some(ExcessPrice {
                priced_quantity: 375,
                monthly_micros: 2625,
            }),
        );
        let iops = assess(
            CheckId::ExcessIops,
            deployed_evidence(gp3_vol(5000, Some(2900)), CheckId::ExcessIops),
            Some(ExcessPrice {
                priced_quantity: 2000,
                monthly_micros: 8000,
            }),
        );
        assert_eq!(
            throughput,
            Assessment::Priced {
                excess: 375,
                monthly_micros: 2625
            }
        );
        assert_eq!(
            iops,
            Assessment::Priced {
                excess: 2000,
                monthly_micros: 8000
            }
        );
        assert_eq!(published_micros(throughput), Some(2625));
        assert_eq!(published_micros(iops), Some(8000));
    }

    #[test]
    fn deployed_required_fields_scope_and_exclusions_never_publish_savings() {
        let check = CheckId::ExcessThroughput;
        let base = deployed_evidence(gp3_vol(500, Some(120)), check);
        let price = Some(ExcessPrice {
            priced_quantity: 375,
            monthly_micros: 2625,
        });
        let missing_kind = DeploymentEvidence { kind: None, ..base };
        let wrong_kind = DeploymentEvidence {
            kind: Some(VolumeKind::Other),
            ..base
        };
        let missing_config = DeploymentEvidence {
            config_source: None,
            ..base
        };
        let wrong_config = DeploymentEvidence {
            config_source: Some(AwsSource::Other),
            ..base
        };
        let missing_metric = DeploymentEvidence {
            metric_source: None,
            ..base
        };
        let wrong_metric = DeploymentEvidence {
            metric_source: Some(AwsSource::Other),
            ..base
        };
        let missing_unit = DeploymentEvidence { unit: None, ..base };
        let wrong_unit = DeploymentEvidence {
            unit: Some(EvidenceUnit::Other),
            ..base
        };
        let missing_interval = DeploymentEvidence {
            volume: VolumeEvidence {
                lookback_days: None,
                ..base.volume
            },
            ..base
        };
        let short_interval = DeploymentEvidence {
            volume: VolumeEvidence {
                lookback_days: Some(29),
                ..base.volume
            },
            ..base
        };
        let unknown_scope = DeploymentEvidence {
            scope: DependencyScope::Unknown,
            ..base
        };
        let unknown_protection = DeploymentEvidence {
            protection: ProtectionStatus::Unknown,
            ..base
        };
        let unknown_retention = DeploymentEvidence {
            retention: RetentionStatus::Unknown,
            ..base
        };
        let protected = DeploymentEvidence {
            protection: ProtectionStatus::Protected,
            ..base
        };
        let retained = DeploymentEvidence {
            retention: RetentionStatus::Retained,
            ..base
        };

        for (evidence, expected) in [
            (missing_kind, NotAssessedReason::MissingRequiredField),
            (wrong_kind, NotAssessedReason::IneligibleKind),
            (missing_config, NotAssessedReason::MissingRequiredField),
            (wrong_config, NotAssessedReason::MissingAwsSource),
            (missing_metric, NotAssessedReason::MissingRequiredField),
            (wrong_metric, NotAssessedReason::MissingAwsSource),
            (missing_unit, NotAssessedReason::MissingRequiredField),
            (wrong_unit, NotAssessedReason::UnitMismatch),
            (missing_interval, NotAssessedReason::InsufficientLookback),
            (short_interval, NotAssessedReason::InsufficientLookback),
            (unknown_scope, NotAssessedReason::UnknownDependencyScope),
            (unknown_protection, NotAssessedReason::UnknownProtection),
            (unknown_retention, NotAssessedReason::UnknownRetention),
        ] {
            let result = assess(check, evidence, price);
            assert_eq!(result, Assessment::NotAssessed(expected));
            assert_eq!(published_micros(result), None);
        }
        for result in [
            assess(check, protected, price),
            assess(check, retained, price),
        ] {
            assert!(matches!(result, Assessment::Excluded(_)));
            assert_eq!(published_micros(result), None);
        }
    }

    #[test]
    fn deployed_thresholds_are_exact_for_both_ids() -> Result<(), Box<dyn std::error::Error>> {
        for (check, threshold, observed_below) in [
            (CheckId::ExcessThroughput, 125, 120),
            (CheckId::ExcessIops, 3000, 2900),
        ] {
            let at_provisioned = deployed_evidence(gp3_vol(threshold, Some(observed_below)), check);
            assert_eq!(
                assess(check, at_provisioned, None),
                Assessment::BelowThreshold
            );

            let above_threshold = threshold
                .checked_add(1)
                .ok_or_else(|| std::io::Error::other("test threshold overflow"))?;
            let above_provisioned =
                deployed_evidence(gp3_vol(above_threshold, Some(observed_below)), check);
            let one = assess(
                check,
                above_provisioned,
                Some(ExcessPrice {
                    priced_quantity: 1,
                    monthly_micros: 9,
                }),
            );
            assert_eq!(
                one,
                Assessment::Priced {
                    excess: 1,
                    monthly_micros: 9
                }
            );
            assert_eq!(published_micros(one), Some(9));

            let ten_above_threshold = threshold
                .checked_add(10)
                .ok_or_else(|| std::io::Error::other("test threshold overflow"))?;
            let at_observed =
                deployed_evidence(gp3_vol(ten_above_threshold, Some(threshold)), check);
            let ten = assess(
                check,
                at_observed,
                Some(ExcessPrice {
                    priced_quantity: 10,
                    monthly_micros: 90,
                }),
            );
            assert_eq!(
                ten,
                Assessment::Priced {
                    excess: 10,
                    monthly_micros: 90
                }
            );

            let above_observed_threshold = threshold
                .checked_add(1)
                .ok_or_else(|| std::io::Error::other("test threshold overflow"))?;
            let above_observed = deployed_evidence(
                gp3_vol(ten_above_threshold, Some(above_observed_threshold)),
                check,
            );
            let active = assess(
                check,
                above_observed,
                Some(ExcessPrice {
                    priced_quantity: 10,
                    monthly_micros: 90,
                }),
            );
            assert_eq!(active, Assessment::BelowThreshold);
            assert_eq!(published_micros(active), None);
        }
        Ok(())
    }

    #[test]
    fn deployed_active_counterexample_and_price_mismatch_are_not_priced() {
        let active = deployed_evidence(gp3_vol(500, Some(126)), CheckId::ExcessThroughput);
        assert_eq!(
            assess(CheckId::ExcessThroughput, active, None),
            Assessment::BelowThreshold
        );
        let valid = deployed_evidence(gp3_vol(500, Some(120)), CheckId::ExcessThroughput);
        let mismatch = assess(
            CheckId::ExcessThroughput,
            valid,
            Some(ExcessPrice {
                priced_quantity: 374,
                monthly_micros: 2625,
            }),
        );
        assert_eq!(
            mismatch,
            Assessment::Unpriced {
                excess: 375,
                reason: Unpriced::QuantityMismatch
            }
        );
        assert_eq!(published_micros(mismatch), None);
    }

    #[test]
    fn negative_manual_price_never_publishes() {
        assert_eq!(
            published_micros(Assessment::Priced {
                excess: 1,
                monthly_micros: -1
            }),
            None,
        );
    }

    #[test]
    fn duplicate_evidence_is_idempotent() {
        let vol = gp3_vol(5000, Some(2900));
        let deployed = deployed_evidence(vol, CheckId::ExcessIops);
        assert_eq!(
            assess(CheckId::ExcessIops, deployed, None),
            assess(CheckId::ExcessIops, deployed, None)
        );
        let a = classify(CheckId::ExcessIops, vol, None);
        let b = classify(CheckId::ExcessIops, vol, None);
        assert_eq!(a, b);
        assert!(matches!(a, Classification::Unpriced { excess: 2000, .. }));
    }
}

#[cfg(kani)]
mod kani_proofs;
