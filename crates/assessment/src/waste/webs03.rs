//! webs03 — table-driven EBS gp3 excess throughput and excess IOPS assessment.
//!
//! The production boundary is [`assess`] followed by the native bound storage
//! consumer. It requires an eligible gp3 kind, AWS Config
//! and CloudWatch sources, the dimension's unit, a complete observation
//! interval and a known dependency scope before it can match. Protection and
//! retention exclude cleanup guidance. Pricing is a total for the exact excess
//! quantity, so tiered AWS prices are never flattened into a synthetic rate.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
mod deployment;
#[cfg(not(inventory_verus))]
pub use deployment::*;
#[cfg(inventory_verus)]
#[path = "webs03/verus_proofs.rs"]
mod verus_proofs;

/// Stable check IDs — one per gp3 performance dimension.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessThroughput,
    ExcessIops,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::ExcessThroughput => "webs03.excess_gp3_throughput",
        CheckId::ExcessIops => "webs03.excess_gp3_iops",
    },
))]
pub const fn check_id_str(check: CheckId) -> &'static str {
    match check {
        CheckId::ExcessThroughput => "webs03.excess_gp3_throughput",
        CheckId::ExcessIops => "webs03.excess_gp3_iops",
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        check_id_str(*self)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    Gp3,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    Config,
    CloudWatch,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceUnit {
    ThroughputMibs,
    Iops,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Known,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionStatus {
    Unprotected,
    Protected,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionStatus {
    None,
    Retained,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReduceThroughput,
    ReduceIops,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gp3Baseline {
    pub included_throughput_mibs: i128,
    pub included_iops: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.included_throughput_mibs == 125 && result.included_iops == 3000,
))]
pub const fn baseline_default() -> Gp3Baseline {
    Gp3Baseline {
        included_throughput_mibs: 125,
        included_iops: 3000,
    }
}

#[cfg(not(inventory_verus))]
impl Gp3Baseline {
    pub const fn aws_default() -> Self {
        baseline_default()
    }
}

/// Complete policy metadata for one stable ID. Both exclusion flags are
/// explicit table entries rather than implicit caller behavior.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub check: CheckId,
    pub threshold: i128,
    pub lookback_days: u16,
    pub eligible_kind: VolumeKind,
    pub config_source: AwsSource,
    pub metric_source: AwsSource,
    pub unit: EvidenceUnit,
    pub honor_protection: bool,
    pub honor_retention: bool,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::ExcessThroughput
        && result.eligible_kind == VolumeKind::Gp3
        && result.config_source == AwsSource::Config
        && result.metric_source == AwsSource::CloudWatch
        && result.unit == EvidenceUnit::ThroughputMibs
        && result.threshold == 125
        && result.lookback_days == 30
        && result.remediation == Remediation::ReduceThroughput
        && result.honor_protection
        && result.honor_retention,
))]
pub const fn throughput_rule() -> Rule {
    Rule {
        check: CheckId::ExcessThroughput,
        threshold: 125,
        lookback_days: 30,
        eligible_kind: VolumeKind::Gp3,
        config_source: AwsSource::Config,
        metric_source: AwsSource::CloudWatch,
        unit: EvidenceUnit::ThroughputMibs,
        honor_protection: true,
        honor_retention: true,
        remediation: Remediation::ReduceThroughput,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == CheckId::ExcessIops
        && result.eligible_kind == VolumeKind::Gp3
        && result.config_source == AwsSource::Config
        && result.metric_source == AwsSource::CloudWatch
        && result.unit == EvidenceUnit::Iops
        && result.threshold == 3000
        && result.lookback_days == 30
        && result.remediation == Remediation::ReduceIops
        && result.honor_protection
        && result.honor_retention,
))]
pub const fn iops_rule() -> Rule {
    Rule {
        check: CheckId::ExcessIops,
        threshold: 3000,
        lookback_days: 30,
        eligible_kind: VolumeKind::Gp3,
        config_source: AwsSource::Config,
        metric_source: AwsSource::CloudWatch,
        unit: EvidenceUnit::Iops,
        honor_protection: true,
        honor_retention: true,
        remediation: Remediation::ReduceIops,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::ExcessThroughput => throughput_rule(),
        CheckId::ExcessIops => iops_rule(),
    },
))]
pub const fn rule_for(check: CheckId) -> Rule {
    match check {
        CheckId::ExcessThroughput => throughput_rule(),
        CheckId::ExcessIops => iops_rule(),
    }
}

