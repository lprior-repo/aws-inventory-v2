use std::collections::HashMap;

use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, FindingView, SectionInput, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError,
    SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv as encode_savings_report_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, ShareSafeReport, share_view};

pub const FSX_STALE_CAPACITY_ID: &str = "other.stale_fsx_capacity";
pub const KINESIS_EMPTY_STREAM_ID: &str = "other.empty_kinesis_stream";
pub const LOOKBACK_MS: u64 = 30 * 24 * 60 * 60 * 1_000;

const FSX_KIND: &str = "AWS::FSx::FileSystem";
const KINESIS_KIND: &str = "AWS::Kinesis::Stream";
pub const FSX_SOURCE: &[u8] = b"cloudwatch:AWS/FSx/FreeStorageCapacity";
pub const KINESIS_SOURCE: &[u8] = b"cloudwatch:AWS/Kinesis/IncomingBytes+IncomingRecords";

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    FsxStaleCapacity,
    KinesisEmptyStream,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FsxStaleCapacity => FSX_STALE_CAPACITY_ID,
            Self::KinesisEmptyStream => KINESIS_EMPTY_STREAM_ID,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static [u8],
    pub unit: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback_ms: u64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub const POLICIES: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::FsxStaleCapacity,
        eligible_kind: FSX_KIND,
        aws_source: FSX_SOURCE,
        unit: "FreeStorageCapacity: bytes; StorageCapacity: GiB",
        signal: "minimum FreeStorageCapacity across the interval is at least 80% of deployed StorageCapacity (utilization at most 20%)",
        threshold: "at least 80% free for a complete 30-day observation interval (utilization at most 20%)",
        lookback_ms: LOOKBACK_MS,
        exclusions: "unknown resource kind or source, unknown capacity, incomplete metric interval or dependency scope, protected filesystem, replicas or unexpired snapshots or a required performance floor, or missing exclusion evidence for any of them",
        remediation: "review capacity and workload fit; do not claim or guide a capacity reduction",
    },
    PolicySpec {
        id: CheckId::KinesisEmptyStream,
        eligible_kind: KINESIS_KIND,
        aws_source: KINESIS_SOURCE,
        unit: "IncomingBytes: bytes; IncomingRecords: records accumulated over the interval; OpenShardCount: shards",
        signal: "IncomingBytes and IncomingRecords totals are both zero for the complete interval; no active consumers, not protected, retention at most 24 hours",
        threshold: "zero observed ingress over a complete 30-day observation interval",
        lookback_ms: LOOKBACK_MS,
        exclusions: "unknown resource kind or source, unknown required metric, interval or dependency scope, active consumers, deletion protection, retention over 24 hours, an observed producer outage, or unknown producer health",
        remediation: "review stream ownership and dependencies before considering deletion",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    WrongResourceKind,
    FindingEvidenceMismatch,
    WrongSource,
    MissingRequiredField,
    InvalidQuantity,
    IncompleteObservationInterval,
    IncompleteDependencyScope,
    IncompleteConsumerHistory,
    ArithmeticOverflow,
    MissingPrice,
    UnsupportedPricingDimension,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    NotMatched,
    Unknown(UnknownReason),
    Observed { id: CheckId, signal: Signal },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    FsxCapacityUnderused {
        free_bytes: u64,
        capacity_bytes: u64,
    },
    KinesisEmpty {
        shard_count: u64,
        mode: StreamMode,
    },
}

mod capture;
pub(crate) use capture::prepare_captures;
pub use capture::{
    AssessedCapture, CaptureError, CapturedAssessment, CapturedMetric, CapturedResource,
    MAX_CAPTURED_ASSESSMENTS, MAX_CAPTURED_METRICS, MAX_METRIC_DIMENSIONS, MeterCapture,
    MeterCaptureError, MeterMetricBinding, MetricDimension, MetricIdentity, MetricProvenance,
    MetricValue, assess_meter_wother03_batch,
};

include!("wother03/core.rs");

pub struct AssessmentBatch<'a> {
    view: AssessmentView<'a>,
    captures: Vec<AssessedCapture<'a>>,
}

impl<'a> AssessmentBatch<'a> {
    #[must_use]
    pub fn view(&self) -> &AssessmentView<'a> {
        &self.view
    }

    #[must_use]
    pub fn captures(&self) -> &[AssessedCapture<'a>] {
        &self.captures
    }
}

pub struct Wother03Report<'a> {
    batch: AssessmentBatch<'a>,
    savings_csv: String,
}

