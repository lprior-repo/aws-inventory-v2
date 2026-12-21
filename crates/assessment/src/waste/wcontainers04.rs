//! wcontainers04 — Containers waste checks: EKS extended support premium and
//! idle Fargate profile hygiene.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: proven billed hours/vCPU-hours and resolved per-unit rates are
//! supplied as evidence. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone never produces a billing claim — the priced
//! component is the computed monthly premium or idle capacity cost itself.
//!
//! Each check ID is isolated: an EKS cluster only matches the extended support
//! check and a Fargate profile only matches the idle hygiene check, and only
//! its own evidence and priced component are emitted. Deletion protection or a
//! positive retention hold blocks cleanup guidance and suppresses savings.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per Containers waste signal; never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// EKS cluster running beyond standard support (extended support premium).
    ExtendedSupportPremium,
    /// Fargate profile idle beyond the lookback with zero running tasks.
    IdleFargateProfile,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExtendedSupportPremium => "wcontainers04.extended_support_premium",
            CheckId::IdleFargateProfile => "wcontainers04.idle_fargate_profile",
        }
    }
}

/// Container resource kinds; only the check's eligible kind can match.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EksCluster,
    FargateProfile,
    EcsService,
}

/// Proven per-resource evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerEvidence {
    pub resource_kind: ResourceKind,
    /// Twelve ASCII digits identifying the AWS account that owns the subject.
    pub account_id: [u8; 12],
    pub subject_id: u64,
    /// Days since standard support ended; `None` = observation unavailable.
    pub standard_support_ended_days_ago: Option<i128>,
    /// Proven billed hours under extended support in the period.
    pub extended_support_hours: Option<i128>,
    /// Days since the last task was scheduled on the profile.
    pub last_task_days_ago: Option<i128>,
    /// Currently running tasks on the profile.
    pub running_tasks: Option<i128>,
    /// Proven billed idle vCPU-hours attributable to the profile.
    pub idle_vcpu_hours: Option<i128>,
    /// Whether the dependent services / namespaces for this profile were fully observed.
    /// False means scope is incomplete, not that the profile has no dependents.
    pub dependency_scope_complete: bool,
    /// Cluster/profile deletion protection flag.
    pub deletion_protected: bool,
    /// Retention hold in days; negative is invalid, positive blocks cleanup.
    pub retention_days: i128,
}

/// Policy knobs: per-check monthly cost gates and the Fargate idle lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerPolicy {
    pub extended_support_flag_threshold: i128,
    pub idle_fargate_flag_threshold: i128,
    pub idle_lookback_days: i128,
}

impl ContainerPolicy {
    /// Conservative starting policy: 100/month gates and a 30-day idle lookback.
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn default_policy() -> Self {
        Self {
            extended_support_flag_threshold: 100,
            idle_fargate_flag_threshold: 100,
            idle_lookback_days: 30,
        }
    }
}

/// Resolved per-unit monthly rates; `None` means unresolved (not-assessed).
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerRates {
    pub extended_support_premium_per_hour: Option<i128>,
    pub fargate_vcpu_per_hour: Option<i128>,
}

