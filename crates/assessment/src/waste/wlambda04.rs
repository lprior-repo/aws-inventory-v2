mod decision;

#[cfg(not(inventory_verus))]
use crate::evidence::meter::{
    MetricUnit, ResourceEligibility, ResourceScope, SampleOrigin, SeriesProvenance,
    SourceCompleteness,
};

pub use decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaEvidenceBindingError,
    LambdaPolicy, LambdaRates, NotAssessedReason, POLICY_TABLE, PolicyDescriptor, classify,
    savings_classification,
};

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaTelemetrySource {
    CorrelatedInvocationRecords,
}

#[cfg(not(inventory_verus))]
impl LambdaTelemetrySource {
    const fn evidence_source(self) -> &'static [u8] {
        match self {
            Self::CorrelatedInvocationRecords => b"aws/lambda/correlated-invocation-records",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaTelemetryMetric {
    RetryAttemptCount,
    RecursiveChainDepth,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRetryAttempt {
    pub invocation_id: String,
    pub attempt_number: u32,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaDailyTelemetrySample {
    pub day_start_ms: u64,
    pub retry_attempts: Vec<LambdaRetryAttempt>,
    pub metric_count: Option<i128>,
    pub invocation_denominator: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaTelemetryObservation {
    pub source: LambdaTelemetrySource,
    pub resource: ResourceKey,
    pub metric: LambdaTelemetryMetric,
    pub window_start_ms: u64,
    pub observed_at_ms: u64,
    pub provenance: SeriesProvenance,
    pub samples: Vec<LambdaDailyTelemetrySample>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum LambdaTelemetryError {
    #[error("finding rule or subject does not match the telemetry check")]
    WrongFinding,
    #[error("telemetry source does not match the finding")]
    WrongSource,
    #[error("telemetry resource does not match the finding")]
    WrongResource,
    #[error("telemetry metric does not match the check")]
    WrongMetric,
    #[error("telemetry unit does not match the metric")]
    WrongUnit,
    #[error("telemetry interval does not match the recorded finding period")]
    InvalidWindow,
    #[error("telemetry samples are partial or do not cover the whole period")]
    IncompleteSamples,
    #[error("telemetry event counts are invalid")]
    InvalidCounts,
    #[error("telemetry provenance does not match the finding")]
    MissingProvenance,
}

/// Billed quantities and DLQ/recursion-guard state that no production
/// collector supplies yet. Every fact is bound to the finding's function ARN,
/// region, window and the observation's evidence id; any mismatch is rejected.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaSupplementalFacts {
    pub function_arn: String,
    pub region: Region,
    pub window_start_ms: u64,
    pub evidence_id: String,
    pub dlq_async_complete: bool,
    pub recursion_guard_complete: bool,
    pub retry_gb_seconds: i128,
    pub recursive_gb_seconds: i128,
}

/// Resolves the billed AWS Lambda GB-second rate from a published quote. Any
/// mismatch (partition, region, product, currency, unit, range, date, scale or
/// ambiguity) yields an unresolved rate, which classifies as
/// `NotAssessed(MissingRate)`.
#[cfg(not(inventory_verus))]
pub fn resolve_published_rate(
    index: &PriceIndex,
    partition: Partition,
    region: &Region,
    at: PriceInstant,
) -> LambdaRates {
    let unresolved = LambdaRates::unresolved();
    if index.partition() != partition
        || index.region() != region
        || region == &Region::Global
        || at.date() > index.source_date()
    {
        return unresolved;
    }
    let mut selected = None;
    for offer in index.products() {
        let attributes = offer.dimensions();
        if !has_attribute(attributes, "servicecode", "AWSLambda")
            || !has_attribute(attributes, "group", "AWS-Lambda-Duration")
            || !has_attribute(attributes, "regionCode", region.as_str())
        {
            continue;
        }
        for (position, rate) in offer.rates().iter().enumerate() {
            if rate.term_type() != "OnDemand"
                || rate.unit() != "Lambda-GB-Second"
                || rate.amount().currency() != Currency::USD
                || !rate.effective_interval().contains_instant(at)
            {
                continue;
            }
            let Some(metadata) = offer.rate_metadata(position) else {
                return unresolved;
            };
            if !metadata.applies_to().is_empty() {
                continue;
            }
            // A scalar rate is exact only for one flat tier covering all usage.
            // A tiered offer (or a second in-effect rate) fails closed instead of
            // pricing every GB-second at one tier's rate.
            if selected.is_some() || rate.begin_range() != "0" || rate.end_range() != "Inf" {
                return unresolved;
            }
            selected = Some(rate.amount().scaled_units());
        }
    }
    match selected {
        Some(scaled) if scaled > 0 => LambdaRates::resolved(scaled),
        _ => unresolved,
    }
}

#[cfg(not(inventory_verus))]
fn has_attribute(attributes: &[(String, String)], key: &str, value: &str) -> bool {
    attributes
        .iter()
        .any(|(attribute, found)| attribute == key && found == value)
}

#[cfg(not(inventory_verus))]
fn hash_length(hasher: &mut blake3::Hasher, length: usize) -> Result<(), LambdaTelemetryError> {
    let length = u64::try_from(length).map_err(|_| LambdaTelemetryError::InvalidCounts)?;
    hasher.update(&length.to_le_bytes());
    Ok(())
}

#[cfg(not(inventory_verus))]
fn hash_series_provenance(
    hasher: &mut blake3::Hasher,
    provenance: &SeriesProvenance,
) -> Result<(), LambdaTelemetryError> {
    hash_length(hasher, provenance.source_id.len())?;
    hasher.update(provenance.source_id.as_bytes());
    hash_length(hasher, provenance.source_evidence_id.len())?;
    hasher.update(provenance.source_evidence_id.as_bytes());
    hasher.update(&[match provenance.metric_unit {
        MetricUnit::Count => 0,
        MetricUnit::Bytes => 1,
        MetricUnit::Milliseconds => 2,
        MetricUnit::Seconds => 3,
        MetricUnit::Percent => 4,
        MetricUnit::Microseconds => 5,
        MetricUnit::Kilobytes => 6,
        MetricUnit::Megabytes => 7,
        MetricUnit::Gigabytes => 8,
        MetricUnit::Terabytes => 9,
        MetricUnit::Bits => 10,
        MetricUnit::Kilobits => 11,
        MetricUnit::Megabits => 12,
        MetricUnit::Gigabits => 13,
        MetricUnit::Terabits => 14,
        MetricUnit::BytesPerSecond => 15,
        MetricUnit::KilobytesPerSecond => 16,
        MetricUnit::MegabytesPerSecond => 17,
        MetricUnit::GigabytesPerSecond => 18,
        MetricUnit::TerabytesPerSecond => 19,
        MetricUnit::BitsPerSecond => 20,
        MetricUnit::KilobitsPerSecond => 21,
        MetricUnit::MegabitsPerSecond => 22,
        MetricUnit::GigabitsPerSecond => 23,
        MetricUnit::TerabitsPerSecond => 24,
        MetricUnit::CountPerSecond => 25,
        MetricUnit::None => 26,
    }]);
    match provenance.origin {
        SampleOrigin::Observed => {
            hasher.update(&[0]);
        }
        SampleOrigin::Derived => {
            hasher.update(&[1]);
        }
        SampleOrigin::Unknown => {
            hasher.update(&[2]);
        }
        SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        } => {
            hasher.update(&[3]);
            hasher.update(&requested_start_ms.to_le_bytes());
            hasher.update(&requested_at_ms.to_le_bytes());
        }
    };
    match &provenance.scope {
        ResourceScope::Known { id } => {
            hasher.update(&[0]);
            hash_length(hasher, id.len())?;
            hasher.update(id.as_bytes());
        }
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            hasher.update(&[1]);
            hash_length(hasher, explanation.len())?;
            hasher.update(explanation.as_bytes());
            hash_length(hasher, evidence_id.len())?;
            hasher.update(evidence_id.as_bytes());
        }
    }
    match &provenance.eligibility {
        ResourceEligibility::Eligible => {
            hasher.update(&[0]);
        }
        ResourceEligibility::Default => {
            hasher.update(&[1]);
        }
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        } => {
            hasher.update(&[2]);
            hash_length(hasher, explanation.len())?;
            hasher.update(explanation.as_bytes());
            hash_length(hasher, evidence_id.len())?;
            hasher.update(evidence_id.as_bytes());
        }
        ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => {
            hasher.update(&[3]);
            hash_length(hasher, explanation.len())?;
            hasher.update(explanation.as_bytes());
            hash_length(hasher, evidence_id.len())?;
            hasher.update(evidence_id.as_bytes());
        }
    }
    match &provenance.completeness {
        SourceCompleteness::Complete => {
            hasher.update(&[0]);
        }
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        } => {
            hasher.update(&[1]);
            hash_length(hasher, explanation.len())?;
            hasher.update(explanation.as_bytes());
            hash_length(hasher, evidence_id.len())?;
            hasher.update(evidence_id.as_bytes());
        }
        SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => {
            hasher.update(&[2]);
            hash_length(hasher, explanation.len())?;
            hasher.update(explanation.as_bytes());
            hash_length(hasher, evidence_id.len())?;
            hasher.update(evidence_id.as_bytes());
        }
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
impl LambdaTelemetryObservation {
    pub fn evidence_reference(
        &self,
        check: CheckId,
    ) -> Result<crate::evidence::fact::EvidenceReference, LambdaTelemetryError> {
        if self.samples.len() > 30 || self.provenance.source_evidence_id.len() > 256 {
            return Err(LambdaTelemetryError::IncompleteSamples);
        }
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"aws-inventory/wlambda04/telemetry/v1\0");
        hasher.update(self.resource.digest().as_bytes());
        hasher.update(check.as_str().as_bytes());
        hasher.update(self.source.evidence_source());
        hash_series_provenance(&mut hasher, &self.provenance)?;
        hasher.update(&[match self.metric {
            LambdaTelemetryMetric::RetryAttemptCount => 0,
            LambdaTelemetryMetric::RecursiveChainDepth => 1,
        }]);
        hasher.update(&self.window_start_ms.to_le_bytes());
        hasher.update(&self.observed_at_ms.to_le_bytes());
        hash_length(&mut hasher, self.samples.len())?;
        for sample in &self.samples {
            hasher.update(&sample.day_start_ms.to_le_bytes());
            hasher.update(&sample.invocation_denominator.to_le_bytes());
            match sample.metric_count {
                Some(count) => {
                    hasher.update(&[1]);
                    hasher.update(&count.to_le_bytes());
                }
                None => {
                    hasher.update(&[0]);
                }
            }
            hash_length(&mut hasher, sample.retry_attempts.len())?;
            for attempt in &sample.retry_attempts {
                hash_length(&mut hasher, attempt.invocation_id.len())?;
                hasher.update(attempt.invocation_id.as_bytes());
                hasher.update(&attempt.attempt_number.to_le_bytes());
            }
        }
        Ok(crate::evidence::fact::EvidenceReference::from_bytes(
            *hasher.finalize().as_bytes(),
        ))
    }

    pub fn into_evidence(
        self,
        check: CheckId,
        finding: FindingView<'_>,
        facts: Option<LambdaSupplementalFacts>,
    ) -> Result<LambdaEvidence, LambdaTelemetryError> {
        let record = finding.finding();
        if record.rule_id() != check.as_str().as_bytes()
            || record.subject_key() != finding.resource().id.as_str().as_bytes()
        {
            return Err(LambdaTelemetryError::WrongFinding);
        }
        if self.resource != *finding.resource() {
            return Err(LambdaTelemetryError::WrongResource);
        }
        let expected_source = LambdaTelemetrySource::CorrelatedInvocationRecords;
        let expected_source_id = match check {
            CheckId::HighRetrySpend => "correlated-invocation-records:RetryAttemptCount",
            CheckId::RecursiveInvocationCost => "correlated-invocation-records:RecursiveChainDepth",
        };
        if record.evidence_source() != self.source.evidence_source()
            || self.source != expected_source
        {
            return Err(LambdaTelemetryError::WrongSource);
        }
        let expected_metric = match check {
            CheckId::HighRetrySpend => LambdaTelemetryMetric::RetryAttemptCount,
            CheckId::RecursiveInvocationCost => LambdaTelemetryMetric::RecursiveChainDepth,
        };
        if self.metric != expected_metric {
            return Err(LambdaTelemetryError::WrongMetric);
        }
        if self.provenance.metric_unit != MetricUnit::Count {
            return Err(LambdaTelemetryError::WrongUnit);
        }
        let expected_scope = format!(
            "{}/{}/{}",
            self.resource.account.as_str(),
            self.resource.region.as_str(),
            self.resource.id.as_str()
        );
        if self.provenance.source_id != expected_source_id
            || !matches!(self.provenance.scope, ResourceScope::Known { ref id } if id == &expected_scope)
            || self.provenance.eligibility != ResourceEligibility::Eligible
            || !matches!(
                self.provenance.origin,
                SampleOrigin::Observed | SampleOrigin::Derived
            )
        {
            return Err(LambdaTelemetryError::MissingProvenance);
        }
        let period_ms = record.period().checked_mul(86_400_000);
        let expected_start = period_ms.and_then(|span| self.observed_at_ms.checked_sub(span));
        if self.observed_at_ms != record.envelope().observed_at_ms()
            || expected_start != Some(self.window_start_ms)
            || i128::from(record.period()) != decision::WINDOW_DAYS
        {
            return Err(LambdaTelemetryError::InvalidWindow);
        }
        if self.provenance.completeness != SourceCompleteness::Complete
            || u64::try_from(self.samples.len()).ok() != Some(record.period())
        {
            return Err(LambdaTelemetryError::IncompleteSamples);
        }
        if self.provenance.source_evidence_id.trim().is_empty()
            || self.provenance.source_evidence_id.len() > 256
            || self
                .provenance
                .source_evidence_id
                .bytes()
                .any(|byte| byte.is_ascii_control())
        {
            return Err(LambdaTelemetryError::MissingProvenance);
        }
        let mut peak_count = 0_i128;
        let mut retry_identities = std::collections::BTreeSet::new();
        for (index, sample) in self.samples.iter().enumerate() {
            let offset = u64::try_from(index)
                .ok()
                .and_then(|day| day.checked_mul(86_400_000));
            if offset.and_then(|day| self.window_start_ms.checked_add(day))
                != Some(sample.day_start_ms)
                || (check == CheckId::HighRetrySpend && sample.invocation_denominator <= 0)
                || (check == CheckId::RecursiveInvocationCost
                    && (sample.invocation_denominator != 0 || !sample.retry_attempts.is_empty()))
            {
                return Err(LambdaTelemetryError::InvalidCounts);
            }
            if (check == CheckId::HighRetrySpend && sample.metric_count.is_some())
                || (check == CheckId::RecursiveInvocationCost
                    && (match sample.metric_count {
                        None => true,
                        Some(count) => count < 0,
                    } || !sample.retry_attempts.is_empty()))
            {
                return Err(LambdaTelemetryError::InvalidCounts);
            }
            for attempt in &sample.retry_attempts {
                if attempt.invocation_id.trim().is_empty()
                    || attempt.invocation_id.len() > 256
                    || attempt
                        .invocation_id
                        .bytes()
                        .any(|byte| byte.is_ascii_control())
                    || attempt.attempt_number < 2
                    || !retry_identities
                        .insert((attempt.invocation_id.as_str(), attempt.attempt_number))
                {
                    return Err(LambdaTelemetryError::InvalidCounts);
                }
            }
            let sample_count = match check {
                CheckId::HighRetrySpend => i128::try_from(sample.retry_attempts.len())
                    .map_err(|_| LambdaTelemetryError::InvalidCounts)?,
                CheckId::RecursiveInvocationCost => sample
                    .metric_count
                    .ok_or(LambdaTelemetryError::InvalidCounts)?,
            };
            peak_count = peak_count.max(sample_count);
        }
        if record.selected_provenance().evidence_reference() != self.evidence_reference(check)? {
            return Err(LambdaTelemetryError::MissingProvenance);
        }
        let mut evidence = LambdaEvidence::from_finding(check, finding)
            .map_err(|_| LambdaTelemetryError::WrongFinding)?;
        match check {
            CheckId::HighRetrySpend => {
                evidence.retries_observed = Some(peak_count > 0);
                evidence.retry_count = peak_count;
            }
            CheckId::RecursiveInvocationCost => {
                evidence.recursion_observed = Some(peak_count > 0);
                evidence.recursive_chain_depth = peak_count;
            }
        }
        // Facts bound to another function, region, window or evidence are
        // treated as absent, so the finding stays NotAssessed.
        let bound_facts = facts.filter(|facts| {
            facts.function_arn == self.resource.id.as_str()
                && facts.region == self.resource.region
                && facts.window_start_ms == self.window_start_ms
                && facts.evidence_id == self.provenance.source_evidence_id
        });
        if let Some(facts) = bound_facts {
            match check {
                CheckId::HighRetrySpend => {
                    evidence.dlq_async_complete = Some(facts.dlq_async_complete);
                    evidence.retry_gb_seconds = Some(facts.retry_gb_seconds);
                }
                CheckId::RecursiveInvocationCost => {
                    evidence.recursion_guard_complete = Some(facts.recursion_guard_complete);
                    evidence.recursive_gb_seconds = Some(facts.recursive_gb_seconds);
                }
            }
        }
        evidence.lookback_days = Some(i128::from(record.period()));
        Ok(evidence)
    }
}

#[cfg(not(inventory_verus))]
use crate::evidence::fact::Finding;
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant},
};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
use inventory_core::inventory::ResourceKey;
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;
use std::collections::HashMap;
#[cfg(not(inventory_verus))]
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub check: CheckId,
    pub resource: ResourceKey,
    pub evidence: LambdaEvidence,
    pub binding: LambdaBinding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    source: Vec<u8>,
    stable_id: [u8; 32],
    evidence_reference: [u8; 32],
    period: u64,
}