impl<'a> Wother03Report<'a> {
    #[must_use]
    pub fn view(&self) -> &AssessmentView<'a> {
        self.batch.view()
    }

    #[must_use]
    pub fn captures(&self) -> &[AssessedCapture<'a>] {
        self.batch.captures()
    }

    #[must_use]
    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Wother03ReportError {
    #[error(transparent)]
    Batch(#[from] AssessmentBatchError),
    #[error(transparent)]
    Meter(#[from] MeterCaptureError),
    #[error(transparent)]
    Redaction(#[from] RedactionError),
    #[error(transparent)]
    Savings(#[from] CurrentSavingsError),
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error("wother03 report projection allocation failed")]
    Allocation,
}

pub fn assess_and_encode_capture_batch<'a>(
    input: SectionInput<'a, '_>,
    finding_resources: &[FindingResourceBinding<'a>],
    captures: &[CapturedAssessment<'a, '_>],
    redaction_policy: &RedactionPolicy<'_>,
    currency: CurrencyCode<'a>,
    billing_period: BillingPeriod,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    let batch = assess_capture_batch(input, finding_resources, captures)?;
    encode_report(batch, redaction_policy, currency, billing_period)
}

pub fn assess_and_encode_meter_batch<'a>(
    input: SectionInput<'a, '_>,
    finding_resources: &[FindingResourceBinding<'a>],
    request: MeterCapture<'a, '_>,
    redaction_policy: &RedactionPolicy<'_>,
    currency: CurrencyCode<'a>,
    billing_period: BillingPeriod,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    let batch = assess_meter_wother03_batch(input, finding_resources, request)?;
    encode_report(batch, redaction_policy, currency, billing_period)
}

fn encode_report<'a>(
    batch: AssessmentBatch<'a>,
    redaction_policy: &RedactionPolicy<'_>,
    currency: CurrencyCode<'a>,
    billing_period: BillingPeriod,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    let mut projections = Vec::new();
    projections
        .try_reserve_exact(batch.captures().len())
        .map_err(|_| Wother03ReportError::Allocation)?;
    for capture in batch.captures() {
        if capture.assessment().outcome() != Outcome::NotMatched {
            projections.push(savings_projection(batch.view(), capture.observation()));
        }
    }
    let safe_report = share_view(batch.view(), redaction_policy)?;
    let savings_csv = encode_current_savings_csv(
        batch.view(),
        &safe_report,
        &projections,
        currency,
        billing_period,
    )?;
    Ok(Wother03Report { batch, savings_csv })
}

#[derive(Debug, thiserror::Error)]
pub enum AssessmentBatchError {
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error("assessment result allocation failed")]
    Allocation,
    #[error("prepared capture has no finding in the published view")]
    FindingNotPublished,
    #[error("conflicting captures for one current resource and policy")]
    ConflictingCapture,
}

pub fn assess_capture_batch<'a>(
    input: SectionInput<'a, '_>,
    finding_resources: &[FindingResourceBinding<'a>],
    captures: &[CapturedAssessment<'a, '_>],
) -> Result<AssessmentBatch<'a>, AssessmentBatchError> {
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(input, finding_resources)?;
    let view = builder.finish();
    let prepared = prepare_captures(&view, captures)?;
    let mut assessed = Vec::new();
    assessed
        .try_reserve_exact(prepared.len())
        .map_err(|_| AssessmentBatchError::Allocation)?;
    let finding_index = if prepared.len() > 1 {
        let mut index: HashMap<[u8; 32], Vec<FindingView<'a>>> = HashMap::new();
        for finding in view.findings() {
            index
                .try_reserve(1)
                .map_err(|_| AssessmentBatchError::Allocation)?;
            let bucket = index.entry(*finding.stable_id().as_bytes()).or_default();
            bucket
                .try_reserve(1)
                .map_err(|_| AssessmentBatchError::Allocation)?;
            bucket.push(finding);
        }
        Some(index)
    } else {
        None
    };
    let mut duplicate_index = crate::waste::live_consumer::FirstSeen::try_new(
        prepared.len(),
        AssessmentBatchError::Allocation,
    )?;
    for capture in &prepared {
        let finding = match &finding_index {
            Some(index) => index
                .get(capture.finding().stable_id().as_bytes())
                .and_then(|bucket| {
                    bucket.iter().copied().find(|finding| {
                        finding.finding() == capture.finding()
                            && finding.resource() == capture.resource()
                    })
                })
                .ok_or(AssessmentBatchError::FindingNotPublished)?,
            None => view
                .findings()
                .find(|finding| {
                    finding.finding() == capture.finding()
                        && finding.resource() == capture.resource()
                })
                .ok_or(AssessmentBatchError::FindingNotPublished)?,
        };
        let bound = capture.bind(&finding);
        let duplicate_key = (
            bound.assessment().check_id(),
            bound.observation().finding.resource(),
        );
        if let Some(prior) = duplicate_index
            .prior(duplicate_key, assessed.len())
            .and_then(|position| assessed.get(position))
        {
            if !same_capture(prior, &bound) {
                return Err(AssessmentBatchError::ConflictingCapture);
            }
            continue;
        }
        assessed.push(bound);
    }
    Ok(AssessmentBatch {
        view,
        captures: assessed,
    })
}