#[cfg(not(inventory_verus))]
impl Rule {
    pub const THROUGHPUT: Rule = throughput_rule();
    pub const IOPS: Rule = iops_rule();

    pub const fn id(&self) -> &'static str {
        self.check.as_str()
    }

    pub const fn remediation_guidance(&self) -> &'static str {
        match self.remediation {
            Remediation::ReduceThroughput => {
                "reduce gp3 provisioned throughput toward measured need after protection and retention review"
            }
            Remediation::ReduceIops => {
                "reduce gp3 provisioned IOPS toward measured need after protection and retention review"
            }
        }
    }
}

#[cfg(not(inventory_verus))]
pub const RULES: [Rule; 2] = [Rule::THROUGHPUT, Rule::IOPS];

/// Dimension quantities. Absent observations and intervals mean unknown.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeEvidence {
    pub provisioned: i128,
    pub max_observed: Option<i128>,
    pub lookback_days: Option<u16>,
}

/// Deployment evidence required at the production waste boundary.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeploymentEvidence {
    pub volume: VolumeEvidence,
    pub kind: Option<VolumeKind>,
    pub config_source: Option<AwsSource>,
    pub metric_source: Option<AwsSource>,
    pub unit: Option<EvidenceUnit>,
    pub scope: DependencyScope,
    pub protection: ProtectionStatus,
    pub retention: RetentionStatus,
}

/// Legacy per-unit rate used only by the original dimension-level controls.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcessRate {
    pub micros_per_unit_month: i128,
    pub priced_quantity: i128,
}

/// A proven total for the exact excess. This is the production pricing join
/// and supports tiered components without inventing a per-unit rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcessPrice {
    pub priced_quantity: i128,
    pub monthly_micros: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRequiredField,
    IneligibleKind,
    MissingAwsSource,
    UnitMismatch,
    UnknownDependencyScope,
    UnknownProtection,
    UnknownRetention,
    MissingObservation,
    InsufficientLookback,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    NoProvenRate,
    QuantityMismatch,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

/// Original dimension-level outcome, retained for the existing controls.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { excess: i128, monthly_micros: i128 },
    Unpriced { excess: i128, reason: Unpriced },
    BelowThreshold,
    NotAssessed(NotAssessedReason),
}

/// Outcome at the deployed production boundary.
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
fn quantities_valid(vol: VolumeEvidence) -> bool {
    vol.provisioned >= 0 && vol.max_observed.is_none_or(|observed| observed >= 0)
}

#[cfg(not(inventory_verus))]
pub fn qualifies(vol: VolumeEvidence, threshold: i128) -> bool {
    vol.provisioned > threshold
        && match vol.max_observed {
            Some(observed) => observed <= threshold,
            None => false,
        }
}

#[cfg(not(inventory_verus))]
pub fn excess_of(vol: VolumeEvidence, threshold: i128) -> i128 {
    vol.provisioned.checked_sub(threshold).unwrap_or(0)
}