impl LambdaBinding {
    #[cfg(not(inventory_verus))]
    pub fn from_finding(finding: FindingView<'_>) -> Self {
        Self {
            source: finding.finding().evidence_source().to_vec(),
            stable_id: *finding.stable_id().as_bytes(),
            evidence_reference: *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            period: finding.finding().period(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    pub input: LambdaInput,
    pub classification: Classification,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
    priced_total_window_savings: i128,
    publication: Vec<LambdaResult>,
}

impl LambdaAssessment {
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }

    pub fn priced_total_window_savings(&self) -> i128 {
        self.priced_total_window_savings
    }

    pub fn publication(&self) -> &[LambdaResult] {
        &self.publication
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
    Priced { window_savings_micros: i128 },
    NotPriced { reason: NotAssessedReason },
    NotEligible,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    pub fn priced_window_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced {
                window_savings_micros,
            } if window_savings_micros > 0 => Some(window_savings_micros),
            _ => None,
        }
    }

    pub fn window_amount_text(&self) -> Option<String> {
        let micros = self.priced_window_savings_micros()?;
        Some(format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000))
    }
}

/// One `(check, resource)` subject after its input rows are merged.
struct MergedInput<'input> {
    input: &'input LambdaInput,
    conflicting: bool,
}

/// Total order over the rows of one subject; equal keys mean equal rows.
fn duplicate_order(input: &LambdaInput) -> impl Ord + '_ {
    let evidence = &input.evidence;
    let binding = &input.binding;
    (
        (
            evidence.function_class == FunctionClass::Other,
            evidence.retries_observed,
            evidence.retry_count,
            evidence.dlq_async_complete,
            evidence.recursion_observed,
            evidence.recursive_chain_depth,
            evidence.recursion_guard_complete,
            evidence.retry_gb_seconds,
            evidence.recursive_gb_seconds,
            evidence.lookback_days,
            evidence.deployed_identity,
        ),
        (
            &binding.source,
            binding.stable_id,
            binding.evidence_reference,
            binding.period,
        ),
    )
}

