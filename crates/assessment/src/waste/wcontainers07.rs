//! wcontainers07 — Containers waste checks: empty ECS capacity provider and
//! unreferenced ECR layer bytes.
//!
//! Pure, deterministic, table-driven; no I/O. No authoritative dated, scoped
//! ECR storage quote is linked, so repository quantities remain unpriced.
//! Missing required evidence yields [`Classification::NotAssessed`],
//! never a zero, a negative, or a fabricated price. A hygiene flag alone never
//! produces a billing claim: an empty ECS capacity provider has no direct
//! monthly charge, so it is reported as [`Classification::Unpriced`] with an
//! explicit reason instead of a priced component.
//!
//! Each check ID is isolated: a subject only ever matches the check whose kind
//! it actually is, and only its own evidence and priced component are emitted.
//!
//! Policy inputs are derived from the inventory's ECS capacity-provider
//! association/deployment state and ECR repository layer-reference, age,
//! lifecycle/retention, and protection observations. No authoritative ECR
//! Standard dated, scoped price quote is linked to this policy, so ECR bytes
//! remain unpriced.
//! ECS requires a known positive cluster association, zero running tasks, and
//! no active deployment reference; it is hygiene-only, excluded from pricing,
//! and remediation is to review then remove the unused provider. ECR requires
//! unreferenced bytes older than the configured lookback and known clear
//! retention/protection status. Quantities are not converted into savings
//! without the production dated, currency- and region-bound price quote.
//! Unknown or blocking state yields no price, and cleanup must honor lifecycle,
//! immutability, and pull-through protections.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// The same pure core is compiled by Cargo and Verus; only the I/O-facing
// savings adapter is excluded from the standalone Verus harness.
/// Stable check IDs — one per Containers waste behavior.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Capacity provider associated with clusters but unused and unreferenced.
    EmptyEcsCapacityProvider,
    /// ECR layer bytes not referenced by any manifest or running task.
    UnreferencedEcrLayerBytes,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::EmptyEcsCapacityProvider => "wcontainers07.empty_ecs_capacity_provider",
            CheckId::UnreferencedEcrLayerBytes => "wcontainers07.unreferenced_ecr_layer_bytes",
        }
    }
}

/// Kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    EcsCapacityProvider,
    EcrRepository,
}

/// Proven subject state for one Containers check input. All fields are proven;
/// `None` means not observed — unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub kind: SubjectKind,
    /// Whether the dependency/reference scan covered this subject. `None` is
    /// unknown scope, never evidence that the subject is unused.
    pub scope_observed: Option<bool>,
    pub associated_clusters: Option<i128>,
    pub running_tasks: Option<i128>,
    pub provider_referenced: Option<bool>,
    pub unreferenced_bytes: Option<i128>,
    pub outside_lookback: Option<bool>,
    pub retention_governed: Option<bool>,
    pub protected: Option<bool>,
}

/// Compatibility input only; a naked scalar cannot establish price authority.
/// The production classifier ignores this legacy field and remains unpriced.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassRates {
    pub ecr_per_gib_month: Option<i128>,
}

/// Check configuration: the notional ECR monthly threshold and observation
/// lookback in milliseconds. The threshold cannot authorize a price by itself.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThresholdConfig {
    pub ecr_min_monthly_savings: i128,
    pub lookback_ms: i128,
}

/// Registration and assessment metadata for one Containers policy.
///
/// This table is deliberately outside the Verus harness: the verified core
/// consumes the typed evidence/config values above, while this metadata is the
/// human- and caller-facing description of the same registered policy.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub check: CheckId,
    pub stable_id: &'static str,
    pub eligible_kind: SubjectKind,
    pub rule_id: &'static [u8],
    pub resource_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub pricing: &'static str,
}