fn same_capture(left: &AssessedCapture<'_>, right: &AssessedCapture<'_>) -> bool {
    let left_observation = left.observation();
    let right_observation = right.observation();
    left.assessment() == right.assessment()
        && left_observation.finding.stable_id() == right_observation.finding.stable_id()
        && left_observation.evidence_source == right_observation.evidence_source
        && left_observation.evidence_reference == right_observation.evidence_reference
        && left_observation.period == right_observation.period
        && left_observation.interval_start_ms == right_observation.interval_start_ms
        && left_observation.interval_end_ms == right_observation.interval_end_ms
        && left_observation.evidence == right_observation.evidence
}

pub const CONSUMER_HISTORY_DAYS: usize = 30;
const DAY_MS: u64 = 24 * 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsumerDays {
    observed: [bool; CONSUMER_HISTORY_DAYS],
    window_max: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsumerSnapshot {
    pub observed_at_ms: u64,
    pub count: u32,
}

pub fn consumer_days_from_snapshots(
    snapshots: impl IntoIterator<Item = ConsumerSnapshot>,
    interval_start_ms: u64,
    interval_end_ms: u64,
) -> ConsumerDays {
    let last_day = CONSUMER_HISTORY_DAYS.saturating_sub(1);
    let mut days = ConsumerDays {
        observed: [false; CONSUMER_HISTORY_DAYS],
        window_max: 0,
    };
    for snapshot in snapshots {
        if snapshot.observed_at_ms < interval_start_ms || snapshot.observed_at_ms > interval_end_ms
        {
            continue;
        }
        let offset = snapshot.observed_at_ms.saturating_sub(interval_start_ms) / DAY_MS;
        let index = usize::try_from(offset).map_or(last_day, |day| day.min(last_day));
        if let Some(day) = days.observed.get_mut(index) {
            *day = true;
        }
        days.window_max = days.window_max.max(snapshot.count);
    }
    days
}

impl Evidence {
    const fn check_id(self) -> CheckId {
        match self {
            Self::Fsx { .. } => CheckId::FsxStaleCapacity,
            Self::Kinesis { .. } => CheckId::KinesisEmptyStream,
        }
    }

    const fn kind(self) -> &'static str {
        match self {
            Self::Fsx { .. } => FSX_KIND,
            Self::Kinesis { .. } => KINESIS_KIND,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Fsx {
        capacity_gib: Option<u64>,
        minimum_free_bytes: Option<u64>,
        interval_complete: bool,
        dependency_scope_complete: bool,
        protected: Option<bool>,
        replica_present: Option<bool>,
        unexpired_snapshots_present: Option<bool>,
        performance_floor_required: Option<bool>,
    },
    Kinesis {
        incoming_bytes: Option<u64>,
        incoming_records: Option<u64>,
        shard_count: Option<u64>,
        mode: Option<StreamMode>,
        interval_complete: bool,
        dependency_scope_complete: bool,
        consumer_days: ConsumerDays,
        deletion_protected: Option<bool>,
        retention_hours: Option<u64>,
        producer_outage: Option<bool>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation<'a> {
    pub finding: FindingView<'a>,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub interval_start_ms: u64,
    pub interval_end_ms: u64,
    pub evidence: Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assessment {
    outcome: Outcome,
    check_id: CheckId,
}

impl Assessment {
    #[must_use]
    pub const fn outcome(&self) -> Outcome {
        self.outcome
    }

    #[must_use]
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn price_component(&self) -> PriceComponent {
        match self.check_id {
            CheckId::FsxStaleCapacity => match self.outcome {
                Outcome::Unknown(reason) => PriceComponent::Unpriced(reason),
                Outcome::Observed { .. } | Outcome::NotMatched => PriceComponent::NotApplicable,
            },
            CheckId::KinesisEmptyStream => match self.outcome {
                Outcome::Unknown(reason) => PriceComponent::Unpriced(reason),
                Outcome::Observed {
                    signal:
                        Signal::KinesisEmpty {
                            mode: StreamMode::Provisioned,
                            ..
                        },
                    ..
                } => PriceComponent::Unpriced(UnknownReason::MissingPrice),
                Outcome::Observed {
                    signal:
                        Signal::KinesisEmpty {
                            mode: StreamMode::OnDemand,
                            ..
                        },
                    ..
                } => PriceComponent::Unpriced(UnknownReason::UnsupportedPricingDimension),
                Outcome::Observed { .. } | Outcome::NotMatched => PriceComponent::NotApplicable,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceComponent {
    NotApplicable,
    Unpriced(UnknownReason),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsProjection<'a> {
    finding: FindingView<'a>,
    assessment: Assessment,
    finding_bound: bool,
    unpriced_reason: Option<UnknownReason>,
}

impl<'a> SavingsProjection<'a> {
    #[must_use]
    pub const fn assessment(&self) -> Assessment {
        self.assessment
    }

    #[must_use]
    pub const fn check_id(&self) -> CheckId {
        self.assessment.check_id()
    }

    #[must_use]
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    #[must_use]
    pub fn resource_key(&self) -> &'a inventory_core::inventory::ResourceKey {
        self.finding.resource()
    }

    #[must_use]
    pub fn stable_id(&self) -> crate::evidence::fact::StableId {
        self.finding.stable_id()
    }

    #[must_use]
    pub fn period(&self) -> u64 {
        self.finding.finding().period()
    }

    #[must_use]
    pub const fn unpriced_reason(&self) -> Option<UnknownReason> {
        self.unpriced_reason
    }

    pub fn csv_recommendation(
        &self,
        currency: CurrencyCode<'a>,
        billing_period: BillingPeriod,
    ) -> Result<SavingsRecommendationInput<'a>, ProjectionError> {
        if !self.finding_bound {
            return Err(ProjectionError::FindingEvidenceMismatch);
        }
        if !matches!(
            self.assessment.check_id(),
            CheckId::FsxStaleCapacity | CheckId::KinesisEmptyStream,
        ) {
            return Err(ProjectionError::FindingEvidenceMismatch);
        }
        if self.assessment.outcome() == Outcome::NotMatched {
            return Err(ProjectionError::NotObserved);
        }
        if matches!(
            self.assessment.outcome(),
            Outcome::Unknown(UnknownReason::WrongResourceKind)
                | Outcome::Unknown(UnknownReason::WrongSource)
                | Outcome::Unknown(UnknownReason::FindingEvidenceMismatch)
        ) {
            return Err(ProjectionError::FindingEvidenceMismatch);
        }
        if currency.as_str() != "USD" {
            return Err(ProjectionError::InvalidCurrency(
                SavingsInputError::InvalidCurrency,
            ));
        }
        if billing_period != BillingPeriod::Monthly {
            return Err(ProjectionError::UnsupportedBillingPeriod);
        }
        SavingsRecommendationInput::new(self.finding, None, currency.as_str(), billing_period)
            .map_err(ProjectionError::InvalidCurrency)
    }
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    #[cfg_attr(
        not(inventory_verus),
        error("assessment is not bound to the supplied finding evidence")
    )]
    FindingEvidenceMismatch,
    #[cfg_attr(not(inventory_verus), error("hygiene signal did not match"))]
    NotObserved,
    #[cfg_attr(not(inventory_verus), error("invalid currency for output: {0}"))]
    InvalidCurrency(#[cfg_attr(not(inventory_verus), source)] SavingsInputError),
    #[cfg_attr(
        not(inventory_verus),
        error("savings must use a monthly billing period")
    )]
    UnsupportedBillingPeriod,
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentSavingsError {
    #[cfg_attr(
        not(inventory_verus),
        error("too many current savings assessments: {0}")
    )]
    TooManyAssessments(usize),
    #[cfg_attr(
        not(inventory_verus),
        error("current assessment projection failed: {0}")
    )]
    Projection(#[cfg_attr(not(inventory_verus), source)] ProjectionError),
    #[cfg_attr(
        not(inventory_verus),
        error("conflicting assessments for one current resource and policy")
    )]
    ConflictingAssessment,
    #[cfg_attr(
        not(inventory_verus),
        error("current savings projection allocation failed")
    )]
    Allocation,
    #[cfg_attr(
        not(inventory_verus),
        error("current savings CSV encoding failed: {0}")
    )]
    Csv(#[cfg_attr(not(inventory_verus), source)] SavingsProjectionError),
}