/// Merges rows per `(check, resource)` in first-seen order. Exact repeats change
/// nothing. Rows that differ in any field conflict, and no later row clears that.
/// A conflict keeps the smallest row, bound rows first, so the merged result does
/// not depend on input order.
fn merge_duplicates(
    inputs: &[LambdaInput],
    is_bound: impl Fn(&LambdaInput) -> bool,
) -> Vec<MergedInput<'_>> {
    let mut merged: Vec<MergedInput<'_>> = Vec::new();
    let mut positions = HashMap::new();
    for input in inputs {
        let position = *positions
            .entry((input.check.as_str(), &input.resource))
            .or_insert(merged.len());
        let Some(existing) = merged.get_mut(position) else {
            merged.push(MergedInput {
                input,
                conflicting: false,
            });
            continue;
        };
        if existing.input == input {
            continue;
        }
        existing.conflicting = true;
        if (!is_bound(input), duplicate_order(input))
            < (!is_bound(existing.input), duplicate_order(existing.input))
        {
            existing.input = input;
        }
    }
    merged
}

fn assessment_from_items(items: Vec<LambdaResult>) -> LambdaAssessment {
    let mut priced_total_window_savings: i128 = 0;
    let mut publication: Vec<LambdaResult> = Vec::new();
    for item in &items {
        if let Classification::Priced { window_savings } = item.classification {
            priced_total_window_savings =
                priced_total_window_savings.saturating_add(window_savings);
            publication.push(item.clone());
        }
    }
    LambdaAssessment {
        items,
        priced_total_window_savings,
        publication,
    }
}

