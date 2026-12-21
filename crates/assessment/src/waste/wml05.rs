//! wml05 — ML waste checks: unused inference component and overprovisioned
//! vector capacity.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: a catalog-resolved per-unit rate and the proven monthly billable
//! quantity (instance-hours for inference components, capacity-unit-months for
//! vector indexes). No ML catalog binding is currently available in captured
//! evidence, so production requests remain explicitly unpriced. Missing
//! required evidence yields
//! [`Classification::NotAssessed`], never a zero or a savings claim. A hygiene
//! flag alone (zero invocations, low utilization) never produces a billing
//! claim without a proven quantity and resolved rate.
//!
//! Each check ID is isolated: an inference component only ever matches the
//! unused-component check, a vector index only the overprovisioned-capacity
//! check, and only that ID's evidence and priced component are emitted. An
//! observation interval shorter than the policy lookback is insufficient
//! evidence, and retention (idle age below the configured days) blocks cleanup
//! guidance for both IDs.
//!
//! Production-facing projection: `recommendations` joins each assessed result
//! to the real evidence `FindingView` for its full resource key, account,
//! source, stable identity and exact observation. It produces a
//! [`wml05::SavingsRecommendation`] carrying that bound evidence.
//! `current_recommendations` restricts the join to the current (non-historical)
//! sections of a view, so historical recommendations are never priced. Amounts
//! stay `None` unless the check actually priced the subject with a proven
//! quantity and resolved rate; the existing report::csv::savings consumer
//! gates them behind cost consent.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per ML waste signal.
#[path = "wml05/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// SageMaker inference component with a proven zero-invocation interval.
    UnusedInferenceComponent,
    /// Vector index whose proven demand is far below its provisioned capacity.
    OverprovisionedVectorCapacity,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedInferenceComponent => "wml05.unused_inference_component",
            CheckId::OverprovisionedVectorCapacity => "wml05.overprovisioned_vector_capacity",
        }
    }

    /// AWS source and billable unit described by the check.
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnusedInferenceComponent => (
                "sagemaker:DescribeInferenceComponent+CloudWatch",
                "instance-hour",
            ),
            CheckId::OverprovisionedVectorCapacity => (
                "cloudwatch:ContainerInsights+DescribeIndex",
                "capacity-unit-month",
            ),
        }
    }
}

/// Resource kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    InferenceComponent,
    VectorIndex,
}

/// Proven per-subject evidence. Absent observations are never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlEvidence {
    pub resource_kind: ResourceKind,
    /// Whether a CloudWatch invocation interval was available.
    pub invocations_observed: bool,
    /// Observed invocation count over the lookback (meaningful only when
    /// `invocations_observed`).
    pub invocation_count: i128,
    /// Whether a capacity-utilization observation was available.
    pub utilization_observed: bool,
    /// Observed utilization percent 0..=100 (meaningful only when
    /// `utilization_observed`).
    pub utilization_pct: i128,
    /// Proven monthly billable quantity: instance-hours for inference
    /// components and capacity-unit-months for vector indexes.
    pub quantity: i128,
    /// Proven length in days of the observation interval.
    pub lookback_days: i128,
    /// Proven age in days of the unused/overprovisioned state.
    pub age_days: i128,
}

/// Policy knobs: monthly cost gates per check, the minimum observation
/// interval, the overprovision ceiling and the idle-age lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlPolicy {
    pub component_threshold: i128,
    pub vector_threshold: i128,
    /// Minimum observation interval in days before a zero/low signal counts.
    pub min_lookback_days: i128,
    /// Minimum idle age in days before cleanup guidance applies.
    pub retention_days: i128,
    /// Utilization percent at or above which capacity is not overprovisioned.
    pub overprovision_ceiling_pct: i128,
}

#[cfg(any(test, kani, inventory_verus))]
impl WmlPolicy {
    /// Conservative starting policy: monthly cost gates of 10 for components
    /// and 24 for vector capacity, a 14-day minimum lookback, a 30-day idle
    /// lookback and a 20% overprovision ceiling.
    pub const fn default_policy() -> Self {
        Self {
            component_threshold: 10,
            vector_threshold: 24,
            min_lookback_days: 14,
            retention_days: 30,
            overprovision_ceiling_pct: 20,
        }
    }
}