pub fn encode_current_savings_csv<'view, 'data>(
    current_view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport,
    projections: &[SavingsProjection<'data>],
    currency: CurrencyCode<'data>,
    billing_period: BillingPeriod,
) -> Result<String, CurrentSavingsError> {
    if projections.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(CurrentSavingsError::TooManyAssessments(projections.len()));
    }
    let mut unique: Vec<(
        &inventory_core::inventory::ResourceKey,
        CheckId,
        EvidenceReference,
        u64,
        crate::evidence::fact::StableId,
        Assessment,
        SavingsRecommendationInput<'data>,
    )> = Vec::new();
    let mut recommendations = Vec::new();
    unique
        .try_reserve_exact(projections.len())
        .map_err(|_| CurrentSavingsError::Allocation)?;
    recommendations
        .try_reserve_exact(projections.len())
        .map_err(|_| CurrentSavingsError::Allocation)?;
    let mut unique_positions: Option<
        HashMap<(&inventory_core::inventory::ResourceKey, CheckId), usize>,
    > = None;
    for projection in projections {
        let current =
            crate::waste::priced_consumer::is_current_finding(current_view, &projection.finding);
        if !current {
            return Err(CurrentSavingsError::Projection(
                ProjectionError::FindingEvidenceMismatch,
            ));
        }
        let recommendation = projection
            .csv_recommendation(currency, billing_period)
            .map_err(CurrentSavingsError::Projection)?;
        let resource = projection.resource_key();
        let id = projection.check_id();
        let reference = projection.evidence_reference();
        let period = projection.period();
        let stable_id = projection.stable_id();
        let assessment = projection.assessment();
        let prior_position = match &unique_positions {
            Some(positions) => positions.get(&(resource, id)).copied(),
            None => unique
                .iter()
                .position(|(prior_resource, prior_id, _, _, _, _, _)| {
                    *prior_resource == resource && *prior_id == id
                }),
        };
        if let Some(position) = prior_position {
            let Some((_, _, prior_reference, prior_period, prior_stable_id, prior_assessment, _)) =
                unique.get(position)
            else {
                return Err(CurrentSavingsError::Allocation);
            };
            if *prior_reference != reference
                || *prior_period != period
                || *prior_stable_id != stable_id
                || *prior_assessment != assessment
            {
                return Err(CurrentSavingsError::ConflictingAssessment);
            }
            continue;
        }
        if unique_positions.is_none() && projections.len() > 1 {
            unique_positions = Some(HashMap::new());
        }
        if let Some(positions) = &mut unique_positions {
            positions
                .try_reserve(1)
                .map_err(|_| CurrentSavingsError::Allocation)?;
            positions.insert((resource, id), unique.len());
        }
        unique.push((
            resource,
            id,
            reference,
            period,
            stable_id,
            assessment,
            recommendation,
        ));
        recommendations.push(recommendation);
    }
    encode_savings_report_csv(current_view, safe_report, &recommendations)
        .map_err(CurrentSavingsError::Csv)
}