impl ContainerRates {
    /// Resolved rate fixture; test and proof builds only.
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn resolved(premium_per_hour: i128, vcpu_per_hour: i128) -> Self {
        Self {
            extended_support_premium_per_hour: Some(premium_per_hour),
            fargate_vcpu_per_hour: Some(vcpu_per_hour),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidPolicy,
    MissingObservation,
    MissingQuantity,
    MissingRate,
    MissingDependencyScope,
    CleanupBlocked,
    ArithmeticOverflow,
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the check's remediation.
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the check's flag threshold.
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient or cleanup blocked — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Resource kind or signal does not match this check.
    NotEligible,
}

/// Table-driven policy row: eligible kind, AWS source, units, evidenced
/// signal, threshold, lookback, exclusions and remediation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub check: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_field: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_TABLE: [PolicyRow; 2] = [
    PolicyRow {
        check: CheckId::ExtendedSupportPremium,
        eligible_kind: ResourceKind::EksCluster,
        aws_source: "AWS EKS DescribeCluster version/endOfStandardSupport + pricing",
        units: "billed extended-support hours * premium per hour",
        evidenced_signal: "standard support ended > 0 days ago and proven hours",
        threshold_field: "extended_support_flag_threshold",
        lookback: "current billing period",
        exclusions: "non-EKS kinds; clusters within standard support; protected/held",
        remediation: "upgrade the EKS cluster to a standard-support version",
    },
    PolicyRow {
        check: CheckId::IdleFargateProfile,
        eligible_kind: ResourceKind::FargateProfile,
        aws_source: "AWS ECS/EKS Fargate profile task history + pricing",
        units: "proven idle vCPU-hours * Fargate vCPU per hour",
        evidenced_signal: "last task > lookback days ago and zero running tasks",
        threshold_field: "idle_fargate_flag_threshold",
        lookback: "policy.idle_lookback_days",
        exclusions: "non-profile kinds; active tasks; protected/held profiles",
        remediation: "delete the idle Fargate profile after confirming no dependents",
    },
];

/// Protection or retention blocks cleanup guidance and suppresses savings.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(NotAssessedReason::InvalidQuantity) => ev.retention_days < 0,
        Some(NotAssessedReason::CleanupBlocked) =>
            ev.retention_days >= 0 && (ev.deletion_protected || ev.retention_days > 0),
        Some(_) => false,
        None => ev.retention_days == 0 && !ev.deletion_protected,
    },
))]
fn protection_gate(ev: ContainerEvidence) -> Option<NotAssessedReason> {
    if ev.retention_days < 0 {
        Some(NotAssessedReason::InvalidQuantity)
    } else if ev.deletion_protected || ev.retention_days > 0 {
        Some(NotAssessedReason::CleanupBlocked)
    } else {
        None
    }
}

/// Shared priced path: quantity gate, rate gate, checked multiply, threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match quantity {
        None => result == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(q) if q < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(q) => match rate {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(r) => match q as int * r as int {
                p if p < i128::MIN as int || p > i128::MAX as int =>
                    result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                p if p > 0 && p >= threshold as int =>
                    result matches Classification::Priced { monthly_savings }
                        && monthly_savings as int == p,
                p => result matches Classification::BelowThreshold { monthly_cost }
                    && monthly_cost as int == p,
            },
        },
    },
))]
fn priced_gate(
    quantity: Option<i128>,
    rate: Option<i128>,
    threshold: i128,
) -> Classification {
    let q = match quantity {
        None => return Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(q) if q < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(q) => q,
    };
    let r = match rate {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(r) => r,
    };
    match q.checked_mul(r) {
        Some(cost) => threshold_classification(cost, threshold),
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

/// Classify one resource against one check.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match check {
        CheckId::ExtendedSupportPremium =>
            result == classify_extended_support(ev, policy, rates),
        CheckId::IdleFargateProfile =>
            result == classify_idle_fargate(ev, policy, rates),
    },
))]
pub fn classify(
    check: CheckId,
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    match check {
        CheckId::ExtendedSupportPremium => classify_extended_support(ev, policy, rates),
        CheckId::IdleFargateProfile => classify_idle_fargate(ev, policy, rates),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match ev.resource_kind {
        ResourceKind::EksCluster => match ev.standard_support_ended_days_ago {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(d) if d <= 0 => result == Classification::NotEligible,
            Some(_) => match protection_gate(ev) {
                Some(reason) => result == Classification::NotAssessed(reason),
                None => result == priced_gate(
                    ev.extended_support_hours,
                    rates.extended_support_premium_per_hour,
                    policy.extended_support_flag_threshold,
                ),
            },
        },
        _ => result == Classification::NotEligible,
    },
))]
fn classify_extended_support(
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::EksCluster {
        return Classification::NotEligible;
    }
    match ev.standard_support_ended_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(d) if d <= 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    if let Some(reason) = protection_gate(ev) {
        return Classification::NotAssessed(reason);
    }
    priced_gate(
        ev.extended_support_hours,
        rates.extended_support_premium_per_hour,
        policy.extended_support_flag_threshold,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match ev.resource_kind {
        ResourceKind::FargateProfile => match ev.last_task_days_ago {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(d) if d < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(d) => {
                if policy.idle_lookback_days <= 0 {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                } else if d <= policy.idle_lookback_days {
                    result == Classification::NotEligible
                } else {
                    match ev.running_tasks {
                        None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        Some(n) if n < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                        Some(n) if n > 0 => result == Classification::NotEligible,
                        Some(_) => {
                            if !ev.dependency_scope_complete {
                                result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                            } else {
                                match protection_gate(ev) {
                                    Some(reason) => result == Classification::NotAssessed(reason),
                                    None => result == priced_gate(
                                        ev.idle_vcpu_hours,
                                        rates.fargate_vcpu_per_hour,
                                        policy.idle_fargate_flag_threshold,
                                    ),
                                }
                            }
                        },
                    }
                }
            }
        },
        _ => result == Classification::NotEligible,
    },
))]
fn classify_idle_fargate(
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::FargateProfile {
        return Classification::NotEligible;
    }
    let idle_days = match ev.last_task_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(d) if d < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(d) => d,
    };
    if policy.idle_lookback_days <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if idle_days <= policy.idle_lookback_days {
        return Classification::NotEligible;
    }
    match ev.running_tasks {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(n) if n < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(n) if n > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    if !ev.dependency_scope_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if let Some(reason) = protection_gate(ev) {
        return Classification::NotAssessed(reason);
    }
    priced_gate(
        ev.idle_vcpu_hours,
        rates.fargate_vcpu_per_hour,
        policy.idle_fargate_flag_threshold,
    )
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else does not, so a non-positive threshold
/// can never turn a zero cost or a loss into a savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::Priced { monthly_savings } =>
            monthly_savings == cost && cost > 0 && cost >= threshold,
        Classification::BelowThreshold { monthly_cost } =>
            monthly_cost == cost && (cost <= 0 || cost < threshold),
        _ => false,
    },
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

