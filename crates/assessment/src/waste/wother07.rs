#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn check_id_spec(check: CheckId) -> &'static str {
        match check {
            CheckId::IdleMemoryDbCluster => "wother07.idle_memorydb_cluster",
            CheckId::UnusedRoute53HealthCheck => "wother07.unused_route53_health_check",
        }
    }
    pub open spec fn kind_of(check: CheckId) -> ResourceKind {
        match check {
            CheckId::IdleMemoryDbCluster => ResourceKind::MemoryDbCluster,
            CheckId::UnusedRoute53HealthCheck => ResourceKind::Route53HealthCheck,
        }
    }
    pub open spec fn check_matches_kind(check: CheckId, kind: ResourceKind) -> bool {
        match (check, kind) {
            (CheckId::IdleMemoryDbCluster, ResourceKind::MemoryDbCluster) => true,
            (CheckId::UnusedRoute53HealthCheck, ResourceKind::Route53HealthCheck) => true,
            _ => false,
        }
    }
    pub open spec fn memorydb_policy() -> ResourcePolicy {
        ResourcePolicy { max_signal: 0, required_lookback_days: 14, savings_threshold_cents: 100 }
    }
    pub open spec fn route53_policy() -> ResourcePolicy {
        ResourcePolicy { max_signal: 0, required_lookback_days: 7, savings_threshold_cents: 50 }
    }
    pub open spec fn policy_for(check: CheckId) -> ResourcePolicy {
        match check {
            CheckId::IdleMemoryDbCluster => memorydb_policy(),
            CheckId::UnusedRoute53HealthCheck => route53_policy(),
        }
    }
    pub open spec fn valid_policy_for(check: CheckId, policy: ResourcePolicy) -> bool {
        policy.max_signal == 0
            && policy.required_lookback_days == if check == CheckId::IdleMemoryDbCluster { 14i128 } else { 7i128 }
            && policy.savings_threshold_cents == if check == CheckId::IdleMemoryDbCluster { 100i128 } else { 50i128 }
    }
    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost_cents: cost }
        }
    }
    pub open spec fn classify_spec(
        check: CheckId, ev: OtherEvidence, policy: ResourcePolicy,
    ) -> Classification {
        if !check_matches_kind(check, ev.kind) {
            Classification::NotEligible
        } else {
            match ev.exclusion {
                Some(blocker) => Classification::Excluded(blocker),
                None => {
                    if policy.max_signal < 0 || policy.required_lookback_days <= 0
                        || policy.savings_threshold_cents < 0
                    {
                        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                    } else {
                        match ev.lookback_days {
                            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                            Some(days) => {
                                if days < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else if days < policy.required_lookback_days {
                                    Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
                                } else {
                                    match ev.dependency_scope {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                                        Some(DependencyStatus::Partial) => Classification::NotAssessed(NotAssessedReason::PartialDependencyScope),
                                        Some(DependencyStatus::Complete) => match ev.observed_signal {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                                            Some(signal) => {
                                                if signal < 0 {
                                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                                } else if signal > policy.max_signal {
                                                    Classification::NotIdle { observed_signal: signal }
                                                } else {
                                                    Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
                                                }
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
        match threshold_classification_spec(cost, threshold) {
            Classification::Priced { monthly_savings } => monthly_savings == cost && cost > 0 && cost >= threshold,
            Classification::BelowThreshold { monthly_cost_cents } => monthly_cost_cents == cost && (cost <= 0 || cost < threshold),
            _ => false,
        }
    }
}

#[path = "wother07/flux_core.rs"]
mod flux_core;

macro_rules! shared_decisions {
    ($($item:item)*) => {
        $($item)*
    };
}

shared_decisions! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_classification_spec))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_classification_spec(cost, threshold),))]
    pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
        #[cfg(inventory_verus)]
        proof! { reveal(threshold_classification_spec); }
        let priced = flux_core::cost_meets_price_threshold(cost, threshold);
        #[cfg(inventory_verus)]
        assert!(priced == (cost > 0 && cost >= threshold));
        if priced {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost_cents: cost }
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(kind_of))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_of(check),))]
    fn check_kind(check: CheckId) -> ResourceKind {
        #[cfg(inventory_verus)]
        proof! { reveal(kind_of); }
        match check {
            CheckId::IdleMemoryDbCluster => ResourceKind::MemoryDbCluster,
            CheckId::UnusedRoute53HealthCheck => ResourceKind::Route53HealthCheck,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, policy),))]
    pub fn classify(check: CheckId, ev: OtherEvidence, policy: ResourcePolicy) -> Classification {
        #[cfg(inventory_verus)]
        proof! { reveal(classify_spec); reveal(kind_of); reveal(policy_for); }
        let accepted_kind = match (check, ev.kind) {
            (CheckId::IdleMemoryDbCluster, ResourceKind::MemoryDbCluster) => true,
            (CheckId::UnusedRoute53HealthCheck, ResourceKind::Route53HealthCheck) => true,
            _ => false,
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(accepted_kind == check_matches_kind(check, ev.kind)) by {
                reveal(check_matches_kind);
                reveal(kind_of);
            }
        }
        let result = if !accepted_kind {
            Classification::NotEligible
        } else {
            match ev.exclusion {
                Some(blocker) => Classification::Excluded(blocker),
                None => {
                    if policy.max_signal < 0 || flux_core::observation_requirement_is_invalid(policy.required_lookback_days)
                        || policy.savings_threshold_cents < 0
                    {
                        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                    } else {
                        match ev.lookback_days {
                            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                            Some(days) => {
                                if flux_core::observation_window_is_invalid(days) {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else if !flux_core::observation_window_is_sufficient(days, policy.required_lookback_days) {
                                    Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
                                } else {
                                    match ev.dependency_scope {
                                        None => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                                        Some(DependencyStatus::Partial) => Classification::NotAssessed(NotAssessedReason::PartialDependencyScope),
                                        Some(DependencyStatus::Complete) => match ev.observed_signal {
                                            None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                                            Some(signal) => {
                                                let negative = flux_core::signal_is_negative(signal);
                                                let above_idle_max = flux_core::signal_exceeds_max(signal, policy.max_signal);
                                                if negative {
                                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                                } else if above_idle_max {
                                                    Classification::NotIdle { observed_signal: signal }
                                                } else {
                                                    Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
                                                }
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(result == classify_spec(check, ev, policy)) by {
                reveal(classify_spec);
                reveal(kind_of);
                reveal(check_matches_kind);
                reveal(policy_for);
                reveal(memorydb_policy);
                reveal(route53_policy);
            }
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    IdleMemoryDbCluster,
    UnusedRoute53HealthCheck,
}
#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IdleMemoryDbCluster => "wother07.idle_memorydb_cluster",
            Self::UnusedRoute53HealthCheck => "wother07.unused_route53_health_check",
        }
    }
    pub const fn inventory_kind(&self) -> &'static str {
        match self {
            Self::IdleMemoryDbCluster => "AWS::MemoryDB::Cluster",
            Self::UnusedRoute53HealthCheck => "AWS::Route53::HealthCheck",
        }
    }
    pub const fn kind(&self) -> ResourceKind {
        match self {
            Self::IdleMemoryDbCluster => ResourceKind::MemoryDbCluster,
            Self::UnusedRoute53HealthCheck => ResourceKind::Route53HealthCheck,
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    MemoryDbCluster,
    Route53HealthCheck,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Exclusion {
    Protection,
    Retention,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DependencyStatus {
    Complete,
    Partial,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, derive(Copy))]
pub struct OtherEvidence {
    pub subject_id: i128,
    pub region_id: i128,
    #[cfg(not(inventory_verus))]
    pub inventory_key: Option<inventory_core::inventory::ResourceKey>,
    pub kind: ResourceKind,
    pub observed_signal: Option<i128>,
    pub lookback_days: Option<i128>,
    pub dependency_scope: Option<DependencyStatus>,
    pub monthly_cost_cents: Option<i128>,
    pub exclusion: Option<Exclusion>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub check: CheckId,
    pub kind: ResourceKind,
    pub source: &'static str,
    pub metric: &'static str,
    pub unit: &'static str,
    pub max_signal: i128,
    pub required_lookback_days: i128,
    pub savings_threshold_cents: i128,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const IDLE_MEMORYDB_POLICY: PolicyRow = PolicyRow {
    check: CheckId::IdleMemoryDbCluster,
    kind: ResourceKind::MemoryDbCluster,
    source: "AWS/MemoryDB",
    metric: "CurrConnections",
    unit: "Count",
    max_signal: flux_core::memorydb_max_idle_signal(),
    required_lookback_days: flux_core::memorydb_required_lookback_days(),
    savings_threshold_cents: flux_core::memorydb_savings_threshold_cents(),
    remediation: "Delete the idle MemoryDB cluster after confirming no client or migration still targets it.",
};

#[cfg(not(inventory_verus))]
pub const UNUSED_ROUTE53_POLICY: PolicyRow = PolicyRow {
    check: CheckId::UnusedRoute53HealthCheck,
    kind: ResourceKind::Route53HealthCheck,
    source: "AWS/Route53",
    metric: "HealthCheckAssociations",
    unit: "Count",
    max_signal: flux_core::route53_max_idle_signal(),
    required_lookback_days: flux_core::route53_required_lookback_days(),
    savings_threshold_cents: flux_core::route53_savings_threshold_cents(),
    remediation: "Delete the unassociated health check, or attach it to the intended record or alarm.",
};
#[cfg(not(inventory_verus))]
pub const POLICY_ROWS: [PolicyRow; 2] = [IDLE_MEMORYDB_POLICY, UNUSED_ROUTE53_POLICY];
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourcePolicy {
    pub max_signal: i128,
    pub required_lookback_days: i128,
    pub savings_threshold_cents: i128,
}
#[cfg(not(inventory_verus))]
impl ResourcePolicy {
    pub const fn for_check(check: CheckId) -> Self {
        match check {
            CheckId::IdleMemoryDbCluster => Self {
                max_signal: flux_core::memorydb_max_idle_signal(),
                required_lookback_days: flux_core::memorydb_required_lookback_days(),
                savings_threshold_cents: flux_core::memorydb_savings_threshold_cents(),
            },
            CheckId::UnusedRoute53HealthCheck => Self {
                max_signal: flux_core::route53_max_idle_signal(),
                required_lookback_days: flux_core::route53_required_lookback_days(),
                savings_threshold_cents: flux_core::route53_savings_threshold_cents(),
            },
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidPolicy,
    MissingObservation,
    ShortObservationWindow,
    MissingSignal,
    MissingDependencyScope,
    PartialDependencyScope,
    MissingCost,
    InvalidCost,
    MissingPriceEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost_cents: i128 },
    NotIdle { observed_signal: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WasteItem {
    pub check_id: &'static str,
    pub subject_id: i128,
    pub region_id: i128,
    pub source: &'static str,
    pub unit: &'static str,
    pub remediation: &'static str,
    pub classification: Classification,
}
#[cfg(inventory_verus)]
verus! {
    impl WasteItem {
        pub open spec fn monthly_savings_cents_spec(&self) -> i128 {
            match self.classification {
                Classification::Priced { monthly_savings } => monthly_savings,
                _ => 0,
            }
        }
    }
}
#[cfg(not(inventory_verus))]
impl WasteItem {
    pub const fn monthly_savings_cents(&self) -> i128 {
        match self.classification {
            Classification::Priced { monthly_savings } => monthly_savings,
            _ => 0,
        }
    }
    pub const fn unpriced_reason(&self) -> Option<NotAssessedReason> {
        match self.classification {
            Classification::NotAssessed(reason) => Some(reason),
            _ => None,
        }
    }
    pub const fn cleanup_guidance(&self) -> Option<&'static str> {
        match self.classification {
            Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
                Some(self.remediation)
            }
            _ => None,
        }
    }
}
#[cfg(not(inventory_verus))]
pub const MAX_BATCH: usize = 256;
#[cfg(not(inventory_verus))]
pub const fn kind_str(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::MemoryDbCluster => "AWS::MemoryDB::Cluster",
        ResourceKind::Route53HealthCheck => "AWS::Route53::HealthCheck",
    }
}
#[cfg(not(inventory_verus))]
pub const RULE_VERSION: &[u8] = b"1";
#[cfg(not(inventory_verus))]
pub const EVIDENCE_SOURCE: &[u8] = b"wother07://policy";
#[cfg(not(inventory_verus))]
pub const SECTION_ID: &str = "wother07";
#[cfg(not(inventory_verus))]
pub const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
#[cfg(not(inventory_verus))]
pub const CONFIDENCE_PERMILLE: u16 = 1000;
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    TooManyItems,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == check_id_spec(check),))]
fn check_id_str(check: CheckId) -> &'static str {
    #[cfg(inventory_verus)]
    proof! { reveal(check_id_spec); }
    match check {
        CheckId::IdleMemoryDbCluster => "wother07.idle_memorydb_cluster",
        CheckId::UnusedRoute53HealthCheck => "wother07.unused_route53_health_check",
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_for(check),))]
fn policy_for_check(check: CheckId) -> ResourcePolicy {
    #[cfg(inventory_verus)]
    proof! { reveal(policy_for); }
    #[cfg(inventory_verus)]
    let _ = (
        flux_core::memorydb_max_idle_signal(),
        flux_core::memorydb_required_lookback_days(),
        flux_core::memorydb_savings_threshold_cents(),
        flux_core::route53_max_idle_signal(),
        flux_core::route53_required_lookback_days(),
        flux_core::route53_savings_threshold_cents(),
    );
    match check {
        CheckId::IdleMemoryDbCluster => ResourcePolicy {
            max_signal: flux_core::memorydb_max_idle_signal(),
            required_lookback_days: flux_core::memorydb_required_lookback_days(),
            savings_threshold_cents: flux_core::memorydb_savings_threshold_cents(),
        },
        CheckId::UnusedRoute53HealthCheck => ResourcePolicy {
            max_signal: flux_core::route53_max_idle_signal(),
            required_lookback_days: flux_core::route53_required_lookback_days(),
            savings_threshold_cents: flux_core::route53_savings_threshold_cents(),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn policy_row_for(check: CheckId) -> PolicyRow {
    match check {
        CheckId::IdleMemoryDbCluster => PolicyRow {
            check,
            kind: ResourceKind::MemoryDbCluster,
            source: "AWS/MemoryDB",
            metric: "CurrConnections",
            unit: "Count",
            max_signal: flux_core::memorydb_max_idle_signal(),
            required_lookback_days: flux_core::memorydb_required_lookback_days(),
            savings_threshold_cents: flux_core::memorydb_savings_threshold_cents(),
            remediation: "Delete the idle MemoryDB cluster after confirming no client or migration still targets it.",
        },
        CheckId::UnusedRoute53HealthCheck => PolicyRow {
            check,
            kind: ResourceKind::Route53HealthCheck,
            source: "AWS/Route53",
            metric: "HealthCheckAssociations",
            unit: "Count",
            max_signal: flux_core::route53_max_idle_signal(),
            required_lookback_days: flux_core::route53_required_lookback_days(),
            savings_threshold_cents: flux_core::route53_savings_threshold_cents(),
            remediation: "Delete the unassociated health check, or attach it to the intended record or alarm.",
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check_id@ == check_id_spec(check)@,
    result.subject_id == ev.subject_id,
    result.region_id == ev.region_id,
    result.classification == classify_spec(check, ev, policy_for(check)),
    result.monthly_savings_cents_spec() == 0,
))]
pub fn consume(check: CheckId, ev: OtherEvidence) -> WasteItem {
    #[cfg(inventory_verus)]
    proof! { reveal(classify_spec); reveal(policy_for); reveal(check_id_spec); }

    let row = policy_row_for(check);
    WasteItem {
        check_id: check_id_str(check),
        subject_id: ev.subject_id,
        region_id: ev.region_id,
        source: row.source,
        unit: row.unit,
        remediation: row.remediation,
        classification: classify(check, ev, policy_for_check(check)),
    }
}
#[cfg(not(inventory_verus))]
pub const fn row_for(check: CheckId) -> PolicyRow {
    match check {
        CheckId::IdleMemoryDbCluster => IDLE_MEMORYDB_POLICY,
        CheckId::UnusedRoute53HealthCheck => UNUSED_ROUTE53_POLICY,
    }
}
#[cfg(not(inventory_verus))]
pub fn consume_batch(
    check: CheckId,
    items: &[OtherEvidence],
) -> Result<Vec<WasteItem>, BatchError> {
    if items.len() > MAX_BATCH {
        return Err(BatchError::TooManyItems);
    }
    let mut published: Vec<WasteItem> = Vec::new();
    for evidence in items {
        let item = consume(check, evidence.clone());
        match published
            .iter_mut()
            .find(|done| done.subject_id == item.subject_id && done.region_id == item.region_id)
        {
            None => published.push(item),
            Some(first) if first.classification != item.classification => {
                first.classification =
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            Some(_) => {}
        }
    }
    Ok(published)
}

#[cfg(not(inventory_verus))]
pub mod bridge;
#[cfg(not(inventory_verus))]
pub use bridge::{
    EvidenceProvenanceInput, PreparedSubject, RecommendationError, assessment_view,
    batch_recommendation_inputs, finding_rule_id, prepare_subject, recommendation_input,
};

#[cfg(test)]
mod tests {
    use super::*;

    const MEMORYDB: CheckId = CheckId::IdleMemoryDbCluster;
    const ROUTE53: CheckId = CheckId::UnusedRoute53HealthCheck;

    fn ev(
        check: CheckId,
        subject: i128,
        days: Option<i128>,
        signal: Option<i128>,
        scope: Option<DependencyStatus>,
        cost: Option<i128>,
    ) -> OtherEvidence {
        OtherEvidence {
            subject_id: subject,
            region_id: 1,
            inventory_key: None,
            kind: check.kind(),
            observed_signal: signal,
            lookback_days: days,
            dependency_scope: scope,
            monthly_cost_cents: cost,
            exclusion: None,
        }
    }

    #[test]
    fn policies_pin_ids_kinds_sources_signals_windows_and_cost_gates() {
        let expected = [
            (
                MEMORYDB,
                PolicyRow {
                    check: MEMORYDB,
                    kind: ResourceKind::MemoryDbCluster,
                    source: "AWS/MemoryDB",
                    metric: "CurrConnections",
                    unit: "Count",
                    max_signal: 0,
                    required_lookback_days: 14,
                    savings_threshold_cents: 100,
                    remediation: "Delete the idle MemoryDB cluster after confirming no client or migration still targets it.",
                },
                "wother07.idle_memorydb_cluster",
                "AWS::MemoryDB::Cluster",
            ),
            (
                ROUTE53,
                PolicyRow {
                    check: ROUTE53,
                    kind: ResourceKind::Route53HealthCheck,
                    source: "AWS/Route53",
                    metric: "HealthCheckAssociations",
                    unit: "Count",
                    max_signal: 0,
                    required_lookback_days: 7,
                    savings_threshold_cents: 50,
                    remediation: "Delete the unassociated health check, or attach it to the intended record or alarm.",
                },
                "wother07.unused_route53_health_check",
                "AWS::Route53::HealthCheck",
            ),
        ];
        for (check, policy, id, inventory_kind) in expected {
            assert_eq!(row_for(check), policy);
            assert_eq!(check.as_str(), id);
            assert_eq!(check.inventory_kind(), inventory_kind);
            assert_eq!(kind_str(policy.kind), inventory_kind);
        }
    }

    #[test]
    fn deployed_examples_isolate_ids_and_unpriced_components() {
        let cases = [
            (MEMORYDB, 7_001, 14, 4_000, "wother07.idle_memorydb_cluster"),
            (
                ROUTE53,
                9_002,
                7,
                50,
                "wother07.unused_route53_health_check",
            ),
        ];
        for (check, subject, days, cost, id) in cases {
            let item = consume(
                check,
                ev(
                    check,
                    subject,
                    Some(days),
                    Some(0),
                    Some(DependencyStatus::Complete),
                    Some(cost),
                ),
            );
            assert_eq!(item.check_id, id);
            assert_eq!(item.subject_id, subject);
            assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::MissingPriceEvidence)
            );
            assert_eq!(item.source, row_for(check).source);
            assert_eq!(item.unit, "Count");
            assert_eq!(item.remediation, row_for(check).remediation);
        }
        assert_ne!(MEMORYDB.as_str(), ROUTE53.as_str());
    }

    #[test]
    fn unknown_or_partial_evidence_never_prices() {
        for check in [MEMORYDB, ROUTE53] {
            let days = if check == MEMORYDB { 14 } else { 7 };
            let cases = [
                (
                    ev(check, 1, Some(days), Some(0), None, Some(1_000)),
                    NotAssessedReason::MissingDependencyScope,
                ),
                (
                    ev(
                        check,
                        2,
                        Some(days),
                        Some(0),
                        Some(DependencyStatus::Partial),
                        Some(1_000),
                    ),
                    NotAssessedReason::PartialDependencyScope,
                ),
                (
                    ev(
                        check,
                        3,
                        Some(days),
                        None,
                        Some(DependencyStatus::Complete),
                        Some(1_000),
                    ),
                    NotAssessedReason::MissingSignal,
                ),
                (
                    ev(
                        check,
                        4,
                        None,
                        Some(0),
                        Some(DependencyStatus::Complete),
                        Some(1_000),
                    ),
                    NotAssessedReason::MissingObservation,
                ),
                (
                    ev(
                        check,
                        5,
                        Some(days - 1),
                        Some(0),
                        Some(DependencyStatus::Complete),
                        Some(1_000),
                    ),
                    NotAssessedReason::ShortObservationWindow,
                ),
                (
                    ev(
                        check,
                        6,
                        Some(days),
                        Some(0),
                        Some(DependencyStatus::Complete),
                        None,
                    ),
                    NotAssessedReason::MissingPriceEvidence,
                ),
            ];
            for (evidence, reason) in cases {
                let item = consume(check, evidence);
                assert_eq!(item.check_id, check.as_str());
                assert_eq!(item.classification, Classification::NotAssessed(reason));
                assert_eq!(item.unpriced_reason(), Some(reason));
                assert_eq!(item.cleanup_guidance(), None);
            }
        }
    }

    #[test]
    fn protection_and_retention_block_cleanup_for_both_ids() {
        for check in [MEMORYDB, ROUTE53] {
            for exclusion in [Exclusion::Protection, Exclusion::Retention] {
                let evidence = OtherEvidence {
                    exclusion: Some(exclusion),
                    ..ev(
                        check,
                        1,
                        Some(14),
                        Some(0),
                        Some(DependencyStatus::Complete),
                        Some(1_000),
                    )
                };
                let item = consume(check, evidence);
                assert_eq!(item.classification, Classification::Excluded(exclusion));
                assert_eq!(item.cleanup_guidance(), None);
            }
        }
    }

    #[test]
    fn threshold_helper_remains_separate_from_price_assessment() {
        for check in [MEMORYDB, ROUTE53] {
            let threshold = row_for(check).savings_threshold_cents;
            assert_eq!(
                threshold_classification(threshold, threshold),
                Classification::Priced {
                    monthly_savings: threshold
                }
            );
            assert_eq!(
                threshold_classification(threshold - 1, threshold),
                Classification::BelowThreshold {
                    monthly_cost_cents: threshold - 1
                }
            );
            assert_eq!(
                threshold_classification(threshold + 1, threshold),
                Classification::Priced {
                    monthly_savings: threshold + 1
                }
            );
        }
        assert_eq!(
            threshold_classification(0, 0),
            Classification::BelowThreshold {
                monthly_cost_cents: 0
            }
        );
        assert_eq!(
            threshold_classification(-5, -10),
            Classification::BelowThreshold {
                monthly_cost_cents: -5
            }
        );
    }
}
