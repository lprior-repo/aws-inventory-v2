
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wml05/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnusedInferenceComponent,
    OverprovisionedVectorCapacity,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedInferenceComponent => "wml05.unused_inference_component",
            CheckId::OverprovisionedVectorCapacity => "wml05.overprovisioned_vector_capacity",
        }
    }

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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    InferenceComponent,
    VectorIndex,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlEvidence {
    pub resource_kind: ResourceKind,
    pub invocations_observed: bool,
    pub invocation_count: i128,
    pub utilization_observed: bool,
    pub utilization_pct: i128,
    pub quantity: i128,
    pub lookback_days: i128,
    pub age_days: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlPolicy {
    pub component_threshold: i128,
    pub vector_threshold: i128,
    pub min_lookback_days: i128,
    pub retention_days: i128,
    pub overprovision_ceiling_pct: i128,
}

#[cfg(any(test, kani, inventory_verus))]
impl WmlPolicy {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WmlRates {
    rate_per_unit: Option<i128>,
}

impl WmlRates {
    #[cfg(not(inventory_verus))]
    pub const fn unsupported() -> Self {
        Self {
            rate_per_unit: None,
        }
    }

    #[cfg(any(test, kani))]
    pub const fn test_rate(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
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
    InvalidLookback,
    InvalidPolicy,
    InvalidBinding,
    MissingRate,
    MissingObservation,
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

#[cfg(not(inventory_verus))]
fn wml_payload_reference(
    binding: &WmlBinding,
    check: CheckId,
    evidence: WmlEvidence,
) -> EvidenceReference {
    fn hash_field(hasher: &mut blake3::Hasher, field: &[u8]) {
        let length = u64::try_from(field.len()).unwrap_or(u64::MAX);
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlInput {
    pub binding: WmlBinding,
    pub check: CheckId,
    pub evidence: WmlEvidence,
}

#[cfg(not(inventory_verus))]
impl WmlInput {
    pub fn from_captured(mut binding: WmlBinding, check: CheckId, evidence: WmlEvidence) -> Self {
        binding.evidence_reference = wml_payload_reference(&binding, check, evidence);
        Self {
            binding,
            check,
            evidence,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlResult {
    pub binding: WmlBinding,
    pub check: CheckId,
    pub evidence: WmlEvidence,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlRequest {
    pub inputs: Vec<WmlInput>,
    pub rates: WmlRates,
    pub policy: WmlPolicy,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WmlAssessment {
    items: Vec<WmlResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<WmlResult>,
}

#[cfg(not(inventory_verus))]
impl WmlAssessment {
    pub fn items(&self) -> &[WmlResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[WmlResult] {
        &self.publication
    }
}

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
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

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