/// Cleanup guidance for a resource: blocked by deletion protection or a
/// positive retention hold, otherwise the check's remediation row.
pub fn remediation(check: CheckId, ev: ContainerEvidence) -> &'static str {
    if ev.retention_days < 0 {
        return "invalid: retention days must be non-negative";
    }
    if ev.deletion_protected || ev.retention_days > 0 {
        return "blocked: deletion protection or retention hold active";
    }
    if check == CheckId::IdleFargateProfile && !ev.dependency_scope_complete {
        return "unknown: dependent resource scope incomplete";
    }
    match check {
        CheckId::ExtendedSupportPremium => POLICY_TABLE[0].remediation,
        CheckId::IdleFargateProfile => POLICY_TABLE[1].remediation,
    }
}

/// One observation fed to the batch consumer boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub check: CheckId,
    pub evidence: ContainerEvidence,
    pub policy: ContainerPolicy,
    pub rates: ContainerRates,
}

/// One emitted result: exactly one item per (check, account_id, subject_id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub check: CheckId,
    pub account_id: [u8; 12],
    pub subject_id: u64,
    /// Exact evidence used to classify and price this emitted finding.
    pub evidence: ContainerEvidence,
    pub classification: Classification,
    pub remediation: &'static str,
}

/// Consumer report: deduplicated items plus the checked total of priced savings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport {
    pub items: Vec<AssessmentItem>,
    pub total_savings: i128,
}

