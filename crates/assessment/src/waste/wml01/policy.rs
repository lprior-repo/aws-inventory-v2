use super::decision::{CheckId, ELIGIBLE_KIND, OBSERVATION_DAYS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceSource {
    SageMakerEndpointConfiguration,
    CloudWatchDailyInvocations,
    CloudWatchDailyP95Concurrency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    ZeroInvocationsForCompleteWindow,
    MinimumExceedsP95DerivedRequiredMinimum,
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
    pub observation_days: usize,
    pub required_fields: &'static [&'static str],
    pub exclusions: &'static [&'static str],
    pub remediation: &'static str,
}

const IDLE_SOURCES: &[EvidenceSource] = &[
    EvidenceSource::SageMakerEndpointConfiguration,
    EvidenceSource::CloudWatchDailyInvocations,
];
const OVERSIZED_SOURCES: &[EvidenceSource] = &[
    EvidenceSource::SageMakerEndpointConfiguration,
    EvidenceSource::CloudWatchDailyP95Concurrency,
];
const EXCLUSIONS: &[&str] = &[
    "owner-approved standby endpoints",
    "configured SLO or failover minimum capacity",
    "incomplete 30-day observations",
];
const IDLE_REQUIRED: &[&str] = &[
    "deployed SageMaker endpoint identity",
    "complete 30-day daily invocation observations",
    "confirmed absence of a standby owner",
    "paired synthetic/catalog baseline and alternative quote",
];
const OVERSIZED_REQUIRED: &[&str] = &[
    "deployed SageMaker endpoint identity and configured minimum replicas",
    "complete 30-day p95 concurrent-request samples",
    "paired synthetic/catalog baseline and alternative quote",
    "SLO/failover capacity floor excluded from reducible replicas",
];

pub const POLICIES: &[PolicySpec] = &[
    PolicySpec {
        id: CheckId::IdleEndpoint,
        finding_rule_id: b"ml.idle_sagemaker_endpoint",
        eligible_kind: ELIGIBLE_KIND,
        evidence_sources: IDLE_SOURCES,
        signal: Signal::ZeroInvocationsForCompleteWindow,
        signal_unit: "invocations per endpoint-day",
        pricing_unit: "paired avoidable delta per replica-hour",
        observation_days: OBSERVATION_DAYS,
        required_fields: IDLE_REQUIRED,
        exclusions: EXCLUSIONS,
        remediation: "Owner reviews scaling to zero or scheduling under the endpoint SLO.",
    },
    PolicySpec {
        id: CheckId::OversizedInferenceMinimum,
        finding_rule_id: b"ml.oversized_inference_minimum",
        eligible_kind: ELIGIBLE_KIND,
        evidence_sources: OVERSIZED_SOURCES,
        signal: Signal::MinimumExceedsP95DerivedRequiredMinimum,
        signal_unit: "concurrent requests and replicas",
        pricing_unit: "paired avoidable delta per replica-hour",
        observation_days: OBSERVATION_DAYS,
        required_fields: OVERSIZED_REQUIRED,
        exclusions: EXCLUSIONS,
        remediation: "Owner load-tests a replica minimum reduction outside the SLO/failover floor.",
    },
];