#[must_use]
pub fn savings_projection<'data>(
    current_view: &AssessmentView<'data>,
    observation: Observation<'data>,
) -> SavingsProjection<'data> {
    let assessment = assess(observation);
    let finding_bound =
        crate::waste::priced_consumer::is_current_finding(current_view, &observation.finding)
            && finding_binding_matches(&observation);
    let unpriced_reason = match assessment.price_component() {
        PriceComponent::NotApplicable => None,
        PriceComponent::Unpriced(reason) => Some(reason),
    };
    SavingsProjection {
        finding: observation.finding,
        assessment,
        finding_bound,
        unpriced_reason,
    }
}

#[must_use]
pub fn assess(observation: Observation<'_>) -> Assessment {
    let resource = observation.finding.resource();
    let mut result = Assessment {
        outcome: Outcome::Unknown(UnknownReason::FindingEvidenceMismatch),
        check_id: observation.evidence.check_id(),
    };
    if !finding_binding_matches(&observation) {
        result.outcome = Outcome::Unknown(UnknownReason::FindingEvidenceMismatch);
        return result;
    }
    let expected_kind = observation.evidence.kind();
    if observation.finding.resource().kind.as_str() != expected_kind {
        result.outcome = Outcome::Unknown(UnknownReason::WrongResourceKind);
        return result;
    }
    if observation
        .interval_end_ms
        .checked_sub(observation.interval_start_ms)
        != Some(LOOKBACK_MS)
    {
        result.outcome = Outcome::Unknown(UnknownReason::IncompleteObservationInterval);
        return result;
    }
    match observation.evidence {
        Evidence::Fsx {
            capacity_gib,
            minimum_free_bytes,
            interval_complete,
            dependency_scope_complete,
            protected,
            replica_present,
            unexpired_snapshots_present,
            performance_floor_required,
        } => {
            result.outcome = classify_fsx(FsxClassificationInput {
                kind: resource.kind.as_str(),
                source: observation.evidence_source,
                capacity_gib,
                minimum_free_bytes,
                interval_complete,
                dependency_scope_complete,
                protected,
                replica_present,
                unexpired_snapshots_present,
                performance_floor_required,
            });
        }
        Evidence::Kinesis {
            incoming_bytes,
            incoming_records,
            shard_count,
            mode,
            interval_complete,
            dependency_scope_complete,
            consumer_days,
            deletion_protected,
            retention_hours,
            producer_outage,
        } => {
            result.outcome = classify_kinesis(KinesisClassificationInput {
                kind: resource.kind.as_str(),
                source: observation.evidence_source,
                incoming_bytes,
                incoming_records,
                shard_count,
                mode,
                interval_complete,
                dependency_scope_complete,
                consumer_days,
                deletion_protected,
                retention_hours,
                producer_outage,
            });
        }
    }
    result
}