/// Batch consumer boundary: deduplicates repeated evidence by (check, account,
/// subject_id), drops NotEligible rows so only a matching ID is emitted, and
/// sums priced savings with checked arithmetic.
pub fn assess(observations: &[Observation]) -> Result<AssessmentReport, NotAssessedReason> {
    let mut items: Vec<AssessmentItem> = Vec::new();
    let mut total: i128 = 0;
    for obs in observations {
        if items
            .iter()
            .any(|it| {
                it.check == obs.check
                    && it.account_id == obs.evidence.account_id
                    && it.subject_id == obs.evidence.subject_id
            })
        {
            continue;
        }
        let classification = classify(obs.check, obs.evidence, obs.policy, obs.rates);
        if classification == Classification::NotEligible {
            continue;
        }
        if let Classification::Priced { monthly_savings } = classification {
            total = total
                .checked_add(monthly_savings)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        }
        items.push(AssessmentItem {
            check: obs.check,
            account_id: obs.evidence.account_id,
            subject_id: obs.evidence.subject_id,
            evidence: obs.evidence,
            classification,
            remediation: remediation(obs.check, obs.evidence),
        });
    }
    Ok(AssessmentReport {
        items,
        total_savings: total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> ContainerPolicy {
        ContainerPolicy::default_policy()
    }

    fn rates() -> ContainerRates {
        ContainerRates::resolved(2, 2)
    }

    fn no_rates() -> ContainerRates {
        ContainerRates {
            extended_support_premium_per_hour: None,
            fargate_vcpu_per_hour: None,
        }
    }

    fn cluster(id: u64, ended: Option<i128>, hours: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::EksCluster,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: ended,
            extended_support_hours: hours,
            last_task_days_ago: None,
            running_tasks: None,
            idle_vcpu_hours: None,
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
        }
    }

    fn profile(id: u64, days: Option<i128>, tasks: Option<i128>, hours: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: None,
            last_task_days_ago: days,
            running_tasks: tasks,
            idle_vcpu_hours: hours,
            dependency_scope_complete: true,
            ..cluster(id, None, hours)
        }
    }

    #[test]
    fn check_ids_and_policy_table_are_stable() {
        assert_eq!(
            CheckId::ExtendedSupportPremium.as_str(),
            "wcontainers04.extended_support_premium"
        );
        assert_eq!(
            CheckId::IdleFargateProfile.as_str(),
            "wcontainers04.idle_fargate_profile"
        );
        assert_eq!(POLICY_TABLE[0].eligible_kind, ResourceKind::EksCluster);
        assert_eq!(POLICY_TABLE[1].eligible_kind, ResourceKind::FargateProfile);
        assert_eq!(POLICY_TABLE[0].threshold_field, "extended_support_flag_threshold");
        assert_eq!(POLICY_TABLE[1].threshold_field, "idle_fargate_flag_threshold");
    }

    #[test]
    fn extended_support_priced_when_cost_meets_threshold() {
        // 100 hours @2 = 200 >= 100.
        let c = classify(
            CheckId::ExtendedSupportPremium,
            cluster(1, Some(45), Some(100)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::Priced { monthly_savings: 200 });
    }

    #[test]
    fn idle_fargate_priced_when_idle_beyond_lookback() {
        // 200 days > 30 lookback, zero running tasks, 100 vCPU-hours @2 = 200.
        let c = classify(
            CheckId::IdleFargateProfile,
            profile(2, Some(200), Some(0), Some(100)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::Priced { monthly_savings: 200 });
    }

    #[test]
    fn threshold_exact_either_side_for_both_ids() {
        // 50 * 2 = 100 == threshold flags.
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(50)),
                policy(),
                rates()
            ),
            Classification::Priced { monthly_savings: 100 }
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(49)),
                policy(),
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 98 }
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(50)),
                policy(),
                rates()
            ),
            Classification::Priced { monthly_savings: 100 }
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(49)),
                policy(),
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 98 }
        );
    }

    #[test]
    fn public_classification_pins_zero_low_and_threshold_costs() {
        let zero = cluster(70, Some(45), Some(0));
        let low = cluster(71, Some(45), Some(49));
        let at_threshold = cluster(72, Some(45), Some(50));
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, zero, policy(), rates()),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, low, policy(), rates()),
            Classification::BelowThreshold { monthly_cost: 98 }
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, at_threshold, policy(), rates()),
            Classification::Priced { monthly_savings: 100 }
        );
    }

    #[test]
    fn public_classification_keeps_low_cost_as_below_threshold() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(7, Some(45), Some(20)),
                policy(),
                rates(),
            ),
            Classification::BelowThreshold { monthly_cost: 40 }
        );
    }

    #[test]
    fn public_classification_recovers_when_required_rate_is_resolved() {
        let evidence = cluster(8, Some(45), Some(100));
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                evidence,
                policy(),
                no_rates(),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, evidence, policy(), rates()),
            Classification::Priced { monthly_savings: 200 }
        );
    }

    #[test]
    fn consumer_keeps_missing_rate_and_recovers_after_rate_resolution() {
        let evidence = cluster(9, Some(45), Some(100));
        let unresolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence,
            policy: policy(),
            rates: no_rates(),
        }];
        let unresolved = assess(&unresolved).unwrap();
        assert_eq!(unresolved.total_savings, 0);
        assert_eq!(unresolved.items[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate));

        let resolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence,
            policy: policy(),
            rates: rates(),
        }];
        let resolved = assess(&resolved).unwrap();
        assert_eq!(resolved.total_savings, 200);
        assert_eq!(resolved.items[0].classification,
            Classification::Priced { monthly_savings: 200 });
    }

    #[test]
    fn missing_rate_is_not_assessed_no_billing_from_hygiene_flag() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(100)),
                policy(),
                no_rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(100)),
                policy(),
                no_rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn missing_observation_or_quantity_is_not_assessed() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, None, Some(100)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, None, Some(0), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
    }

    #[test]
    fn active_counterexamples_do_not_match() {
        // Cluster still inside standard support (boundary 0 and negative).
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(0), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(-3), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
        // Profile active at lookback boundary or with running tasks.
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(30), Some(0), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(1), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn protection_and_retention_block_cleanup_guidance() {
        let protected = ContainerEvidence {
            deletion_protected: true,
            ..cluster(1, Some(45), Some(100))
        };
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, protected, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
        assert!(remediation(CheckId::ExtendedSupportPremium, protected).starts_with("blocked"));

        let held = ContainerEvidence {
            retention_days: 1,
            ..profile(2, Some(200), Some(0), Some(100))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, held, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
        assert!(remediation(CheckId::IdleFargateProfile, held).starts_with("blocked"));

        let adjacent_zero = ContainerEvidence {
            retention_days: 0,
            ..profile(2, Some(200), Some(0), Some(100))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, adjacent_zero, policy(), rates()),
            Classification::Priced { monthly_savings: 200 }
        );
        assert_eq!(
            remediation(CheckId::IdleFargateProfile, adjacent_zero),
            POLICY_TABLE[1].remediation
        );

        let invalid = ContainerEvidence {
            retention_days: -1,
            ..cluster(1, Some(45), Some(100))
        };
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, invalid, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(remediation(CheckId::ExtendedSupportPremium, invalid).starts_with("invalid"));
    }

    #[test]
    fn incomplete_profile_dependency_scope_is_unknown_and_recovers() {
        let evidence = ContainerEvidence {
            dependency_scope_complete: false,
            ..profile(10, Some(200), Some(0), Some(100))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, evidence, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(remediation(CheckId::IdleFargateProfile, evidence).starts_with("unknown:"));
        let recovered = ContainerEvidence {
            dependency_scope_complete: true,
            ..evidence
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, recovered, policy(), rates()),
            Classification::Priced { monthly_savings: 200 }
        );
    }

    #[test]
    fn invalid_quantities_rates_and_policy_fail_closed() {
        // Negative support age remains inside the pre-support period; negative
        // billed quantity is the invalid-value case guarded below.
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(-1)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(100)),
                policy(),
                ContainerRates::resolved(-2, 2)
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let bad_policy = ContainerPolicy {
            idle_lookback_days: 0,
            ..policy()
        };
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(100)),
                bad_policy,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(-1), Some(0), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(-1), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(100)),
                policy(),
                ContainerRates::resolved(2, -2)
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(i128::MAX)),
                policy(),
                ContainerRates::resolved(i128::MAX, 2)
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0), Some(i128::MAX)),
                policy(),
                ContainerRates::resolved(2, i128::MAX)
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn batch_consumer_dedups_and_emits_only_matching_id() {
        let observations = [
            Observation {
                check: CheckId::ExtendedSupportPremium,
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            // Duplicate evidence for the same subject and ID.
            Observation {
                check: CheckId::ExtendedSupportPremium,
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            // Same cluster under the other ID is NotEligible and dropped.
            Observation {
                check: CheckId::IdleFargateProfile,
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            Observation {
                check: CheckId::IdleFargateProfile,
                evidence: profile(2, Some(200), Some(0), Some(100)),
                policy: policy(),
                rates: rates(),
            },
        ];
        let mut cross_account = observations[0];
        cross_account.evidence.account_id = *b"210987654321";
        let observations = [observations[0], observations[1], observations[2], observations[3], cross_account];
        let report = assess(&observations).expect("assess");
        assert_eq!(report.items.len(), 3);
        assert_eq!(report.total_savings, 600);
        assert_eq!(report.items[0].account_id, *b"123456789012");
        assert_eq!(report.items[2].account_id, *b"210987654321");
        assert_eq!(report.items[0].evidence.extended_support_hours, Some(100));
        assert_eq!(report.items[0].check, CheckId::ExtendedSupportPremium);
        assert_eq!(report.items[0].subject_id, 1);
        assert_eq!(report.items[1].check, CheckId::IdleFargateProfile);
        assert_eq!(report.items[1].subject_id, 2);
    }

    #[test]
    fn rejected_case_after_valid_case_has_no_stale_publication() {
        let valid = Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence: cluster(1, Some(45), Some(100)),
            policy: policy(),
            rates: rates(),
        };
        let first = assess(&[valid]).expect("assess");
        assert_eq!(first.total_savings, 200);

        let missing = Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence: cluster(1, Some(45), None),
            policy: policy(),
            rates: rates(),
        };
        let second = assess(&[missing]).expect("assess");
        assert_eq!(second.items.len(), 1);
        assert_eq!(
            second.items[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        assert_eq!(second.total_savings, 0);
    }
}