/// The two independent Containers policies; no shared savings component.
#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [Policy; 2] = [
    Policy {
        check: CheckId::EmptyEcsCapacityProvider,
        stable_id: CheckId::EmptyEcsCapacityProvider.as_str(),
        eligible_kind: SubjectKind::EcsCapacityProvider,
        rule_id: b"aws.containers.ecs.empty_capacity_provider",
        resource_kind: "AWS::ECS::CapacityProvider",
        aws_source: "AWS ECS capacity-provider, service and task observations",
        units: "associated clusters, running tasks, deployment reference",
        evidenced_signal: "positive cluster association AND zero running tasks AND no active reference",
        threshold: "hygiene only; no monetary threshold",
        lookback: "current observation; no pricing lookback",
        exclusions: "active reference, running tasks, missing scope/cluster association, or missing task count",
        remediation: "review dependencies, then remove the unused capacity provider",
        pricing: "not assessed for savings; no direct charge",
    },
    Policy {
        check: CheckId::UnreferencedEcrLayerBytes,
        stable_id: CheckId::UnreferencedEcrLayerBytes.as_str(),
        eligible_kind: SubjectKind::EcrRepository,
        rule_id: b"aws.containers.ecr.unreferenced_layers",
        resource_kind: "AWS::ECR::Repository",
        aws_source: "AWS ECR image/layer references, lifecycle and protection observations",
        units: "unreferenced bytes; whole GiB; savings unpriced without quote authority",
        evidenced_signal: "unreferenced bytes outside lookback with retention and protection known clear",
        threshold: "configured minimum applies only after authoritative quote linkage",
        lookback: "configured lookback_ms; outside_lookback must be Some(true)",
        exclusions: "retained or protected layers, missing/invalid evidence, inside lookback",
        remediation: "review references and retention/protection before deleting unreferenced layers",
        pricing: "not assessed for savings: no verified dated, regional ECR Standard offer/dimension quote is wired to this policy",
    },
];

/// Look up policy metadata without duplicating the classifier's dispatch.
#[cfg(not(inventory_verus))]
pub fn policy(check: CheckId) -> &'static Policy {
    let [provider, ecr] = &POLICY_TABLE;
    match check {
        CheckId::EmptyEcsCapacityProvider => provider,
        CheckId::UnreferencedEcrLayerBytes => ecr,
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidConfig,
    MissingTaskCount,
    MissingStorageRate,
    MissingUnreferencedBytes,
    MissingRetentionStatus,
    MissingProtectionStatus,
    MissingLookback,
    MissingScope,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NoDirectCharge,
    RetentionBlocksCleanup,
    ProtectionBlocksCleanup,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    Unpriced(UnpricedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    /// Specification predicates describe evidence, not a second classifier.
    pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
        match value {
            Some(v) => v >= 0,
            None => true,
        }
    }

    pub open spec fn config_valid_spec(config: ThresholdConfig) -> bool {
        config.ecr_min_monthly_savings > 0 && config.lookback_ms > 0
    }

    pub open spec fn provider_scope_observed_spec(subject: SubjectEvidence) -> bool {
        subject.scope_observed == Some(true)
            && subject.associated_clusters.is_some()
            && subject.provider_referenced.is_some()
    }

    pub open spec fn provider_is_empty_spec(subject: SubjectEvidence) -> bool {
        match (subject.associated_clusters, subject.running_tasks, subject.provider_referenced) {
            (Some(clusters), Some(tasks), Some(referenced)) => {
                clusters > 0 && tasks == 0 && !referenced
            }
            _ => false,
        }
    }

    pub open spec fn provider_ready_spec(subject: SubjectEvidence) -> bool {
        provider_scope_observed_spec(subject)
            && subject.running_tasks.is_some()
            && opt_nonneg_spec(subject.associated_clusters)
            && opt_nonneg_spec(subject.running_tasks)
    }

    pub open spec fn ecr_ready_spec(
        _subject: SubjectEvidence,
        _rates: ClassRates,
        _config: ThresholdConfig,
    ) -> bool {
        false
    }

}

const GIB: i128 = 1_073_741_824;