/// Original dimension-only helper. Deployed callers must use [`assess`].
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
    let excess = match vol.provisioned.checked_sub(rule.threshold) {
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
        evidence.kind == Some(rule_for(check).eligible_kind)
            && evidence.config_source == Some(rule_for(check).config_source)
            && evidence.metric_source == Some(rule_for(check).metric_source)
            && evidence.unit == Some(rule_for(check).unit)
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
                Some(days) => days >= rule_for(check).lookback_days,
                None => false,
            }
    }

    pub open spec fn deployed_scope_valid(evidence: DeploymentEvidence) -> bool {
        evidence.scope == DependencyScope::Known
            && evidence.protection != ProtectionStatus::Unknown
            && evidence.retention != RetentionStatus::Unknown
    }

    pub open spec fn deployed_ready(
        check: CheckId,
        evidence: DeploymentEvidence,
        price: Option<ExcessPrice>,
    ) -> bool {
        deployed_fields_valid(check, evidence)
            && deployed_amounts_valid(evidence, price)
            && deployed_observation_valid(check, evidence)
            && deployed_scope_valid(evidence)
            && evidence.protection == ProtectionStatus::Unprotected
            && evidence.retention == RetentionStatus::None
    }

    pub open spec fn deployed_qualifies(check: CheckId, evidence: DeploymentEvidence) -> bool {
        evidence.volume.provisioned > rule_for(check).threshold
            && match evidence.volume.max_observed {
                Some(observed) => observed <= rule_for(check).threshold,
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
            || !deployed_scope_valid(evidence)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Assessment::Priced { excess, .. } | Assessment::Unpriced { excess, .. } =>
            excess > 0
            && evidence.volume.provisioned as int - rule_for(check).threshold as int == excess as int
            && evidence.kind == Some(rule_for(check).eligible_kind)
            && evidence.config_source == Some(rule_for(check).config_source)
            && evidence.metric_source == Some(rule_for(check).metric_source)
            && evidence.unit == Some(rule_for(check).unit)
            && match evidence.volume.max_observed {
                Some(observed) => 0 <= observed && observed <= rule_for(check).threshold,
                None => false,
            }
            && match evidence.volume.lookback_days {
                Some(days) => days >= rule_for(check).lookback_days,
                None => false,
            }
            && evidence.scope == DependencyScope::Known
            && evidence.protection == ProtectionStatus::Unprotected
            && evidence.retention == RetentionStatus::None
            && match price {
                Some(p) => 0 <= p.priced_quantity && 0 <= p.monthly_micros,
                None => true,
            },
        Assessment::BelowThreshold | Assessment::Excluded(_) | Assessment::NotAssessed(_) => true,
    }
    && match result {
        Assessment::Priced { excess, monthly_micros } =>
            monthly_micros >= 0
            && match price {
                Some(p) => p.priced_quantity == excess && p.monthly_micros == monthly_micros,
                None => false,
            },
        Assessment::Unpriced { excess, reason } => match price {
            Some(p) => p.priced_quantity != excess && reason == Unpriced::QuantityMismatch,
            None => reason == Unpriced::NoProvenRate,
        },
        Assessment::BelowThreshold | Assessment::Excluded(_) | Assessment::NotAssessed(_) => true,
    }
    && (
        evidence.kind != Some(rule_for(check).eligible_kind)
        || evidence.config_source != Some(rule_for(check).config_source)
        || evidence.metric_source != Some(rule_for(check).metric_source)
        || evidence.unit != Some(rule_for(check).unit)
        || evidence.volume.max_observed.is_none()
        || match evidence.volume.lookback_days {
            Some(days) => days < rule_for(check).lookback_days,
            None => true,
        }
        || evidence.scope == DependencyScope::Unknown
        || evidence.protection == ProtectionStatus::Unknown
        || evidence.retention == RetentionStatus::Unknown
        ==> match result {
            Assessment::NotAssessed(_) => true,
            _ => false,
        }
    )
    && (
        evidence.kind == Some(rule_for(check).eligible_kind)
        && evidence.config_source == Some(rule_for(check).config_source)
        && evidence.metric_source == Some(rule_for(check).metric_source)
        && evidence.unit == Some(rule_for(check).unit)
        && 0 <= evidence.volume.provisioned
        && match evidence.volume.max_observed {
            Some(observed) => observed > rule_for(check).threshold,
            None => false,
        }
        && match evidence.volume.lookback_days {
            Some(days) => days >= rule_for(check).lookback_days,
            None => false,
        }
        && evidence.scope == DependencyScope::Known
        && evidence.protection == ProtectionStatus::Unprotected
        && evidence.retention == RetentionStatus::None
        && match price {
            Some(p) => 0 <= p.priced_quantity && 0 <= p.monthly_micros,
            None => true,
        }
        ==> result == Assessment::BelowThreshold
    )
    && (deployed_invalid(check, evidence, price)
        ==> match result {
            Assessment::NotAssessed(_) => true,
            _ => false,
        })
    && (deployed_ready(check, evidence, price) && !deployed_qualifies(check, evidence)
        ==> result == Assessment::BelowThreshold)
    && (deployed_ready(check, evidence, price) && deployed_qualifies(check, evidence)
        ==> match price {
            None => match result {
                Assessment::Unpriced { excess, reason } =>
                    excess as int == evidence.volume.provisioned as int
                        - rule_for(check).threshold as int
                    && reason == Unpriced::NoProvenRate,
                _ => false,
            },
            Some(p) => if p.priced_quantity as int == evidence.volume.provisioned as int
                - rule_for(check).threshold as int
            {
                match result {
                    Assessment::Priced { excess, monthly_micros } =>
                        excess == p.priced_quantity && monthly_micros == p.monthly_micros,
                    _ => false,
                }
            } else {
                match result {
                    Assessment::Unpriced { excess, reason } =>
                        excess as int == evidence.volume.provisioned as int
                            - rule_for(check).threshold as int
                        && reason == Unpriced::QuantityMismatch,
                    _ => false,
                }
            },
        }),
))]
pub fn assess(
    check: CheckId,
    evidence: DeploymentEvidence,
    price: Option<ExcessPrice>,
) -> Assessment {
    let rule = rule_for(check);
    let vol = evidence.volume;
    if evidence.kind.is_none()
        || evidence.config_source.is_none()
        || evidence.metric_source.is_none()
        || evidence.unit.is_none()
    {
        return Assessment::NotAssessed(NotAssessedReason::MissingRequiredField);
    }
    if evidence.kind != Some(rule.eligible_kind) {
        return Assessment::NotAssessed(NotAssessedReason::IneligibleKind);
    }
    if evidence.config_source != Some(rule.config_source)
        || evidence.metric_source != Some(rule.metric_source)
    {
        return Assessment::NotAssessed(NotAssessedReason::MissingAwsSource);
    }
    if evidence.unit != Some(rule.unit) {
        return Assessment::NotAssessed(NotAssessedReason::UnitMismatch);
    }
    if vol.provisioned < 0
        || match vol.max_observed {
            Some(observed) => observed < 0,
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
    if evidence.scope == DependencyScope::Unknown {
        return Assessment::NotAssessed(NotAssessedReason::UnknownDependencyScope);
    }
    if evidence.protection == ProtectionStatus::Unknown {
        return Assessment::NotAssessed(NotAssessedReason::UnknownProtection);
    }
    if evidence.retention == RetentionStatus::Unknown {
        return Assessment::NotAssessed(NotAssessedReason::UnknownRetention);
    }
    if rule.honor_protection && evidence.protection == ProtectionStatus::Protected {
        return Assessment::Excluded(Exclusion::Protection);
    }
    if rule.honor_retention && evidence.retention == RetentionStatus::Retained {
        return Assessment::Excluded(Exclusion::Retention);
    }
    let observed = match vol.max_observed {
        Some(observed) => observed,
        None => return Assessment::NotAssessed(NotAssessedReason::MissingObservation),
    };
    if vol.provisioned <= rule.threshold || observed > rule.threshold {
        return Assessment::BelowThreshold;
    }
    let excess = match vol.provisioned.checked_sub(rule.threshold) {
        Some(excess) => excess,
        None => return Assessment::NotAssessed(NotAssessedReason::ArithmeticOverflow),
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

/// Only a priced, exact-quantity match has a savings amount. Every unknown,
/// exclusion, unpriced match and active counterexample returns `None`.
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
            priced_quantity: 0, // set per test to the computed excess
        })
    }

    // ---- happy path: each ID isolates its own dimension ----

    #[test]
    fn excess_throughput_is_priced_on_proven_quantity() {
        // 500 MiB/s provisioned, peak 120 <= 125. Excess 375 @ 7 micros => 2625.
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
        // 5000 IOPS provisioned, peak 2900 <= 3000. Excess 2000 @ 4 micros => 8000.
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
        // Peak throughput 120 <= 125 qualifies throughput; IOPS peak 3500 > 3000
        // disqualifies the IOPS check for the same volume. No cross-ID match.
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
        // Rate resolved but priced_quantity != computed excess.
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

    // ---- threshold exactness on both sides ----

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
        // Peak exactly at the baseline is at-or-below: qualifies.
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

    // ---- adverse gating: unknown is never zero or a claim ----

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

    // ---- table stability ----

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

    // ---- repeat accepted then adverse: no stale success ----

    #[test]
    fn adverse_after_success_yields_no_stale_claim() {
        let r = Some(ExcessRate {
            micros_per_unit_month: 7,
            priced_quantity: 375,
        });
        let accepted = classify(CheckId::ExcessThroughput, gp3_vol(500, Some(120)), r);
        assert!(matches!(accepted, Classification::Priced { .. }));
        // Immediately after: observation lost => unknown, no savings.
        let lost = VolumeEvidence {
            provisioned: 500,
            max_observed: None,
            lookback_days: Some(30),
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, lost, r),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        // Immediately after: activity returns => no match.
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

    // ---- idempotence: duplicate evidence yields one classification ----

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