/// Assesses one item per `(check, resource)`. Rows for one subject that are not
/// exact repeats fail closed as [`NotAssessedReason::ConflictingDuplicate`].
pub fn assess_lambda(
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> LambdaAssessment {
    let items = merge_duplicates(inputs, |_| true)
        .into_iter()
        .map(|merged| LambdaResult {
            input: merged.input.clone(),
            classification: if merged.conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
            } else {
                classify(merged.input.check, merged.input.evidence, policy, rates)
            },
        })
        .collect();
    assessment_from_items(items)
}

/// Current, source-linked Lambda findings of a view, by check and resource.
/// A subject with more than one candidate is ambiguous and has none.
#[cfg(not(inventory_verus))]
struct LambdaCandidates<'data> {
    by_subject: HashMap<(&'data [u8], &'data ResourceKey), Option<FindingView<'data>>>,
}

#[cfg(not(inventory_verus))]
impl<'data> LambdaCandidates<'data> {
    fn new(view: &AssessmentView<'data>) -> Self {
        let mut historical: HashMap<[u8; 32], Vec<&'data Finding>> = HashMap::new();
        for finding in view
            .historical_sections()
            .iter()
            .flat_map(|section| section.findings())
            .filter(|finding| is_lambda_finding(finding))
        {
            historical
                .entry(*finding.stable_id().as_bytes())
                .or_default()
                .push(finding.finding());
        }
        let mut by_subject = HashMap::new();
        for section in view.sections() {
            let mut findings = section
                .findings()
                .iter()
                .copied()
                .filter(is_lambda_finding)
                .peekable();
            if findings.peek().is_none() {
                continue;
            }
            let links: HashSet<_> = section
                .source_links()
                .iter()
                .map(|link| (link.resource(), link.evidence_source()))
                .collect();
            for finding in findings {
                let record = finding.finding();
                if !links.contains(&(finding.resource(), record.evidence_source()))
                    || historical
                        .get(finding.stable_id().as_bytes())
                        .is_some_and(|retired| retired.contains(&record))
                {
                    continue;
                }
                by_subject
                    .entry((record.rule_id(), finding.resource()))
                    .and_modify(|candidate| *candidate = None)
                    .or_insert(Some(finding));
            }
        }
        Self { by_subject }
    }