/// Catalog rate for the evidence unit. `None` means unsupported or unresolved —
/// the subject is not-assessed rather than priced at a guess. Current production
/// callers can only construct this unsupported state; scalar rates are confined
/// to policy tests and Verus witnesses. Component quantity is
/// monthly instance-hours and vector quantity is monthly capacity-unit-months,
/// so each product is a monthly cost rather than a hygiene-flag billing claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlRates {
    rate_per_unit: Option<i128>,
}

impl WmlRates {
    /// No catalog-backed ML quote is available for the current evidence shape.
    /// This explicit state prevents a scalar supplied by a caller from being
    /// treated as an authoritative USD rate.
    #[cfg(not(inventory_verus))]
    pub const fn unsupported() -> Self {
        Self {
            rate_per_unit: None,
        }
    }

    /// Synthetic arithmetic fixture for policy-only tests.
    /// Never accepts production pricing evidence; runtime callers have no
    /// constructor for a resolved scalar rate.
    #[cfg(any(test, kani))]
    pub const fn test_rate(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidObservation,
    InvalidLookback,
    InvalidPolicy,
    InvalidBinding,
    MissingRate,
    MissingObservation,
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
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
    impl WmlRates {
        pub fn unsupported() -> (result: Self)
            ensures rate_per_unit_spec(result) == None,
        {
            let result = Self { rate_per_unit: None };
            proof! {
                assert(rate_per_unit_spec(result) == None) by {
                    reveal(rate_per_unit_spec);
                }
            }
            result
        }

        pub fn test_rate(rate_per_unit: i128) -> (result: Self)
            ensures rate_per_unit_spec(result) == Some(rate_per_unit),
        {
            let result = Self { rate_per_unit: Some(rate_per_unit) };
            proof! {
                assert(rate_per_unit_spec(result) == Some(rate_per_unit)) by {
                    reveal(rate_per_unit_spec);
                }
            }
            result
        }
    }

    pub closed spec fn rate_per_unit_spec(rates: WmlRates) -> Option<i128> {
        rates.rate_per_unit
    }

    pub open spec fn policy_valid_spec(policy: WmlPolicy, threshold: i128) -> bool {
        policy.retention_days >= 0
            && policy.min_lookback_days >= 0
            && policy.overprovision_ceiling_pct >= 0
            && policy.overprovision_ceiling_pct <= 100
            && threshold >= 0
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
        ev: WmlEvidence,
        policy: WmlPolicy,
        rates: WmlRates,
        threshold: i128,
    ) -> Classification {
        if ev.age_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidAge)
        } else if ev.quantity < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if !policy_valid_spec(policy, threshold) {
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

    pub open spec fn classify_component_spec(
        ev: WmlEvidence,
        policy: WmlPolicy,
        rates: WmlRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::InferenceComponent => {
                if !ev.invocations_observed {
                    Classification::NotAssessed(NotAssessedReason::MissingObservation)
                } else if ev.invocation_count < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                } else if ev.invocation_count != 0 {
                    Classification::NotEligible
                } else if ev.lookback_days < policy.min_lookback_days {
                    Classification::NotAssessed(NotAssessedReason::InvalidLookback)
                } else {
                    priced_gate_spec(ev, policy, rates, policy.component_threshold)
                }
            }
            ResourceKind::VectorIndex => Classification::NotEligible,
        }
    }

    pub open spec fn classify_vector_spec(
        ev: WmlEvidence,
        policy: WmlPolicy,
        rates: WmlRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::VectorIndex => {
                if !ev.utilization_observed {
                    Classification::NotAssessed(NotAssessedReason::MissingObservation)
                } else if ev.utilization_pct < 0 || ev.utilization_pct > 100 {
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                } else if policy.overprovision_ceiling_pct < 0
                    || policy.overprovision_ceiling_pct > 100
                {
                    Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                } else if ev.utilization_pct >= policy.overprovision_ceiling_pct {
                    Classification::NotEligible
                } else if ev.lookback_days < policy.min_lookback_days {
                    Classification::NotAssessed(NotAssessedReason::InvalidLookback)
                } else {
                    priced_gate_spec(ev, policy, rates, policy.vector_threshold)
                }
            }
            ResourceKind::InferenceComponent => Classification::NotEligible,
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: WmlEvidence,
        policy: WmlPolicy,
        rates: WmlRates,
    ) -> Classification {
        match check {
            CheckId::UnusedInferenceComponent => classify_component_spec(ev, policy, rates),
            CheckId::OverprovisionedVectorCapacity => classify_vector_spec(ev, policy, rates),
        }
    }
}