fn finding_binding_matches(observation: &Observation<'_>) -> bool {
    let finding = observation.finding.finding();
    let expected_rule = observation.evidence.check_id().as_str();
    finding.rule_id() == expected_rule.as_bytes()
        && finding.period() == observation.period
        && finding.evidence_source() == observation.evidence_source
        && finding.selected_provenance().evidence_reference() == observation.evidence_reference
        && finding.subject_key() == observation.finding.resource().id.as_str().as_bytes()
        && finding.selected_provenance().context().eligibility()
            == crate::evidence::fact::Eligibility::Eligible
        && finding.selected_provenance().observation().observed_at_ms()
            == observation.interval_end_ms
        && matches!(
            finding.selected_provenance().context().scope(),
            crate::evidence::fact::ResourceScope::Known(_),
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
struct FsxClassificationInput<'a> {
    kind: &'a str,
    source: &'a [u8],
    capacity_gib: Option<u64>,
    minimum_free_bytes: Option<u64>,
    interval_complete: bool,
    dependency_scope_complete: bool,
    protected: Option<bool>,
    replica_present: Option<bool>,
    unexpired_snapshots_present: Option<bool>,
    performance_floor_required: Option<bool>,
}

#[allow(
    clippy::too_many_arguments,
    reason = "the classifier mirrors the complete FSX evidence contract; its inputs are grouped at call boundaries"
)]
#[cfg_attr(inventory_verus, verus_verify)]
fn classify_fsx(input: FsxClassificationInput<'_>) -> Outcome {
    let FsxClassificationInput {
        kind,
        source,
        capacity_gib,
        minimum_free_bytes,
        interval_complete,
        dependency_scope_complete,
        protected,
        replica_present,
        unexpired_snapshots_present,
        performance_floor_required,
    } = input;
    if kind != FSX_KIND {
        return Outcome::NotMatched;
    }
    if source != FSX_SOURCE {
        return Outcome::Unknown(UnknownReason::WrongSource);
    }
    if !interval_complete {
        return Outcome::Unknown(UnknownReason::IncompleteObservationInterval);
    }
    if !dependency_scope_complete {
        return Outcome::Unknown(UnknownReason::IncompleteDependencyScope);
    }
    if !fsx_protection_allows_evaluation(protected) {
        return Outcome::NotMatched;
    }
    if !fsx_exclusions_absent(
        replica_present,
        unexpired_snapshots_present,
        performance_floor_required,
    ) {
        return if replica_present == Some(true)
            || unexpired_snapshots_present == Some(true)
            || performance_floor_required == Some(true)
        {
            Outcome::NotMatched
        } else {
            Outcome::Unknown(UnknownReason::MissingRequiredField)
        };
    }
    let Some((present_capacity_gib, free_bytes)) =
        fsx_required_fields(capacity_gib, minimum_free_bytes, protected)
    else {
        return Outcome::Unknown(UnknownReason::MissingRequiredField);
    };
    let Some(capacity_bytes) = fsx_capacity_bytes(present_capacity_gib) else {
        return Outcome::Unknown(UnknownReason::ArithmeticOverflow);
    };
    if !fsx_capacity_valid(free_bytes, capacity_bytes) {
        return Outcome::Unknown(UnknownReason::InvalidQuantity);
    }
    if free_capacity_at_least_eighty_percent(free_bytes, capacity_bytes) {
        Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            signal: Signal::FsxCapacityUnderused {
                free_bytes,
                capacity_bytes,
            },
        }
    } else {
        Outcome::NotMatched
    }
}

fn consumer_window_max(days: &ConsumerDays) -> u32 {
    days.window_max
}

fn consumer_history_complete(days: &ConsumerDays) -> bool {
    days.observed.iter().all(|seen| *seen)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
struct KinesisClassificationInput<'a> {
    kind: &'a str,
    source: &'a [u8],
    incoming_bytes: Option<u64>,
    incoming_records: Option<u64>,
    shard_count: Option<u64>,
    mode: Option<StreamMode>,
    interval_complete: bool,
    dependency_scope_complete: bool,
    consumer_days: ConsumerDays,
    deletion_protected: Option<bool>,
    retention_hours: Option<u64>,
    producer_outage: Option<bool>,
}