    fn get(&self, input: &LambdaInput) -> Option<FindingView<'data>> {
        self.by_subject
            .get(&(input.check.as_str().as_bytes(), &input.resource))
            .copied()
            .flatten()
    }

    /// Why `input` is not bound to its current finding; `None` when it is.
    fn binding_failure(&self, input: &LambdaInput) -> Option<NotAssessedReason> {
        let Some(finding) = self.get(input) else {
            return Some(NotAssessedReason::InvalidBinding);
        };
        if lambda_binding_matches(input, finding) {
            return None;
        }
        let period = finding.finding().period();
        if period != input.binding.period
            || input
                .evidence
                .lookback_days
                .is_some_and(|days| days != i128::from(period))
        {
            Some(NotAssessedReason::InvalidPeriod)
        } else if input.evidence.deployed_identity != Some(*finding.resource().digest().as_bytes())
            || finding.stable_id().as_bytes() != &input.binding.stable_id
        {
            Some(NotAssessedReason::InvalidIdentity)
        } else {
            Some(NotAssessedReason::InvalidBinding)
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_lambda_finding(finding: &FindingView<'_>) -> bool {
    let record = finding.finding();
    [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost]
        .iter()
        .any(|check| check.as_str().as_bytes() == record.rule_id())
        && record.subject_key() == finding.resource().id.as_str().as_bytes()
}

#[cfg(not(inventory_verus))]
fn lambda_binding_matches(input: &LambdaInput, finding: FindingView<'_>) -> bool {
    finding.finding().evidence_source() == input.binding.source.as_slice()
        && finding.stable_id().as_bytes() == &input.binding.stable_id
        && finding
            .finding()
            .selected_provenance()
            .evidence_reference()
            .as_bytes()
            == &input.binding.evidence_reference
        && finding.finding().period() == input.binding.period
        && decision::deployed_identity_matches(
            input.evidence,
            *finding.resource().digest().as_bytes(),
        )
        && input
            .evidence
            .lookback_days
            .is_none_or(|days| days == i128::from(finding.finding().period()))
}

/// [`assess_lambda`] for rows that must also be bound to a current finding in
/// `view`. A row with a wrong binding still conflicts with other rows for its subject.
#[cfg(not(inventory_verus))]
pub fn assess_lambda_bound(
    view: &AssessmentView<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> LambdaAssessment {
    let candidates = LambdaCandidates::new(view);
    let is_bound = |input: &LambdaInput| candidates.binding_failure(input).is_none();
    let items = merge_duplicates(inputs, is_bound)
        .into_iter()
        .map(|merged| {
            let input = merged.input;
            let binding_failure = || {
                (input.evidence.function_class == FunctionClass::DeployedFunction)
                    .then(|| candidates.binding_failure(input))
                    .flatten()
            };
            let classification = if merged.conflicting {
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
            } else if let Some(reason) = binding_failure() {
                Classification::NotAssessed(reason)
            } else {
                classify(input.check, input.evidence, policy, rates)
            };
            LambdaResult {
                input: input.clone(),
                classification,
            }
        })
        .collect();
    assessment_from_items(items)
}

#[cfg(not(inventory_verus))]
fn lambda_outcome(classification: Classification) -> SavingsOutcome {
    match classification {
        Classification::Priced { window_savings } => SavingsOutcome::Priced {
            window_savings_micros: window_savings,
        },
        Classification::NotAssessed(reason) => SavingsOutcome::NotPriced { reason },
        Classification::NotEligible => SavingsOutcome::NotEligible,
        Classification::BelowThreshold { .. } => SavingsOutcome::BelowThreshold,
    }
}

#[cfg(not(inventory_verus))]
pub fn lambda_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    let candidates = LambdaCandidates::new(view);
    assessment
        .items
        .iter()
        .filter_map(|result| {
            if matches!(result.classification, Classification::NotEligible) {
                return None;
            }
            let finding = candidates.get(&result.input)?;
            let outcome = if lambda_binding_matches(&result.input, finding) {
                lambda_outcome(result.classification)
            } else {
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::InvalidBinding,
                }
            };
            Some(SavingsRecommendation {
                check: result.input.check,
                finding,
                outcome,
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn assess_lambda_savings_csv(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    inputs: &[LambdaInput],
    policy: LambdaPolicy,
    rates: LambdaRates,
) -> Result<String, SavingsProjectionError> {
    use crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;

    if inputs.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRecommendations {
            actual: inputs.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let assessment = assess_lambda_bound(view, inputs, policy, rates);
    let recommendations = lambda_recommendations(view, &assessment);
    // A recommendation only carries an amount when its item is priced and still
    // bound to the finding, so equal counts mean no published item was dropped.
    let priced_count = assessment.publication().len();
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(priced_count)
        .map_err(|_| SavingsProjectionError::Allocation)?;
    amounts.extend(recommendations.iter().filter_map(|recommendation| {
        recommendation
            .window_amount_text()
            .map(|amount| (recommendation.finding, amount))
    }));
    if amounts.len() != priced_count {
        return Err(SavingsProjectionError::UnboundEvidence);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(priced_count)
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for (finding, amount) in &amounts {
        rows.push(
            SavingsRecommendationInput::new(*finding, Some(amount), "USD", BillingPeriod::Daily)
                .map_err(|_| SavingsProjectionError::UnboundEvidence)?,
        );
    }
    encode_savings_csv(view, safe_report, &rows)
}

pub fn lambda_savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    let candidates = LambdaCandidates::new(view);
    let mut matched = assessment.items.iter().filter(|result| {
        result.input.check == recommendation.check
            && lambda_binding_matches(&result.input, recommendation.finding)
            && candidates.get(&result.input) == Some(recommendation.finding)
    });
    let result = matched.next().ok_or(SavingsInputError::InvalidAmount)?;
    if matched.next().is_some() || lambda_outcome(result.classification) != recommendation.outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let Some(expected) = recommendation.window_amount_text() else {
        if amount.is_some() {
            return Err(SavingsInputError::InvalidAmount);
        }
        return Ok(None);
    };
    if amount != Some(expected.as_str()) {
        return Err(SavingsInputError::InvalidAmount);
    }
    if billing_period != BillingPeriod::Daily {
        return Err(SavingsInputError::InvalidAmount);
    }
    SavingsRecommendationInput::new(recommendation.finding, amount, currency, billing_period)
        .map(Some)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod consumer_tests;

#[cfg(test)]
mod duplicate_tests;

#[cfg(test)]
mod boundary_tests {
    use super::LambdaInput;
    use super::assess_lambda;
    use super::decision::{
        CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
        NotAssessedReason,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    fn key(id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("fixture account"),
            region: Region::parse("us-east-1").expect("fixture region"),
            kind: Kind::parse("AWS::Lambda::Function").expect("fixture kind"),
            id: ResourceId::parse(id).expect("fixture id"),
        }
    }

    fn key_in_other_account(id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("210987654321").expect("fixture account"),
            ..key(id)
        }
    }

    fn binding() -> super::LambdaBinding {
        super::LambdaBinding {
            source: b"lambda:telemetry".to_vec(),
            stable_id: [1; 32],
            evidence_reference: [2; 32],
            period: 1,
        }
    }

    fn evidence() -> LambdaEvidence {
        LambdaEvidence {
            function_class: FunctionClass::DeployedFunction,
            retries_observed: Some(true),
            retry_count: 1_000,
            dlq_async_complete: Some(true),
            recursion_observed: Some(true),
            recursive_chain_depth: 1_000,
            recursion_guard_complete: Some(true),
            retry_gb_seconds: Some(10_000),
            recursive_gb_seconds: Some(10_000),
            lookback_days: Some(1),
            deployed_identity: Some([7; 32]),
        }
    }

    #[test]
    fn repeat_accepted_case_through_boundary_is_stable() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let inputs = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        }];
        let first = assess_lambda(&inputs, policy, rates);
        let second = assess_lambda(&inputs, policy, rates);
        assert_eq!(first, second);
        assert_eq!(first.items().len(), 1);
        assert_eq!(first.publication().len(), 1);
        assert_eq!(first.priced_total_window_savings(), 10_000_000);
    }

    #[test]
    fn adverse_after_valid_leaves_no_stale_result() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let valid = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        }];
        let valid_assessment = assess_lambda(&valid, policy, rates);
        assert_eq!(valid_assessment.publication().len(), 1);
        assert_eq!(valid_assessment.priced_total_window_savings(), 10_000_000);
        let mut broken_evidence = evidence();
        broken_evidence.retry_gb_seconds = None;
        let adverse = [LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: broken_evidence,
            binding: binding(),
        }];
        let adverse_assessment = assess_lambda(&adverse, policy, rates);
        assert!(adverse_assessment.publication().is_empty());
        assert_eq!(adverse_assessment.priced_total_window_savings(), 0);
        assert_eq!(adverse_assessment.items().len(), 1);
        assert!(matches!(
            adverse_assessment.items()[0].classification,
            Classification::NotAssessed(_)
        ));
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_check() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let input = LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        };
        let assessment = assess_lambda(&[input.clone(), input.clone(), input], policy, rates);
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(
            assessment.priced_total_window_savings(),
            10_000 * 1_000,
            "duplicate evidence must not double count"
        );
    }

    #[test]
    fn same_bare_id_in_another_account_is_a_distinct_subject() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let input = |resource| LambdaInput {
            check: CheckId::HighRetrySpend,
            resource,
            evidence: evidence(),
            binding: binding(),
        };
        let assessment = assess_lambda(
            &[
                input(key("retry-fn")),
                input(key_in_other_account("retry-fn")),
            ],
            policy,
            rates,
        );
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(assessment.publication().len(), 2);
        assert_eq!(assessment.priced_total_window_savings(), 20_000_000);
    }
    #[test]
    fn unbound_mixed_classification_duplicates_conflict_in_both_orders() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let priced = LambdaInput {
            check: CheckId::HighRetrySpend,
            resource: key("retry-fn"),
            evidence: evidence(),
            binding: binding(),
        };
        // An unobserved signal is NotAssessed; an absent signal is NotEligible.
        for retries_observed in [None, Some(false)] {
            let mut other = priced.clone();
            other.evidence.retries_observed = retries_observed;
            let forward = assess_lambda(&[priced.clone(), other.clone()], policy, rates);
            assert_eq!(forward.items().len(), 1);
            assert_eq!(
                forward.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingDuplicate)
            );
            assert!(forward.publication().is_empty());
            assert_eq!(forward.priced_total_window_savings(), 0);
            let reversed = assess_lambda(&[other.clone(), priced.clone()], policy, rates);
            assert_eq!(reversed, forward);
            let repeated = assess_lambda(&[priced.clone(), other, priced.clone()], policy, rates);
            assert_eq!(repeated, forward);
        }
    }

    #[test]
    fn same_bare_id_in_other_account_is_distinct() {
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000 * 10_000);
        let inputs = [
            LambdaInput {
                check: CheckId::HighRetrySpend,
                resource: key("retry-fn"),
                evidence: evidence(),
                binding: binding(),
            },
            LambdaInput {
                check: CheckId::HighRetrySpend,
                resource: key_in_other_account("retry-fn"),
                evidence: evidence(),
                binding: binding(),
            },
        ];
        let assessment = assess_lambda(&inputs, policy, rates);
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(
            assessment.priced_total_window_savings(),
            2 * (10_000 * 1_000)
        );
    }
}
