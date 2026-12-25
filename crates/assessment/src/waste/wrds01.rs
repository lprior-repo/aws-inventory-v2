#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ZeroConnectionInstance,
    LowCpuMemoryHeadroom,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ZeroConnectionInstance => "rds.zero_connection_instance",
            CheckId::LowCpuMemoryHeadroom => "rds.low_cpu_memory_headroom",
        }
    }

    pub const fn metric_source(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            CheckId::ZeroConnectionInstance => (
                "AWS::RDS::DBInstance",
                "AWS/RDS:DatabaseConnections",
                "connections",
            ),
            CheckId::LowCpuMemoryHeadroom => (
                "AWS::RDS::DBInstance",
                "AWS/RDS:CPUUtilization+FreeableMemory",
                "percent+bytes",
            ),
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::ZeroConnectionInstance => {
                ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
            }
            CheckId::LowCpuMemoryHeadroom => {
                ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
            }
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RdsRole {
    Primary,
    Read,
    Standby,
    DisasterRecovery,
    Failover,
    SloHeadroom,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub connections_observed: bool,
    pub lookback_days: i128,
    pub connections: i128,
    pub cpu_observed: bool,
    pub cpu_p95_pct: i128,
    pub memory_observed: bool,
    pub memory_p95_used_pct: i128,
    pub quantity: i128,
    pub age_days: i128,
    #[cfg(not(inventory_verus))]
    pub instance_state_observed: bool,
    #[cfg(not(inventory_verus))]
    pub instance_running: bool,
    #[cfg(not(inventory_verus))]
    pub role_observed: bool,
    #[cfg(not(inventory_verus))]
    pub role: RdsRole,
    #[cfg(not(inventory_verus))]
    pub reservation_observed: bool,
    #[cfg(not(inventory_verus))]
    pub reservation_covered: bool,
    #[cfg(not(inventory_verus))]
    pub alternative_instance_class_digest: Option<[u8; 32]>,
    #[cfg(not(inventory_verus))]
    pub instance_class_digest: Option<[u8; 32]>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsPolicy {
    pub zero_connection_threshold: i128,
    pub low_cpu_threshold: i128,
    pub cpu_p95_pct_threshold: i128,
    pub memory_p95_used_pct_limit: i128,
    pub lookback_days: i128,
    pub retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl RdsPolicy {
    pub const fn default_policy() -> Self {
        Self {
            zero_connection_threshold: 10,
            low_cpu_threshold: 10,
            cpu_p95_pct_threshold: 10,
            memory_p95_used_pct_limit: 25,
            lookback_days: 30,
            retention_days: 30,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsRates {
    pub rate_per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    alternative_rate_per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    authority: Option<RdsPriceAuthority>,
}

#[path = "wrds01/flux_core.rs"]
mod flux_core;
#[cfg(not(inventory_verus))]
mod pricing;
#[cfg(not(inventory_verus))]
pub use pricing::{RdsOfferQuery, RdsPriceAuthority, RdsPriceError};

#[cfg(any(test, kani, inventory_verus))]
impl RdsRates {
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn resolved(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
            #[cfg(not(inventory_verus))]
            alternative_rate_per_unit: None,
            #[cfg(not(inventory_verus))]
            authority: None,
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn resolved_with_alternative(
        rate_per_unit: i128,
        alternative_rate_per_unit: i128,
    ) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
            alternative_rate_per_unit: Some(alternative_rate_per_unit),
            authority: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidObservation,
    InvalidBinding,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn rate_per_unit_spec(rates: RdsRates) -> Option<i128> {
        rates.rate_per_unit
    }

    pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced {
                monthly_savings: cost,
            }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn priced_gate_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
        threshold: i128,
    ) -> Classification {
        if ev.age_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidAge)
        } else if ev.quantity != 1 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if policy.retention_days < 0 || threshold < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            match rate_per_unit_spec(rates) {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(rate) => {
                    if rate < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    } else {
                        let product = ev.quantity as int * rate as int;
                        if product < i128::MIN as int || product > i128::MAX as int {
                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                        } else if ev.age_days < policy.retention_days {
                            Classification::NotEligible
                        } else {
                            threshold_classification_spec(product as i128, threshold)
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_zero_connection_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        if policy.retention_days < 0 || policy.lookback_days <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if !ev.connections_observed || ev.lookback_days < policy.lookback_days {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if ev.connections < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        } else if ev.connections != 0 {
            Classification::NotEligible
        } else {
            priced_gate_spec(ev, policy, rates, policy.zero_connection_threshold)
        }
    }

    pub open spec fn classify_low_cpu_spec(
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        if policy.retention_days < 0 || policy.lookback_days <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if !ev.cpu_observed || !ev.memory_observed || ev.lookback_days < policy.lookback_days {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if ev.cpu_p95_pct < 0
            || ev.cpu_p95_pct > 100
            || ev.memory_p95_used_pct < 0
            || ev.memory_p95_used_pct > 100
        {
            Classification::NotAssessed(NotAssessedReason::InvalidObservation)
        } else if policy.cpu_p95_pct_threshold < 0
            || policy.cpu_p95_pct_threshold > 100
            || policy.memory_p95_used_pct_limit < 0
            || policy.memory_p95_used_pct_limit > 100
        {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if ev.cpu_p95_pct > policy.cpu_p95_pct_threshold
            || ev.memory_p95_used_pct > policy.memory_p95_used_pct_limit
        {
            Classification::NotEligible
        } else {
            priced_gate_spec(ev, policy, rates, policy.low_cpu_threshold)
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: RdsEvidence,
        policy: RdsPolicy,
        rates: RdsRates,
    ) -> Classification {
        match check {
            CheckId::ZeroConnectionInstance => classify_zero_connection_spec(ev, policy, rates),
            CheckId::LowCpuMemoryHeadroom => classify_low_cpu_spec(ev, policy, rates),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl RdsBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsInput {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsResult {
    pub binding: RdsBinding,
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsRequest {
    pub inputs: Vec<RdsInput>,
    pub rates: RdsRates,
    pub policy: RdsPolicy,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsAssessment {
    items: Vec<RdsResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<RdsResult>,
}

#[cfg(not(inventory_verus))]
impl RdsAssessment {
    pub fn items(&self) -> &[RdsResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[RdsResult] {
        &self.publication
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == classify_spec(check, ev, policy, rates),
    ))]
pub fn classify(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
) -> Classification {
    #[cfg(not(inventory_verus))]
    {
        if rates.authority.is_some() {
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        } else {
            classify_with_eligibility(check, ev, policy, rates)
        }
    }
    #[cfg(inventory_verus)]
    classify_impl(check, ev, policy, rates)
}

#[cfg(not(inventory_verus))]
fn classify_with_eligibility(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
) -> Classification {
    if !ev.instance_state_observed || !ev.role_observed || !ev.reservation_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if !ev.instance_running || ev.role != RdsRole::Primary || ev.reservation_covered {
        return Classification::NotEligible;
    }
    if check != CheckId::LowCpuMemoryHeadroom {
        return classify_impl(check, ev, policy, rates);
    }
    let mut evidence_only_rates = rates.clone();
    evidence_only_rates.rate_per_unit = Some(0);
    evidence_only_rates.alternative_rate_per_unit = None;
    match classify_impl(check, ev, policy, evidence_only_rates) {
        Classification::NotAssessed(reason) => return Classification::NotAssessed(reason),
        Classification::NotEligible => return Classification::NotEligible,
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {}
    }
    if ev.alternative_instance_class_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::InvalidBinding);
    }
    let alternative_rate = rates
        .alternative_rate_per_unit
        .or_else(|| rates.authority.as_ref()?.alternative_monthly_usd_micros());
    let Some(alternative_rate) = alternative_rate else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    if alternative_rate < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let baseline = match rates.rate_per_unit {
        Some(value) if value >= 0 => value,
        Some(_) => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
    };
    if alternative_rate >= baseline {
        return Classification::NotEligible;
    }
    let mut unthresholded_policy = policy;
    unthresholded_policy.low_cpu_threshold = 0;
    match classify_impl(check, ev, unthresholded_policy, rates.clone()) {
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            let Some(delta) = baseline.checked_sub(alternative_rate) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            threshold_classification(delta, policy.low_cpu_threshold)
        }
        other => other,
    }
}

#[cfg(not(inventory_verus))]
fn classify_for_resource(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
    resource: &ResourceKey,
) -> Classification {
    if check == CheckId::LowCpuMemoryHeadroom && rates.authority.is_some() {
        let Some(instance_class_digest) = ev.instance_class_digest else {
            return Classification::NotAssessed(NotAssessedReason::MissingObservation);
        };
        if !rates.applies_to_instance_class(
            resource,
            &instance_class_digest,
            ev.alternative_instance_class_digest,
        ) {
            return Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
    }
    let classification = classify_with_eligibility(check, ev, policy, rates.clone());
    if rates.authority.is_some()
        && !rates.applies_to(resource)
        && matches!(
            classification,
            Classification::Priced { .. } | Classification::BelowThreshold { .. }
        )
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidBinding);
    }
    classification
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
fn classify_impl(
    check: CheckId,
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
) -> Classification {
    let result = match check {
        CheckId::ZeroConnectionInstance => classify_zero_connection(ev, policy, rates),
        CheckId::LowCpuMemoryHeadroom => classify_low_cpu(ev, policy, rates),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_zero_connection_spec(ev, policy, rates),
))]
fn classify_zero_connection(ev: RdsEvidence, policy: RdsPolicy, rates: RdsRates) -> Classification {
    if policy.retention_days < 0 || policy.lookback_days <= 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if !flux_core::zero_connection_window_observed(
        ev.connections_observed,
        ev.lookback_days,
        policy.lookback_days,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if ev.connections < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if flux_core::connections_nonzero(ev.connections) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotEligible == classify_zero_connection_spec(ev, policy, rates));
        }
        Classification::NotEligible
    } else {
        let result = priced_gate(ev, policy, rates, policy.zero_connection_threshold);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == classify_zero_connection_spec(ev, policy, rates));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_low_cpu_spec(ev, policy, rates),
))]
fn classify_low_cpu(ev: RdsEvidence, policy: RdsPolicy, rates: RdsRates) -> Classification {
    if policy.retention_days < 0 || policy.lookback_days <= 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if !flux_core::low_cpu_memory_window_observed(
        ev.cpu_observed && ev.memory_observed,
        ev.lookback_days,
        policy.lookback_days,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else if !flux_core::cpu_memory_percentages_valid(ev.cpu_p95_pct, ev.memory_p95_used_pct) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    } else if policy.cpu_p95_pct_threshold < 0
        || policy.cpu_p95_pct_threshold > 100
        || policy.memory_p95_used_pct_limit < 0
        || policy.memory_p95_used_pct_limit > 100
    {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if flux_core::cpu_memory_is_active(
        ev.cpu_p95_pct,
        ev.memory_p95_used_pct,
        policy.cpu_p95_pct_threshold,
        policy.memory_p95_used_pct_limit,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(Classification::NotEligible == classify_low_cpu_spec(ev, policy, rates));
        }
        Classification::NotEligible
    } else {
        let result = priced_gate(ev, policy, rates, policy.low_cpu_threshold);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == classify_low_cpu_spec(ev, policy, rates));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: RdsEvidence,
    policy: RdsPolicy,
    rates: RdsRates,
    threshold: i128,
) -> Classification {
    let result = if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if !flux_core::single_instance_month_quantity(ev.quantity) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match rates.rate_per_unit {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) => match ev.quantity.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(monthly_cost) => {
                    if ev.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification(monthly_cost, threshold)
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(ev, policy, rates, threshold)) by {
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
    left.connections_observed != right.connections_observed
        || left.lookback_days != right.lookback_days
        || left.connections != right.connections
        || left.cpu_observed != right.cpu_observed
        || left.cpu_p95_pct != right.cpu_p95_pct
        || left.memory_observed != right.memory_observed
        || left.memory_p95_used_pct != right.memory_p95_used_pct
        || left.quantity != right.quantity
        || left.age_days != right.age_days
),))]
pub(crate) fn evidence_conflicts(left: RdsEvidence, right: RdsEvidence) -> bool {
    let base_conflict = left.connections_observed != right.connections_observed
        || left.lookback_days != right.lookback_days
        || left.connections != right.connections
        || left.cpu_observed != right.cpu_observed
        || left.cpu_p95_pct != right.cpu_p95_pct
        || left.memory_observed != right.memory_observed
        || left.memory_p95_used_pct != right.memory_p95_used_pct
        || left.quantity != right.quantity
        || left.age_days != right.age_days;
    #[cfg(not(inventory_verus))]
    {
        base_conflict
            || left.instance_state_observed != right.instance_state_observed
            || left.instance_running != right.instance_running
            || left.role_observed != right.role_observed
            || left.role != right.role
            || left.alternative_instance_class_digest != right.alternative_instance_class_digest
            || left.instance_class_digest != right.instance_class_digest
            || left.reservation_observed != right.reservation_observed
            || left.reservation_covered != right.reservation_covered
    }
    #[cfg(inventory_verus)]
    {
        base_conflict
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if flux_core::positive_cost_meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold));
    }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct BatchBindingState {
    authentic: bool,
    conflicted: bool,
}

#[cfg(not(inventory_verus))]
fn evidence_order_key(
    evidence: RdsEvidence,
) -> (bool, i128, i128, bool, i128, bool, i128, i128, i128) {
    (
        evidence.connections_observed,
        evidence.lookback_days,
        evidence.connections,
        evidence.cpu_observed,
        evidence.cpu_p95_pct,
        evidence.memory_observed,
        evidence.memory_p95_used_pct,
        evidence.quantity,
        evidence.age_days,
    )
}
#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[RdsInput],
    policy: RdsPolicy,
    rates: RdsRates,
) -> Vec<RdsResult> {
    let mut results: Vec<RdsResult> = Vec::new();
    let mut binding_states: Vec<BatchBindingState> = Vec::new();
    for input in inputs {
        let scoped_classification = classify_for_resource(
            input.check,
            input.evidence,
            policy,
            rates.clone(),
            &input.binding.resource,
        );
        let mut result = RdsResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: scoped_classification,
        };
        let is_instance = input.binding.resource.kind.as_str() == "AWS::RDS::DBInstance";
        let rate_scope_valid = rates.applies_to(&input.binding.resource);
        let binding_valid = is_instance && finding_for_result(view, &result).is_some();
        if !is_instance || (rates.authority.is_some() && !rate_scope_valid) || !binding_valid {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, state)) =
            results
                .iter_mut()
                .zip(binding_states.iter_mut())
                .find(|(existing, _)| {
                    existing.check == input.check
                        && existing.binding.resource == input.binding.resource
                        && existing.binding.source == input.binding.source
                        && existing.binding.stable_id == input.binding.stable_id
                })
        {
            if !state.conflicted {
                if binding_valid && !state.authentic {
                    *existing = result;
                    state.authentic = true;
                } else if binding_valid
                    && state.authentic
                    && evidence_conflicts(existing.evidence, result.evidence)
                {
                    if evidence_order_key(result.evidence) < evidence_order_key(existing.evidence) {
                        existing.evidence = result.evidence;
                    }
                    existing.classification =
                        Classification::NotAssessed(NotAssessedReason::InvalidBinding);
                    state.authentic = false;
                    state.conflicted = true;
                }
            }
            continue;
        }
        results.push(result);
        binding_states.push(BatchBindingState {
            authentic: binding_valid,
            conflicted: false,
        });
    }
    results
}

#[cfg(not(inventory_verus))]
pub fn assess_rds(view: &AssessmentView<'_>, request: &RdsRequest) -> RdsAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates.clone());
    // One instance-month is priced per resource. The largest saving wins and equal savings
    // resolve to the smallest check id, so the published outcome ignores input order.
    let mut publication: Vec<(i128, RdsResult)> = Vec::new();
    for item in &items {
        let Classification::Priced { monthly_savings } = item.classification else {
            continue;
        };
        if let Some((savings, published)) = publication
            .iter_mut()
            .find(|(_, published)| published.binding.resource == item.binding.resource)
        {
            let candidate = (monthly_savings, std::cmp::Reverse(item.check.as_str()));
            let current = (*savings, std::cmp::Reverse(published.check.as_str()));
            if candidate > current {
                *savings = monthly_savings;
                *published = item.clone();
            }
        } else {
            publication.push((monthly_savings, item.clone()));
        }
    }
    let priced_total_monthly_savings = publication
        .iter()
        .fold(0i128, |total, (savings, _)| total.saturating_add(*savings));
    RdsAssessment {
        items,
        priced_total_monthly_savings,
        publication: publication.into_iter().map(|(_, result)| result).collect(),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
fn outcome_from_classification(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { monthly_savings } => SavingsOutcome::Priced {
            monthly_savings_micros: monthly_savings,
        },
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
    }
}

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                monthly_savings_micros,
            } if monthly_savings_micros > 0 => Some(monthly_savings_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced { .. }
            | SavingsOutcome::NotEligible
            | SavingsOutcome::BelowThreshold => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &RdsResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &RdsResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_evidence_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(finding)
}

#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
        .filter(|result| {
            !matches!(result.classification, Classification::Priced { .. })
                || assessment.publication.contains(result)
        })
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_classification(result.classification),
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{:06}", fraction)
    }
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0 => Err(SavingsInputError::InvalidAmount),
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } => Ok(Some(format_priced_amount(monthly_savings_micros))),
        SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &RdsAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_classification(result.classification);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    if matches!(actual_outcome, SavingsOutcome::Priced { .. })
        && !assessment.publication.contains(result)
    {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &RdsAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wrds01/tests.rs");
    mod consumer_tests {
        include!("wrds01/consumer_tests.rs");
    }
}