#[allow(
    clippy::too_many_arguments,
    reason = "the classifier mirrors the complete Kinesis evidence contract; its inputs are grouped at call boundaries"
)]
#[cfg_attr(inventory_verus, verus_verify)]
fn classify_kinesis(input: KinesisClassificationInput<'_>) -> Outcome {
    let KinesisClassificationInput {
        kind,
        source,
        incoming_bytes,
        incoming_records,
        shard_count,
        mode,
        interval_complete,
        dependency_scope_complete,
        consumer_days,
        deletion_protected,
        retention_hours,
        producer_outage,
    } = input;
    if kind != KINESIS_KIND {
        return Outcome::NotMatched;
    }
    if source != KINESIS_SOURCE {
        return Outcome::Unknown(UnknownReason::WrongSource);
    }
    if !kinesis_evidence_complete(interval_complete, dependency_scope_complete) {
        return if !interval_complete {
            Outcome::Unknown(UnknownReason::IncompleteObservationInterval)
        } else {
            Outcome::Unknown(UnknownReason::IncompleteDependencyScope)
        };
    }
    let Some((bytes, records, present_mode, protected, retention)) = kinesis_required_fields(
        incoming_bytes,
        incoming_records,
        mode,
        deletion_protected,
        retention_hours,
    ) else {
        return Outcome::Unknown(UnknownReason::MissingRequiredField);
    };
    let Some(shards) = kinesis_shard_count(present_mode, shard_count) else {
        return Outcome::Unknown(UnknownReason::MissingRequiredField);
    };
    if !kinesis_producer_active(producer_outage) {
        return if producer_outage == Some(true) {
            Outcome::NotMatched
        } else {
            Outcome::Unknown(UnknownReason::MissingRequiredField)
        };
    }
    let consumers = consumer_window_max(&consumer_days);
    if !kinesis_empty_signal(
        bytes,
        records,
        shards,
        present_mode,
        consumers,
        protected,
        retention,
    ) {
        return Outcome::NotMatched;
    }
    if !consumer_history_complete(&consumer_days) {
        return Outcome::Unknown(UnknownReason::IncompleteConsumerHistory);
    }
    Outcome::Observed {
        id: CheckId::KinesisEmptyStream,
        signal: Signal::KinesisEmpty {
            shard_count: shards,
            mode: present_mode,
        },
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn fsx_boundary_witness() {
        assert(Assessment {
            outcome: Outcome::Observed {
                id: CheckId::FsxStaleCapacity,
                signal: Signal::FsxCapacityUnderused { free_bytes: 90, capacity_bytes: 100 },
            },
            check_id: CheckId::FsxStaleCapacity,
        }.price_component() == PriceComponent::NotApplicable);
        assert(free_capacity_at_least_eighty_percent(80, 100));
        assert(!free_capacity_at_least_eighty_percent(79, 100));
    }

    proof fn fsx_classifier_witnesses() {
        let input = FsxClassificationInput {
            kind: FSX_KIND,
            source: FSX_SOURCE,
            capacity_gib: Some(100),
            minimum_free_bytes: Some(96 * 1_073_741_824),
            interval_complete: true,
            dependency_scope_complete: true,
            protected: Some(false),
            replica_present: Some(false),
            unexpired_snapshots_present: Some(false),
            performance_floor_required: Some(false),
        };
        assert(classify_fsx(FsxClassificationInput {
            minimum_free_bytes: Some(80 * 1_073_741_824),
            ..input
        }) == Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            signal: Signal::FsxCapacityUnderused { free_bytes: 80 * 1_073_741_824, capacity_bytes: 100 * 1_073_741_824 },
        });
        assert(classify_fsx(FsxClassificationInput {
            minimum_free_bytes: Some(79 * 1_073_741_824),
            ..input
        }) == Outcome::NotMatched);
        assert(classify_fsx(input) == Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            signal: Signal::FsxCapacityUnderused { free_bytes: 96 * 1_073_741_824, capacity_bytes: 100 * 1_073_741_824 },
        });
        assert(classify_fsx(FsxClassificationInput { capacity_gib: None, minimum_free_bytes: Some(96), ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
        assert(classify_fsx(FsxClassificationInput { capacity_gib: Some(0), minimum_free_bytes: Some(0), ..input })
            == Outcome::Unknown(UnknownReason::InvalidQuantity));
        assert(classify_fsx(FsxClassificationInput { capacity_gib: Some(1), minimum_free_bytes: Some(1_073_741_825), ..input })
            == Outcome::Unknown(UnknownReason::InvalidQuantity));
        assert(classify_fsx(FsxClassificationInput { capacity_gib: Some(u64::MAX), minimum_free_bytes: Some(0), ..input })
            == Outcome::Unknown(UnknownReason::ArithmeticOverflow));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), interval_complete: false, ..input })
            == Outcome::Unknown(UnknownReason::IncompleteObservationInterval));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), dependency_scope_complete: false, ..input })
            == Outcome::Unknown(UnknownReason::IncompleteDependencyScope));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), protected: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_fsx(FsxClassificationInput { kind: KINESIS_KIND, minimum_free_bytes: Some(96), ..input })
            == Outcome::NotMatched);
        assert(classify_fsx(FsxClassificationInput { source: KINESIS_SOURCE, minimum_free_bytes: Some(96), ..input })
            == Outcome::Unknown(UnknownReason::WrongSource));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), replica_present: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), unexpired_snapshots_present: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), performance_floor_required: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), replica_present: None, ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), unexpired_snapshots_present: None, ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
        assert(classify_fsx(FsxClassificationInput { minimum_free_bytes: Some(96), performance_floor_required: None, ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
    }

    proof fn kinesis_happy_witness() {
        let input = KinesisClassificationInput {
            kind: KINESIS_KIND,
            source: KINESIS_SOURCE,
            incoming_bytes: Some(0),
            incoming_records: Some(0),
            shard_count: Some(3),
            mode: Some(StreamMode::Provisioned),
            interval_complete: true,
            dependency_scope_complete: true,
            consumer_days: ConsumerDays {
                observed: [true; CONSUMER_HISTORY_DAYS],
                window_max: 0,
            },
            deletion_protected: Some(false),
            retention_hours: Some(24),
            producer_outage: Some(false),
        };
        assert(classify_kinesis(input) == Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty { shard_count: 3, mode: StreamMode::Provisioned },
        });
        assert(classify_kinesis(KinesisClassificationInput { incoming_bytes: None, ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
        assert(classify_kinesis(KinesisClassificationInput { interval_complete: false, ..input })
            == Outcome::Unknown(UnknownReason::IncompleteObservationInterval));
        assert(classify_kinesis(KinesisClassificationInput { dependency_scope_complete: false, ..input })
            == Outcome::Unknown(UnknownReason::IncompleteDependencyScope));
        assert(classify_kinesis(KinesisClassificationInput { deletion_protected: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput {
            consumer_days: ConsumerDays { window_max: 1, ..input.consumer_days },
            ..input
        }) == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { retention_hours: Some(25), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { incoming_bytes: Some(1), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { incoming_records: Some(1), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { shard_count: Some(0), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { kind: FSX_KIND, ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { source: FSX_SOURCE, ..input })
            == Outcome::Unknown(UnknownReason::WrongSource));
        assert(classify_kinesis(KinesisClassificationInput { producer_outage: Some(true), ..input })
            == Outcome::NotMatched);
        assert(classify_kinesis(KinesisClassificationInput { producer_outage: None, ..input })
            == Outcome::Unknown(UnknownReason::MissingRequiredField));
    }

    proof fn kinesis_failure_witnesses() {
        assert(!kinesis_empty_signal(0, 0, 3, StreamMode::Provisioned, 1, false, 24));
        assert(!kinesis_empty_signal(0, 0, 3, StreamMode::Provisioned, 0, true, 24));
        assert(!kinesis_empty_signal(0, 0, 3, StreamMode::Provisioned, 0, false, 25));
        assert(!kinesis_empty_signal(0, 0, 0, StreamMode::Provisioned, 0, false, 24));
    }

    proof fn kinesis_ondemand_witness() {
        assert(kinesis_empty_signal(0, 0, 0, StreamMode::OnDemand, 0, false, 24));
        assert(classify_kinesis(KinesisClassificationInput {
            kind: KINESIS_KIND,
            source: KINESIS_SOURCE,
            incoming_bytes: Some(0),
            incoming_records: Some(0),
            shard_count: None,
            mode: Some(StreamMode::OnDemand),
            interval_complete: true,
            dependency_scope_complete: true,
            consumer_days: ConsumerDays {
                observed: [true; CONSUMER_HISTORY_DAYS],
                window_max: 0,
            },
            deletion_protected: Some(false),
            retention_hours: Some(24),
            producer_outage: Some(false),
        }) == Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty { shard_count: 0, mode: StreamMode::OnDemand },
        });
        assert(Assessment { outcome: Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty { shard_count: 0, mode: StreamMode::OnDemand },
        }, check_id: CheckId::KinesisEmptyStream }.price_component()
            == PriceComponent::Unpriced(UnknownReason::UnsupportedPricingDimension));
        assert(Assessment { outcome: Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty { shard_count: 3, mode: StreamMode::Provisioned },
        }, check_id: CheckId::KinesisEmptyStream }.price_component()
            == PriceComponent::Unpriced(UnknownReason::MissingPrice));
    }

    proof fn kinesis_unknown_pricing_is_explicit() {
        assert(Assessment {
            outcome: Outcome::Unknown(UnknownReason::IncompleteObservationInterval),
            check_id: CheckId::KinesisEmptyStream,
        }.price_component() == PriceComponent::Unpriced(UnknownReason::IncompleteObservationInterval));
        assert(Assessment {
            outcome: Outcome::Unknown(UnknownReason::IncompleteDependencyScope),
            check_id: CheckId::KinesisEmptyStream,
        }.price_component() == PriceComponent::Unpriced(UnknownReason::IncompleteDependencyScope));
        assert(Assessment {
            outcome: Outcome::Unknown(UnknownReason::MissingRequiredField),
            check_id: CheckId::KinesisEmptyStream,
        }.price_component() == PriceComponent::Unpriced(UnknownReason::MissingRequiredField));
    }

    proof fn policy_rows_bind_distinct_ids_and_sources() {
        assert(POLICIES[0].id == CheckId::FsxStaleCapacity);
        assert(POLICIES[0].aws_source == FSX_SOURCE);
        assert(POLICIES[1].id == CheckId::KinesisEmptyStream);
        assert(POLICIES[1].aws_source == KINESIS_SOURCE);
        assert(POLICIES[0].id != POLICIES[1].id);
    }

    pub exec fn invoke_wother03_proof_witnesses() {
        policy_rows_bind_distinct_ids_and_sources();
        fsx_boundary_witness();
        fsx_classifier_witnesses();
        kinesis_happy_witness();
        kinesis_failure_witnesses();
        kinesis_ondemand_witness();
        kinesis_unknown_pricing_is_explicit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_capacity_threshold_includes_exact_boundary_without_overflow() {
        assert!(free_capacity_at_least_eighty_percent(80, 100));
        assert!(!free_capacity_at_least_eighty_percent(79, 100));
        assert!(free_capacity_at_least_eighty_percent(
            u64::MAX - u64::MAX / 5,
            u64::MAX
        ));
        assert!(!free_capacity_at_least_eighty_percent(101, 100));
    }
}