#[path = "wcontainers07/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == opt_nonneg_spec(value),
))]
fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == config_valid_spec(config),
))]
fn config_valid(config: ThresholdConfig) -> bool {
    flux_core::ecr_config_valid(config.ecr_min_monthly_savings, config.lookback_ms)
}

/// Capacity providers only: dependency scope, association, and active-reference
/// state observed.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == provider_scope_observed_spec(subject),
))]
fn provider_scope_observed(subject: SubjectEvidence) -> bool {
    flux_core::provider_scope_ready(
        subject.scope_observed == Some(true),
        subject.associated_clusters.is_some(),
        subject.provider_referenced.is_some(),
    )
}

/// An empty capacity provider has a known positive association, no tasks, and
/// no active deployment reference.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == provider_is_empty_spec(subject),
))]
fn provider_is_empty(subject: SubjectEvidence) -> bool {
    match (
        subject.associated_clusters,
        subject.running_tasks,
        subject.provider_referenced,
    ) {
        (Some(clusters), Some(tasks), Some(referenced)) => {
            flux_core::provider_is_empty(clusters, tasks, referenced)
        }
        _ => false,
    }
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    },
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Classify one subject against one stable check ID. The contracts below are
/// branch guarantees of this production function; there is no spec-side
/// classifier to drift from the Cargo implementation.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind != SubjectKind::EcsCapacityProvider)
        ==> result == Classification::NotEligible,
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind != SubjectKind::EcrRepository)
        ==> result == Classification::NotEligible,

    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind == SubjectKind::EcsCapacityProvider
        && !provider_scope_observed_spec(subject))
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingScope),
    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind == SubjectKind::EcsCapacityProvider
        && provider_scope_observed_spec(subject)
        && subject.running_tasks.is_none())
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingTaskCount),
    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind == SubjectKind::EcsCapacityProvider
        && provider_scope_observed_spec(subject)
        && subject.running_tasks.is_some()
        && (!opt_nonneg_spec(subject.associated_clusters)
            || !opt_nonneg_spec(subject.running_tasks)))
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind == SubjectKind::EcsCapacityProvider
        && provider_ready_spec(subject)
        && provider_is_empty_spec(subject))
        ==> result == Classification::Unpriced(UnpricedReason::NoDirectCharge),
    (check == CheckId::EmptyEcsCapacityProvider
        && subject.kind == SubjectKind::EcsCapacityProvider
        && provider_ready_spec(subject)
        && !provider_is_empty_spec(subject))
        ==> result == Classification::NotEligible,

    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed != Some(true))
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingScope),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && !config_valid_spec(config))
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidConfig),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(true))
        ==> result == Classification::Unpriced(UnpricedReason::RetentionBlocksCleanup),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed != Some(true)
        && subject.protected == Some(true))
        ==> result == Classification::Unpriced(UnpricedReason::ProtectionBlocksCleanup),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed != Some(true)
        && subject.protected != Some(true)
        && subject.retention_governed.is_none())
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRetentionStatus),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed != Some(true)
        && subject.protected != Some(true)
        && subject.retention_governed.is_some()
        && subject.protected.is_none())
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_none())
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_some()
        && subject.outside_lookback.is_none())
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingLookback),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_some()
        && subject.outside_lookback.is_some()
        && !opt_nonneg_spec(subject.unreferenced_bytes))
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_some()
        && subject.outside_lookback.is_some()
        && opt_nonneg_spec(subject.unreferenced_bytes)
        && (subject.unreferenced_bytes == Some(0)
            || subject.outside_lookback == Some(false)))
        ==> result == Classification::NotEligible,
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_some()
        && subject.outside_lookback == Some(true)
        && opt_nonneg_spec(subject.unreferenced_bytes)
        && subject.unreferenced_bytes != Some(0))
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    (check == CheckId::UnreferencedEcrLayerBytes
        && subject.kind == SubjectKind::EcrRepository
        && subject.scope_observed == Some(true)
        && config_valid_spec(config)
        && subject.retention_governed == Some(false)
        && subject.protected == Some(false)
        && subject.unreferenced_bytes.is_some()
        && subject.outside_lookback == Some(true)
        && opt_nonneg_spec(subject.unreferenced_bytes)
        && subject.unreferenced_bytes != Some(0))
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
))]
pub fn classify(
    check: CheckId,
    subject: SubjectEvidence,
    rates: ClassRates,
    config: ThresholdConfig,
) -> Classification {
    match check {
        CheckId::EmptyEcsCapacityProvider => {
            if subject.kind != SubjectKind::EcsCapacityProvider {
                return Classification::NotEligible;
            }
            if !provider_scope_observed(subject) {
                return Classification::NotAssessed(NotAssessedReason::MissingScope);
            }
            if !flux_core::provider_task_count_present(subject.running_tasks.is_some()) {
                return Classification::NotAssessed(NotAssessedReason::MissingTaskCount);
            }
            if !opt_nonneg(subject.running_tasks) || !opt_nonneg(subject.associated_clusters) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if !provider_is_empty(subject) {
                return Classification::NotEligible;
            }
            Classification::Unpriced(UnpricedReason::NoDirectCharge)
        }
        CheckId::UnreferencedEcrLayerBytes => {
            if subject.kind != SubjectKind::EcrRepository {
                return Classification::NotEligible;
            }
            if !flux_core::ecr_scope_ready(
                subject.scope_observed.is_some(),
                subject.scope_observed == Some(true),
            ) {
                return Classification::NotAssessed(NotAssessedReason::MissingScope);
            }
            if !flux_core::ecr_config_valid(config.ecr_min_monthly_savings, config.lookback_ms) {
                return Classification::NotAssessed(NotAssessedReason::InvalidConfig);
            }
            if flux_core::ecr_retention_blocks_cleanup(
                subject.retention_governed.is_some(),
                subject.retention_governed == Some(true),
            ) {
                return Classification::Unpriced(UnpricedReason::RetentionBlocksCleanup);
            }
            if flux_core::ecr_protection_blocks_cleanup(
                subject.protected.is_some(),
                subject.protected == Some(true),
            ) {
                return Classification::Unpriced(UnpricedReason::ProtectionBlocksCleanup);
            }
            if subject.retention_governed.is_none() {
                return Classification::NotAssessed(NotAssessedReason::MissingRetentionStatus);
            }
            if subject.protected.is_none() {
                return Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus);
            }
            let Some(bytes) = subject.unreferenced_bytes else {
                return Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes);
            };
            let Some(outside) = subject.outside_lookback else {
                return Classification::NotAssessed(NotAssessedReason::MissingLookback);
            };
            if !opt_nonneg(Some(bytes)) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if !flux_core::ecr_quantity_eligible(
                subject.scope_observed == Some(true),
                config_valid(config),
                subject.retention_governed.is_some(),
                subject.retention_governed == Some(false),
                subject.protected.is_some(),
                subject.protected == Some(false),
                subject.unreferenced_bytes.is_some(),
                subject.outside_lookback.is_some(),
                bytes,
                outside,
            ) {
                return Classification::NotEligible;
            }
            // No production quote is linked to this policy. The classifier
            // deliberately ignores injected rate values, positive or negative.
            if flux_core::ecr_rate_authorizes_pricing(
                rates.ecr_per_gib_month.is_some(),
                rates.ecr_per_gib_month.unwrap_or(0),
            ) {
                Classification::NotEligible
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
            }
        }
    }
}

#[cfg(not(inventory_verus))]
#[path = "wcontainers07/inventory.rs"]
pub mod inventory;

#[cfg(not(inventory_verus))]
#[path = "wcontainers07/savings_projection.rs"]
pub mod savings_projection;

#[cfg(test)]
#[path = "wcontainers07/tests.rs"]
mod tests;