/// Full resource and exact evidence identity bound to one assessment row.
/// `ResourceKey` equality includes account, region, kind and resource ID; the
/// assessment view separately validates the finding's account scope and source
/// link for that key.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl WmlBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
            && self.stable_id == finding.stable_id()
    }
}

#[cfg(not(inventory_verus))]
fn aws_resource_kind_matches_check(check: CheckId, kind: &str) -> bool {
    match check {
        CheckId::UnusedInferenceComponent => kind == "AWS::SageMaker::InferenceComponent",
        CheckId::OverprovisionedVectorCapacity => kind == "AWS::OpenSearch::Index",
    }
}

#[cfg(not(inventory_verus))]
fn evidence_kind_matches_check(check: CheckId, kind: ResourceKind) -> bool {
    match check {
        CheckId::UnusedInferenceComponent => kind == ResourceKind::InferenceComponent,
        CheckId::OverprovisionedVectorCapacity => kind == ResourceKind::VectorIndex,
    }
}

/// Canonical WML-specific evidence payload digest, stored in the real finding's
/// evidence reference by the producer and recomputed by every consuming request.
#[cfg(not(inventory_verus))]
fn wml_payload_reference(
    binding: &WmlBinding,
    check: CheckId,
    evidence: WmlEvidence,
) -> EvidenceReference {
    fn hash_field(hasher: &mut blake3::Hasher, field: &[u8]) {
        let length = match u64::try_from(field.len()) {
            Ok(length) => length,
            Err(_) => u64::MAX,
        };
        hasher.update(&length.to_le_bytes());
        hasher.update(field);
    }

    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory-wml05-evidence-v1");
    hash_field(&mut hasher, check.as_str().as_bytes());
    hash_field(&mut hasher, binding.resource.account.as_str().as_bytes());
    hash_field(&mut hasher, binding.resource.region.as_str().as_bytes());
    hash_field(&mut hasher, binding.resource.kind.as_str().as_bytes());
    hash_field(&mut hasher, binding.resource.id.as_str().as_bytes());
    hash_field(&mut hasher, binding.source.as_bytes());
    hasher.update(&binding.period.to_le_bytes());
    hasher.update(&[u8::from(
        evidence.resource_kind == ResourceKind::InferenceComponent,
    )]);
    hasher.update(&[u8::from(evidence.invocations_observed)]);
    hasher.update(&evidence.invocation_count.to_le_bytes());
    hasher.update(&[u8::from(evidence.utilization_observed)]);
    hasher.update(&evidence.utilization_pct.to_le_bytes());
    hasher.update(&evidence.quantity.to_le_bytes());
    hasher.update(&evidence.lookback_days.to_le_bytes());
    hasher.update(&evidence.age_days.to_le_bytes());
    EvidenceReference::from_bytes(*hasher.finalize().as_bytes())
}

/// One bound subject/check input row.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlInput {
    pub binding: WmlBinding,
    pub check: CheckId,
    pub evidence: WmlEvidence,
}

#[cfg(not(inventory_verus))]
impl WmlInput {
    /// Capture parsed immutable WML evidence and bind every metric to the
    /// evidence reference that the producer stores on the current finding.
    pub fn from_captured(mut binding: WmlBinding, check: CheckId, evidence: WmlEvidence) -> Self {
        binding.evidence_reference = wml_payload_reference(&binding, check, evidence);
        Self {
            binding,
            check,
            evidence,
        }
    }
}

/// One bound subject/check result carrying its evidence and outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlResult {
    pub binding: WmlBinding,
    pub check: CheckId,
    pub evidence: WmlEvidence,
    pub classification: Classification,
}

/// Request consumed by the assessment boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlRequest {
    pub inputs: Vec<WmlInput>,
    pub rates: WmlRates,
    pub policy: WmlPolicy,
}

/// Published assessment boundary output.
///
/// Its state is private: consumers read it through accessors and must obtain it
/// from [`assess_wml`], so a projection cannot mint a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlAssessment {
    items: Vec<WmlResult>,
    priced_total_monthly_savings: i128,
    /// Only priced results are published; unpriced reasons are never savings.
    publication: Vec<WmlResult>,
}

#[cfg(not(inventory_verus))]
impl WmlAssessment {
    /// All assessed subject/check results, including explicit unpriced reasons.
    pub fn items(&self) -> &[WmlResult] {
        &self.items
    }

    /// Sum of the authentic priced components, or zero when no savings are
    /// publishable. Aggregate overflow is reported explicitly as
    /// `ArithmeticOverflow` on every formerly priced item.
    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    /// Only the priced results eligible for publication.
    pub fn publication(&self) -> &[WmlResult] {
        &self.publication
    }
}

