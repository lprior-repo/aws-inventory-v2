//! Stable reviewable policy metadata. Cost decisions remain in the pure core.
use super::decision::{
    CheckId, ELIGIBLE_KIND, MAX_OVERSIZED_INVOCATIONS_PER_MINUTE, MIN_LOOKBACK_MINUTES,
    MIN_OVERSIZED_SAVINGS_MICROS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceSource {
    SageMakerEndpointConfiguration,
    CloudWatchInvocationMetric,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    ZeroInvocationsPerMinute,
    NonzeroAtMostInvocationsPerMinute(i128),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub finding_rule_id: &'static [u8],
    pub eligible_kind: &'static str,
    pub evidence_sources: &'static [EvidenceSource],
    pub signal: Signal,
    pub signal_unit: &'static str,
    pub pricing_unit: &'static str,
    pub minimum_lookback_minutes: i128,
    /// USD micros for the assessment period; callers cannot lower this floor.
    pub minimum_savings_micros: i128,
    pub required_fields: &'static [&'static str],
    pub exclusions: &'static [&'static str],
    pub remediation: &'static str,
}

const SOURCES: &[EvidenceSource] = &[
    EvidenceSource::SageMakerEndpointConfiguration,
    EvidenceSource::CloudWatchInvocationMetric,
];
const REQUIRED: &[&str] = &[
    "deployed endpoint identity",
    "assessment period",
    "endpoint configuration and instance type",
    "CloudWatch invocation observations",
    "complete dependent-resource scope observation",
    "complete 7-day observation interval",
    "AWS partition and region",
    "current finding and selected evidence provenance",
    "observed on-demand instance-hours quantity",
    "observed on-demand instance line in current period",
    "current on-demand hourly price line",
];
const EXCLUSIONS: &[&str] = &[
    "incomplete or short lookback",
    "missing endpoint/config or meter evidence",
    "missing or incomplete dependent-resource scope",
    "partial deployment, unknown instance count, or unknown instance type",
    "protected or retained endpoint",
];

pub const POLICIES: &[PolicySpec] = &[
    PolicySpec {
        id: CheckId::IdleEndpoint,
        finding_rule_id: b"wml01.idle_endpoint",
        eligible_kind: ELIGIBLE_KIND,
        evidence_sources: SOURCES,
        signal: Signal::ZeroInvocationsPerMinute,
        signal_unit: "invocations per minute",
        pricing_unit: "USD per observed instance-hour; quantity cannot exceed the aligned observation interval",
        minimum_lookback_minutes: MIN_LOOKBACK_MINUTES,
        minimum_savings_micros: 0,
        required_fields: REQUIRED,
        exclusions: EXCLUSIONS,
        remediation: "Review endpoint dependencies, traffic routing, and retention before stopping or deleting.",
    },
    PolicySpec {
        id: CheckId::OversizedInferenceMinimum,
        finding_rule_id: b"wml01.oversized_inference_min",
        eligible_kind: ELIGIBLE_KIND,
        evidence_sources: SOURCES,
        signal: Signal::NonzeroAtMostInvocationsPerMinute(MAX_OVERSIZED_INVOCATIONS_PER_MINUTE),
        signal_unit: "invocations per minute",
        pricing_unit: "USD per removed observed instance-hour; quantity cannot exceed the aligned observation interval",
        minimum_lookback_minutes: MIN_LOOKBACK_MINUTES,
        minimum_savings_micros: MIN_OVERSIZED_SAVINGS_MICROS,
        required_fields: REQUIRED,
        exclusions: EXCLUSIONS,
        remediation: "Review per-instance utilization and availability requirements before reducing endpoint capacity.",
    },
];