/// Classify one subject against one check. Active counterexamples return
/// `NotEligible`; required evidence is validated before the lookback or
/// retention can exclude, so an unobserved interval or unresolved rate remains
/// `NotAssessed`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
pub fn classify(
    check: CheckId,
    ev: WmlEvidence,
    policy: WmlPolicy,
    rates: WmlRates,
) -> Classification {
    let result = match check {
        CheckId::UnusedInferenceComponent => classify_component(ev, policy, rates),
        CheckId::OverprovisionedVectorCapacity => classify_vector(ev, policy, rates),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_component_spec);
            reveal(classify_vector_spec);
            reveal(priced_gate_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_component_spec(ev, policy, rates),
))]
fn classify_component(ev: WmlEvidence, policy: WmlPolicy, rates: WmlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::InferenceComponent => {
            if !ev.invocations_observed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::MissingObservation)
                            == classify_component_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_component_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.invocation_count < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                            == classify_component_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_component_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if flux_core::component_is_active(ev.invocations_observed, ev.invocation_count) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotEligible == classify_component_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_component_spec);
                    }
                }
                Classification::NotEligible
            } else if ev.lookback_days < policy.min_lookback_days {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
                            == classify_component_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_component_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                let result = priced_gate(ev, policy, rates, policy.component_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(ev.lookback_days >= policy.min_lookback_days) by {};
                    assert(result == classify_component_spec(ev, policy, rates)) by {
                        reveal(classify_component_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::VectorIndex => {
            #[cfg(inventory_verus)]
            proof! {
                assert(
                    Classification::NotEligible == classify_component_spec(ev, policy, rates)
                ) by {
                    reveal(classify_component_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_vector_spec(ev, policy, rates),
))]
fn classify_vector(ev: WmlEvidence, policy: WmlPolicy, rates: WmlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::VectorIndex => {
            if !ev.utilization_observed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::MissingObservation)
                            == classify_vector_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_vector_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.utilization_pct < 0 || ev.utilization_pct > 100 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                            == classify_vector_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_vector_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if policy.overprovision_ceiling_pct < 0 || policy.overprovision_ceiling_pct > 100
            {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                            == classify_vector_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_vector_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if flux_core::vector_at_or_above_ceiling(
                ev.utilization_observed,
                ev.utilization_pct,
                policy.overprovision_ceiling_pct,
            ) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotEligible == classify_vector_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_vector_spec);
                    }
                }
                Classification::NotEligible
            } else if ev.lookback_days < policy.min_lookback_days {
                #[cfg(inventory_verus)]
                proof! {
                    assert(
                        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
                            == classify_vector_spec(ev, policy, rates)
                    ) by {
                        reveal(classify_vector_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            } else {
                let result = priced_gate(ev, policy, rates, policy.vector_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == classify_vector_spec(ev, policy, rates)) by {
                        reveal(classify_vector_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::InferenceComponent => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_vector_spec(ev, policy, rates)) by {
                    reveal(classify_vector_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: WmlEvidence,
    policy: WmlPolicy,
    rates: WmlRates,
    threshold: i128,
) -> Classification {
    let result = if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if ev.quantity < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0
        || policy.min_lookback_days < 0
        || policy.overprovision_ceiling_pct < 0
        || policy.overprovision_ceiling_pct > 100
        || threshold < 0
    {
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

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero into a savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if flux_core::priced_at_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

/// Evaluate a batch of inputs against the authoritative current view,
/// validating each binding before deduplicating by full resource, check, source
/// and stable identity. The first authentic observation wins, and an invalid
/// duplicate cannot suppress a later authentic one. Without an authentic
/// observation, the first invalid result is retained. The same bare ID in
/// another account or source is distinct. A priced, below-threshold, or
/// rate-unresolved result whose identity or observation does not exactly match
/// that view is invalid-binding and never reaches publication totals.
#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[WmlInput],
    policy: WmlPolicy,
    rates: WmlRates,
) -> Vec<WmlResult> {
    let mut results: Vec<WmlResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let payload_matches = input.binding.evidence_reference
            == wml_payload_reference(&input.binding, input.check, input.evidence);
        let classification = if payload_matches {
            classify(input.check, input.evidence, policy, rates)
        } else {
            Classification::NotAssessed(NotAssessedReason::InvalidBinding)
        };
        let mut result = WmlResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification,
        };
        let binding_valid = payload_matches
            && aws_resource_kind_matches_check(input.check, input.binding.resource.kind.as_str())
            && evidence_kind_matches_check(input.check, input.evidence.resource_kind)
            && finding_for_result(view, &result).is_some();
        if !binding_valid {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check
                    && existing.binding.resource == input.binding.resource
                    && existing.binding.source == input.binding.source
                    && existing.binding.stable_id == input.binding.stable_id
            })
        {
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

/// Consuming boundary: validates every input against the current view before
/// evaluating publication and publishes only authentic priced items.
#[cfg(not(inventory_verus))]
pub fn assess_wml(view: &AssessmentView<'_>, request: &WmlRequest) -> WmlAssessment {
    let mut items = classify_batch(view, &request.inputs, request.policy, request.rates);
    let aggregate = items
        .iter()
        .try_fold(0i128, |total, item| match item.classification {
            Classification::Priced { monthly_savings } => total.checked_add(monthly_savings),
            _ => Some(total),
        });
    let (priced_total_monthly_savings, publication) = match aggregate {
        Some(total) => (
            total,
            items
                .iter()
                .filter(|item| matches!(item.classification, Classification::Priced { .. }))
                .cloned()
                .collect(),
        ),
        None => {
            for item in &mut items {
                if matches!(item.classification, Classification::Priced { .. }) {
                    item.classification =
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
                }
            }
            (0, Vec::new())
        }
    };
    WmlAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

/// An ML projection bound to an evidence finding.
///
/// Authentic values come from [`recommendations`] and an assessment returned by
/// [`assess_wml`]. These public fields are only a projection claim:
/// [`savings_input`] rederives the finding, outcome and amount from the private
/// assessment instead of trusting them. `NotPriced` carries an explicit unpriced
/// reason and never an amount.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

/// The projected pricing outcome. Authentic `Priced` values carry a proven,
/// strictly positive monthly savings figure; the consumer rejects nonpositive
/// or assessment-mismatched public projections.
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
    /// The resource ID from the bound finding, never a separate projection claim.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration key, matching the finding's rule.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// The selected provenance's exact evidence reference.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// The exact period the finding was observed in.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// The exact rule ID bytes the finding carries for this check.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// The positive priced component, present only for priced outcomes. Zero
    /// and negative public projections return `None`; authentic pricing requires
    /// a positive proven cost at or above the check's threshold.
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
        // Rank is section-local and can change when a finding is copied into
        // another current section. The underlying observation is the stable
        // historical identity; comparing the whole view would let that old
        // observation back in solely because its rank changed.
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &WmlResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && aws_resource_kind_matches_check(result.check, finding.resource().kind.as_str())
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &WmlResult, finding: &FindingView<'_>) -> bool {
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
    result: &WmlResult,
) -> Option<FindingView<'view>> {
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            section.is_green()
                && result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    // One current observation per full identity/source/stable ID is required;
    // its exact evidence reference and period must also match the result.
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join each assessed ML result to its exact current-view finding. Active
/// counterexamples (`NotEligible`) produce no recommendation. Priced results
/// carry their proven component; not-assessed and below-threshold results
/// retain an explicit unpriced outcome. A subject with no matching current
/// finding is skipped, never priced at a guess.
#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &WmlAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items
        .iter()
        .filter(|result| !matches!(result.classification, Classification::NotEligible))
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

/// Render the priced monthly savings as a bounded decimal string in USD
/// micros. `None` when the check did not price the subject or the public
/// projection carries a nonpositive forged outcome. The savings consumer must
/// still validate the originating assessment through [`savings_input`].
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

/// Build a report::csv::savings recommendation from an authentic ML
/// assessment and its current finding. `amount` must be the current proven
/// amount so the borrowed text outlives the input.
///
/// The assessment must come from [`assess_wml`]; its private results are
/// the sole source of the expected outcome and amount. The public recommendation
/// is only a projection claim: its finding, subject, check and outcome must all
/// match that assessment, and nonpositive priced outcomes are rejected. A
/// finding in any historical section is rejected even if an identical finding
/// also remains current; historical identity deliberately ignores section-local
/// rank changes. Unpriced outcomes are never projected.
#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &WmlAssessment,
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
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

/// Current-only recommendations for the existing report::csv::savings consumer.
/// Exact historical findings are excluded individually; a new observation with
/// the same stable subject ID remains eligible after replacing an older one.
#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &WmlAssessment,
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
use blake3;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wml05/tests.rs");
}
