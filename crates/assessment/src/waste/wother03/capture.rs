use super::{
    Assessment, AssessmentBatch, AssessmentBatchError, ConsumerSnapshot, Evidence, FSX_KIND,
    FSX_SOURCE, KINESIS_KIND, KINESIS_SOURCE, Observation, StreamMode, assess,
    assess_capture_batch, finding_binding_matches,
};
use crate::evidence::fact::{EvidenceReference, Finding};
use crate::evidence::meter::{
    FrameSeriesEvidence, MeterError, MetricUnit, ResourceEligibility, ResourceScope, SampleOrigin,
    SeriesStatus, SeriesWire, SourceCompleteness, classify_frame, decode_meter,
};
use crate::evidence::view::{AssessmentView, FindingResourceBinding, FindingView};
use crate::evidence::view::{SectionInput, ViewError};
use inventory_core::catalog::Catalog;
use inventory_core::inventory::ResourceKey;
use inventory_core::record::{KeyRef, ValueRef};
use inventory_read::model::StoredResource;

#[derive(Clone, Copy, Debug)]
pub struct MeterMetricBinding<'a> {
    pub series_index: usize,
    pub identity: MetricIdentity<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct MeterCapture<'a, 'm> {
    pub resource: CapturedResource<'a>,
    pub bindings: &'m [MeterMetricBinding<'m>],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub dependency_scope_complete: bool,
    pub consumer_samples: &'m [ConsumerSnapshot],
    pub frames: &'m [&'m [u8]],
}

#[derive(Debug, thiserror::Error)]
pub enum MeterCaptureError {
    #[error(transparent)]
    Meter(#[from] MeterError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    Batch(#[from] AssessmentBatchError),
    #[error("meter series index is duplicated or out of range")]
    InvalidSeriesIndex,
    #[error("meter value is not an exact nonnegative integer")]
    InvalidMeterValue,
    #[error("meter metric total overflowed")]
    MetricOverflow,
    #[error("meter window timestamps are invalid")]
    InvalidWindow,
    #[error("meter evidence reference differs from the finding provenance")]
    EvidenceReferenceMismatch,
    #[error("meter frame interval differs from the finding observation interval")]
    WindowMismatch,
    #[error("meter series does not support a validated observation")]
    InvalidSeriesEvidence,
}

pub fn assess_meter_wother03_batch<'a>(
    input: SectionInput<'a, '_>,
    finding_resources: &[FindingResourceBinding<'a>],
    request: MeterCapture<'a, '_>,
) -> Result<AssessmentBatch<'a>, MeterCaptureError> {
    let [binding] = finding_resources else {
        return Err(MeterCaptureError::EvidenceReferenceMismatch);
    };
    let finding = binding.finding();
    let provenance = finding.selected_provenance();
    if binding.resource() != &request.resource.stored.key
        || provenance.evidence_reference() != request.evidence_reference
        || finding.period() != request.period
    {
        return Err(MeterCaptureError::EvidenceReferenceMismatch);
    }
    let end = input.observed_at_ms;
    if provenance.observation().observed_at_ms() != end {
        return Err(MeterCaptureError::WindowMismatch);
    }
    let metrics = meter_metrics(&request, end)?;
    let captures = [CapturedAssessment {
        resource: request.resource,
        metrics: &metrics,
        evidence_reference: request.evidence_reference,
        period: request.period,
        dependency_scope_complete: request.dependency_scope_complete,
        consumer_samples: request.consumer_samples,
    }];
    assess_capture_batch(input, finding_resources, &captures).map_err(|error| match error {
        AssessmentBatchError::Capture(capture_error) => MeterCaptureError::Capture(capture_error),
        AssessmentBatchError::View(view_error) => MeterCaptureError::View(view_error),
        AssessmentBatchError::Allocation => MeterCaptureError::Capture(CaptureError::Allocation),
        AssessmentBatchError::FindingNotPublished => {
            MeterCaptureError::Batch(AssessmentBatchError::FindingNotPublished)
        }
        AssessmentBatchError::ConflictingCapture => {
            MeterCaptureError::Batch(AssessmentBatchError::ConflictingCapture)
        }
    })
}

fn meter_metrics<'m>(
    request: &MeterCapture<'_, 'm>,
    end: u64,
) -> Result<Vec<CapturedMetric<'m>>, MeterCaptureError> {
    if request.frames.is_empty() || request.frames.len() > 30 {
        return Err(MeterCaptureError::InvalidWindow);
    }
    let mut cursor = end
        .checked_sub(super::LOOKBACK_MS)
        .ok_or(MeterCaptureError::InvalidWindow)?;
    let mut metrics = prepare_meter_metrics(request, cursor, end)?;
    for bytes in request.frames {
        let frame = decode_meter(bytes)?;
        let start =
            u64::try_from(frame.window.start_ms()).map_err(|_| MeterCaptureError::InvalidWindow)?;
        let next = frame
            .window
            .end_ms()
            .checked_add(1)
            .and_then(|ms| u64::try_from(ms).ok())
            .ok_or(MeterCaptureError::InvalidWindow)?;
        if start != cursor || next > end {
            return Err(MeterCaptureError::WindowMismatch);
        }
        let classified = classify_frame(&frame)?;
        for (metric, binding) in metrics.iter_mut().zip(request.bindings) {
            let index = binding.series_index;
            let series = frame
                .series
                .get(index)
                .ok_or(MeterCaptureError::InvalidSeriesIndex)?;
            let row = classified
                .get(index)
                .ok_or(MeterCaptureError::InvalidSeriesIndex)?;
            append_meter_series(metric, series, row)?;
        }
        cursor = next;
    }
    if cursor != end {
        return Err(MeterCaptureError::WindowMismatch);
    }
    Ok(metrics)
}

fn prepare_meter_metrics<'m>(
    request: &MeterCapture<'_, 'm>,
    start: u64,
    end: u64,
) -> Result<Vec<CapturedMetric<'m>>, MeterCaptureError> {
    let key = &request.resource.stored.key;
    let policy = match key.kind.as_str() {
        FSX_KIND => Policy::Fsx,
        KINESIS_KIND => Policy::Kinesis,
        _ => return Err(CaptureError::InvalidMetricBinding.into()),
    };
    if request.bindings.len() > MAX_CAPTURED_METRICS {
        return Err(CaptureError::TooManyMetrics(request.bindings.len()).into());
    }
    let mut seen = [false; MAX_CAPTURED_METRICS];
    let mut metrics = Vec::new();
    metrics
        .try_reserve_exact(request.bindings.len())
        .map_err(|_| CaptureError::Allocation)?;
    for binding in request.bindings {
        let used = seen
            .get_mut(binding.series_index)
            .ok_or(MeterCaptureError::InvalidSeriesIndex)?;
        if std::mem::replace(used, true) {
            return Err(MeterCaptureError::InvalidSeriesIndex);
        }
        let identity = binding.identity;
        let role = metric_role(policy, identity.namespace, identity.metric_name)
            .ok_or(CaptureError::InvalidMetricBinding)?;
        if identity.resource_key != key
            || !matches!(identity.dimensions, [d] if d.name == role.dimension() && d.value == key.id.as_str())
        {
            return Err(CaptureError::InvalidMetricBinding.into());
        }
        metrics.push(CapturedMetric {
            identity,
            value: match role {
                MetricRole::FsxFree => MetricValue::MinimumBytes(u64::MAX),
                MetricRole::KinesisBytes => MetricValue::TotalBytes(0),
                MetricRole::KinesisRecords => MetricValue::TotalRecords(0),
            },
            interval_start_ms: start,
            interval_end_ms: end,
            provenance: MetricProvenance::Complete,
        });
    }
    Ok(metrics)
}

fn append_meter_series(
    metric: &mut CapturedMetric<'_>,
    series: &SeriesWire,
    row: &FrameSeriesEvidence<'_>,
) -> Result<(), MeterCaptureError> {
    let expected_unit = match metric.value {
        MetricValue::MinimumBytes(_) | MetricValue::TotalBytes(_) => MetricUnit::Bytes,
        MetricValue::TotalRecords(_) => MetricUnit::Count,
    };
    let origin = row.provenance;
    if !matches!(&origin.scope, ResourceScope::Known { id } if id == metric.identity.resource_key.id.as_str())
        || origin.source_id != "cloudwatch:GetMetricData"
        || !matches!(origin.origin, SampleOrigin::CloudWatchMetric { .. })
        || origin.metric_unit != expected_unit
    {
        return Err(MeterCaptureError::InvalidSeriesEvidence);
    }
    let evidence = &row.evidence;
    if series.samples.is_empty() {
        metric.provenance = MetricProvenance::Unknown;
        return Ok(());
    }
    if !matches!(origin.eligibility, ResourceEligibility::Eligible)
        || !matches!(origin.completeness, SourceCompleteness::Complete)
        || !matches!(
            evidence.status,
            SeriesStatus::Active | SeriesStatus::IdleZero
        )
        || evidence.present_buckets != evidence.expected_buckets
        || evidence.deduped_duplicates != 0
        || evidence.conflicting_buckets != 0
    {
        metric.provenance = MetricProvenance::Unknown;
        return Ok(());
    }
    for sample in &series.samples {
        let value = exact_meter_value(sample.value)?;
        match &mut metric.value {
            MetricValue::MinimumBytes(minimum) => *minimum = (*minimum).min(value),
            MetricValue::TotalBytes(total) | MetricValue::TotalRecords(total) => {
                *total = total
                    .checked_add(value)
                    .ok_or(MeterCaptureError::MetricOverflow)?;
            }
        }
    }
    Ok(())
}

fn exact_meter_value(value: f64) -> Result<u64, MeterCaptureError> {
    if value == 0.0 {
        return Ok(0);
    }
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 {
        return Err(MeterCaptureError::InvalidMeterValue);
    }
    let bits = value.to_bits();
    let exponent = bits >> 52;
    let significand = (bits & 0x000f_ffff_ffff_ffff) | (1_u64 << 52);
    let shift = u32::try_from(exponent.abs_diff(1023 + 52))
        .map_err(|_| MeterCaptureError::InvalidMeterValue)?;
    if exponent >= 1023 + 64 {
        return Err(MeterCaptureError::InvalidMeterValue);
    }
    if exponent >= 1023 + 52 {
        significand.checked_shl(shift)
    } else {
        significand.checked_shr(shift)
    }
    .ok_or(MeterCaptureError::InvalidMeterValue)
}

pub const MAX_CAPTURED_ASSESSMENTS: usize = 4096;
pub const MAX_CAPTURED_METRICS: usize = 64;
pub const MAX_METRIC_DIMENSIONS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricDimension<'a> {
    pub name: &'a str,
    pub value: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricIdentity<'a> {
    pub namespace: &'a str,
    pub metric_name: &'a str,
    pub dimensions: &'a [MetricDimension<'a>],
    pub resource_key: &'a ResourceKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricValue {
    MinimumBytes(u64),
    TotalBytes(u64),
    TotalRecords(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricProvenance {
    Complete,
    Partial,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedMetric<'a> {
    pub identity: MetricIdentity<'a>,
    pub value: MetricValue,
    pub interval_start_ms: u64,
    pub interval_end_ms: u64,
    pub provenance: MetricProvenance,
}

#[derive(Clone, Copy, Debug)]
pub struct CapturedResource<'a> {
    pub stored: &'a StoredResource,
    pub catalog: Option<Catalog<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct CapturedAssessment<'a, 'metrics> {
    pub resource: CapturedResource<'a>,
    pub metrics: &'metrics [CapturedMetric<'metrics>],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub dependency_scope_complete: bool,
    pub consumer_samples: &'metrics [ConsumerSnapshot],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AssessedCapture<'a> {
    observation: Observation<'a>,
    assessment: Assessment,
}

impl<'a> AssessedCapture<'a> {
    #[must_use]
    pub const fn observation(&self) -> Observation<'a> {
        self.observation
    }

    #[must_use]
    pub const fn assessment(&self) -> Assessment {
        self.assessment
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CaptureError {
    #[error("too many captured assessments: {0}")]
    TooManyAssessments(usize),
    #[error("too many captured metrics: {0}")]
    TooManyMetrics(usize),
    #[error("too many metric dimensions: {0}")]
    TooManyDimensions(usize),
    #[error("captured resource record is invalid")]
    InvalidRecord,
    #[error("captured resource catalog cannot resolve a field")]
    Catalog,
    #[error("captured resource field is duplicated: {0}")]
    DuplicateField(&'static str),
    #[error("captured resource field is invalid: {0}")]
    InvalidField(&'static str),
    #[error("captured metric does not match its policy value type: {0}")]
    InvalidMetricValue(&'static str),
    #[error("captured metric dimensions do not bind the full resource identity")]
    InvalidMetricBinding,
    #[error("captured metric interval is incomplete or inconsistent")]
    InvalidInterval,
    #[error("captured policy metric is duplicated: {0}")]
    DuplicateMetric(&'static str),
    #[error("captured policy metric is missing: {0}")]
    MissingMetric(&'static str),
    #[error("captured assessment matches multiple finding bindings")]
    AmbiguousFinding,
    #[error("captured assessment allocation failed")]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Policy {
    Fsx,
    Kinesis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MetricRole {
    FsxFree,
    KinesisBytes,
    KinesisRecords,
}

impl MetricRole {
    const fn name(self) -> &'static str {
        match self {
            Self::FsxFree => "FreeStorageCapacity",
            Self::KinesisBytes => "IncomingBytes",
            Self::KinesisRecords => "IncomingRecords",
        }
    }

    const fn dimension(self) -> &'static str {
        match self {
            Self::FsxFree => "FileSystemId",
            Self::KinesisBytes | Self::KinesisRecords => "StreamName",
        }
    }
}

pub(crate) struct PreparedCapture<'a> {
    finding: &'a Finding,
    resource: &'a ResourceKey,
    evidence_source: &'static [u8],
    evidence_reference: EvidenceReference,
    period: u64,
    interval_start_ms: u64,
    interval_end_ms: u64,
    evidence: Evidence,
}

impl<'a> PreparedCapture<'a> {
    pub(crate) const fn finding(&self) -> &'a Finding {
        self.finding
    }

    pub(crate) const fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    pub(crate) fn bind(&self, finding: &FindingView<'a>) -> AssessedCapture<'a> {
        let observation = Observation {
            finding: *finding,
            evidence_source: self.evidence_source,
            evidence_reference: self.evidence_reference,
            period: self.period,
            interval_start_ms: self.interval_start_ms,
            interval_end_ms: self.interval_end_ms,
            evidence: self.evidence,
        };
        let assessment = assess(observation);
        AssessedCapture {
            observation,
            assessment,
        }
    }
}

pub(crate) fn prepare_captures<'a>(
    view: &AssessmentView<'a>,
    captures: &[CapturedAssessment<'a, '_>],
) -> Result<Vec<PreparedCapture<'a>>, CaptureError> {
    if captures.len() > MAX_CAPTURED_ASSESSMENTS {
        return Err(CaptureError::TooManyAssessments(captures.len()));
    }
    let mut prepared = Vec::new();
    prepared
        .try_reserve_exact(captures.len())
        .map_err(|_| CaptureError::Allocation)?;
    for capture in captures {
        if let Some(present_capture) = prepare_capture(view, capture)? {
            prepared.push(present_capture);
        }
    }
    Ok(prepared)
}

fn prepare_capture<'a, 'metrics>(
    view: &AssessmentView<'a>,
    capture: &CapturedAssessment<'a, 'metrics>,
) -> Result<Option<PreparedCapture<'a>>, CaptureError> {
    if capture.metrics.len() > MAX_CAPTURED_METRICS {
        return Err(CaptureError::TooManyMetrics(capture.metrics.len()));
    }
    if let Some(dimensions) = capture
        .metrics
        .iter()
        .map(|metric| metric.identity.dimensions.len())
        .find(|dimensions| *dimensions > MAX_METRIC_DIMENSIONS)
    {
        return Err(CaptureError::TooManyDimensions(dimensions));
    }
    let stored = capture.resource.stored;
    let (policy, rule_source) = match stored.key.kind.as_str() {
        FSX_KIND => (Policy::Fsx, FSX_SOURCE),
        KINESIS_KIND => (Policy::Kinesis, KINESIS_SOURCE),
        _ => return Ok(None),
    };
    let Some(metrics) = capture_metrics(capture, policy)? else {
        return Ok(None);
    };
    let interval_start_ms = metrics.interval_start_ms;
    let interval_end_ms = metrics.interval_end_ms;
    let evidence = capture_evidence(capture, policy, &metrics)?;
    let mut matches = view.findings().filter(|finding| {
        finding.resource() == &stored.key
            && finding_binding_matches(&Observation {
                finding: *finding,
                evidence_source: rule_source,
                evidence_reference: capture.evidence_reference,
                period: capture.period,
                interval_start_ms,
                interval_end_ms,
                evidence,
            })
    });
    let Some(finding) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(CaptureError::AmbiguousFinding);
    }
    Ok(Some(PreparedCapture {
        finding: finding.finding(),
        resource: finding.resource(),
        evidence_source: rule_source,
        evidence_reference: capture.evidence_reference,
        period: capture.period,
        interval_start_ms,
        interval_end_ms,
        evidence,
    }))
}

struct CaptureMetrics {
    interval_start_ms: u64,
    interval_end_ms: u64,
    metrics_complete: bool,
    free_bytes: Option<u64>,
    incoming_bytes: Option<u64>,
    incoming_records: Option<u64>,
}

fn record_interval(
    interval: &mut Option<(u64, u64)>,
    metric: &CapturedMetric<'_>,
) -> Result<(), CaptureError> {
    let current = (metric.interval_start_ms, metric.interval_end_ms);
    if metric.interval_end_ms.checked_sub(metric.interval_start_ms) != Some(super::LOOKBACK_MS)
        || interval.is_some_and(|prior| prior != current)
    {
        return Err(CaptureError::InvalidInterval);
    }
    *interval = Some(current);
    Ok(())
}

fn bound_metric_value(
    metric: &CapturedMetric<'_>,
    role: MetricRole,
    resource_id: &str,
) -> Result<u64, CaptureError> {
    let [dimension] = metric.identity.dimensions else {
        return Err(CaptureError::InvalidMetricBinding);
    };
    if dimension.name != role.dimension() || dimension.value != resource_id {
        return Err(CaptureError::InvalidMetricBinding);
    }
    match (role, metric.value) {
        (MetricRole::FsxFree, MetricValue::MinimumBytes(value))
        | (MetricRole::KinesisBytes, MetricValue::TotalBytes(value))
        | (MetricRole::KinesisRecords, MetricValue::TotalRecords(value)) => Ok(value),
        _ => Err(CaptureError::InvalidMetricValue(role.name())),
    }
}

fn insert_metric_value(
    slot: &mut Option<u64>,
    value: u64,
    role: MetricRole,
) -> Result<(), CaptureError> {
    if slot.replace(value).is_some() {
        return Err(CaptureError::DuplicateMetric(role.name()));
    }
    Ok(())
}

fn required_role_name(policy: Policy) -> &'static str {
    match policy {
        Policy::Fsx => MetricRole::FsxFree.name(),
        Policy::Kinesis => MetricRole::KinesisBytes.name(),
    }
}

fn capture_metrics(
    capture: &CapturedAssessment<'_, '_>,
    policy: Policy,
) -> Result<Option<CaptureMetrics>, CaptureError> {
    let stored = capture.resource.stored;
    let mut has_associated_metric = false;
    let mut metrics_complete = true;
    let mut interval = None;
    let mut unrelated_interval = None;
    let mut free_bytes = None;
    let mut incoming_bytes = None;
    let mut incoming_records = None;
    for metric in capture.metrics {
        if metric.identity.resource_key != &stored.key {
            continue;
        }
        let Some(role) = metric_role(
            policy,
            metric.identity.namespace,
            metric.identity.metric_name,
        ) else {
            record_interval(&mut unrelated_interval, metric)?;
            continue;
        };
        has_associated_metric = true;
        let value = bound_metric_value(metric, role, stored.key.id.as_str())?;
        record_interval(&mut interval, metric)?;
        let slot = match role {
            MetricRole::FsxFree => &mut free_bytes,
            MetricRole::KinesisBytes => &mut incoming_bytes,
            MetricRole::KinesisRecords => &mut incoming_records,
        };
        insert_metric_value(slot, value, role)?;
        if metric.provenance != MetricProvenance::Complete {
            metrics_complete = false;
        }
    }
    if !has_associated_metric {
        if capture.metrics.is_empty() {
            return Err(CaptureError::MissingMetric(required_role_name(policy)));
        }
        let Some(present_unrelated_interval) = unrelated_interval else {
            return Ok(None);
        };
        interval = Some(present_unrelated_interval);
    }
    let (interval_start_ms, interval_end_ms) = interval.ok_or(CaptureError::InvalidInterval)?;
    Ok(Some(CaptureMetrics {
        interval_start_ms,
        interval_end_ms,
        metrics_complete,
        free_bytes,
        incoming_bytes,
        incoming_records,
    }))
}

fn capture_evidence(
    capture: &CapturedAssessment<'_, '_>,
    policy: Policy,
    metrics: &CaptureMetrics,
) -> Result<Evidence, CaptureError> {
    let CaptureMetrics {
        interval_start_ms,
        interval_end_ms,
        metrics_complete,
        free_bytes,
        incoming_bytes,
        incoming_records,
    } = *metrics;
    let fields = resource_fields(capture.resource.stored, capture.resource.catalog.as_ref())?;
    let evidence = match policy {
        Policy::Fsx => Evidence::Fsx {
            capacity_gib: optional_u64(fields.storage_capacity.as_ref(), "StorageCapacity")?,
            minimum_free_bytes: free_bytes.filter(|_| metrics_complete),
            interval_complete: metrics_complete,
            dependency_scope_complete: capture.dependency_scope_complete,
            protected: optional_bool(
                fields.deletion_protection.as_ref(),
                "DeletionProtectionEnabled",
            )?,
            replica_present: optional_bool(
                fields.replicas_configured.as_ref(),
                "ReplicasConfigured",
            )?,
            unexpired_snapshots_present: optional_bool(
                fields.unexpired_snapshots.as_ref(),
                "UnexpiredSnapshots",
            )?,
            performance_floor_required: optional_bool(
                fields.performance_floor_required.as_ref(),
                "PerformanceFloorRequired",
            )?,
        },
        Policy::Kinesis => Evidence::Kinesis {
            incoming_bytes: incoming_bytes.filter(|_| metrics_complete),
            incoming_records: incoming_records.filter(|_| metrics_complete),
            shard_count: optional_u64(fields.open_shard_count.as_ref(), "OpenShardCount")?,
            mode: optional_mode(fields.stream_mode.as_ref())?,
            interval_complete: metrics_complete,
            dependency_scope_complete: capture.dependency_scope_complete,
            consumer_days: super::consumer_days_from_snapshots(
                capture.consumer_samples.iter().copied().chain(
                    optional_u32(fields.consumer_count.as_ref(), "ConsumerCount")?.map(|count| {
                        super::ConsumerSnapshot {
                            observed_at_ms: interval_end_ms,
                            count,
                        }
                    }),
                ),
                interval_start_ms,
                interval_end_ms,
            ),
            deletion_protected: optional_bool(
                fields.deletion_protection.as_ref(),
                "DeletionProtectionEnabled",
            )?,
            retention_hours: optional_u64(fields.retention_hours.as_ref(), "RetentionPeriodHours")?,
            producer_outage: optional_bool(
                fields.producer_outage_observed.as_ref(),
                "ProducerOutageObserved",
            )?,
        },
    };
    Ok(evidence)
}

fn metric_role(policy: Policy, namespace: &str, metric_name: &str) -> Option<MetricRole> {
    match (policy, namespace, metric_name) {
        (Policy::Fsx, "AWS/FSx", "FreeStorageCapacity") => Some(MetricRole::FsxFree),
        (Policy::Kinesis, "AWS/Kinesis", "IncomingBytes") => Some(MetricRole::KinesisBytes),
        (Policy::Kinesis, "AWS/Kinesis", "IncomingRecords") => Some(MetricRole::KinesisRecords),
        _ => None,
    }
}

#[derive(Default)]
struct ResourceFields<'a> {
    storage_capacity: Option<ValueRef<'a>>,
    open_shard_count: Option<ValueRef<'a>>,
    stream_mode: Option<ValueRef<'a>>,
    consumer_count: Option<ValueRef<'a>>,
    deletion_protection: Option<ValueRef<'a>>,
    retention_hours: Option<ValueRef<'a>>,
    replicas_configured: Option<ValueRef<'a>>,
    unexpired_snapshots: Option<ValueRef<'a>>,
    performance_floor_required: Option<ValueRef<'a>>,
    producer_outage_observed: Option<ValueRef<'a>>,
}

fn resource_fields<'a>(
    stored: &'a StoredResource,
    catalog: Option<&Catalog<'_>>,
) -> Result<ResourceFields<'a>, CaptureError> {
    let mut fields = ResourceFields::default();
    for entry in stored
        .record
        .root()
        .try_iter()
        .map_err(|_| CaptureError::InvalidRecord)?
    {
        let (key, value) = entry.map_err(|_| CaptureError::InvalidRecord)?;
        let name = match key {
            KeyRef::Name(name) => name,
            KeyRef::Field(id) => catalog
                .ok_or(CaptureError::Catalog)?
                .field_name(id)
                .map_err(|_| CaptureError::Catalog)?,
        };
        match name {
            "StorageCapacity" => put(&mut fields.storage_capacity, &value, "StorageCapacity")?,
            "OpenShardCount" => put(&mut fields.open_shard_count, &value, "OpenShardCount")?,
            "StreamMode" => put(&mut fields.stream_mode, &value, "StreamMode")?,
            "ConsumerCount" => put(&mut fields.consumer_count, &value, "ConsumerCount")?,
            "DeletionProtectionEnabled" => put(
                &mut fields.deletion_protection,
                &value,
                "DeletionProtectionEnabled",
            )?,
            "RetentionPeriodHours" => {
                put(&mut fields.retention_hours, &value, "RetentionPeriodHours")?
            }
            "ReplicasConfigured" => put(
                &mut fields.replicas_configured,
                &value,
                "ReplicasConfigured",
            )?,
            "UnexpiredSnapshots" => put(
                &mut fields.unexpired_snapshots,
                &value,
                "UnexpiredSnapshots",
            )?,
            "PerformanceFloorRequired" => put(
                &mut fields.performance_floor_required,
                &value,
                "PerformanceFloorRequired",
            )?,
            "ProducerOutageObserved" => put(
                &mut fields.producer_outage_observed,
                &value,
                "ProducerOutageObserved",
            )?,
            _ => {}
        }
    }
    Ok(fields)
}

fn put<'a>(
    slot: &mut Option<ValueRef<'a>>,
    value: &ValueRef<'a>,
    name: &'static str,
) -> Result<(), CaptureError> {
    if slot.replace(*value).is_some() {
        return Err(CaptureError::DuplicateField(name));
    }
    Ok(())
}

fn optional_u64(
    value: Option<&ValueRef<'_>>,
    name: &'static str,
) -> Result<Option<u64>, CaptureError> {
    match value {
        None => Ok(None),
        Some(ValueRef::Int(int_value)) => u64::try_from(*int_value)
            .map(Some)
            .map_err(|_| CaptureError::InvalidField(name)),
        Some(_) => Err(CaptureError::InvalidField(name)),
    }
}

fn optional_u32(
    value: Option<&ValueRef<'_>>,
    name: &'static str,
) -> Result<Option<u32>, CaptureError> {
    match value {
        None => Ok(None),
        Some(ValueRef::Int(int_value)) => u32::try_from(*int_value)
            .map(Some)
            .map_err(|_| CaptureError::InvalidField(name)),
        Some(_) => Err(CaptureError::InvalidField(name)),
    }
}

fn optional_bool(
    value: Option<&ValueRef<'_>>,
    name: &'static str,
) -> Result<Option<bool>, CaptureError> {
    match value {
        None => Ok(None),
        Some(ValueRef::Bool(bool_value)) => Ok(Some(*bool_value)),
        Some(_) => Err(CaptureError::InvalidField(name)),
    }
}

fn optional_mode(value: Option<&ValueRef<'_>>) -> Result<Option<StreamMode>, CaptureError> {
    match value {
        None => Ok(None),
        Some(ValueRef::Text("PROVISIONED")) => Ok(Some(StreamMode::Provisioned)),
        Some(ValueRef::Text("ON_DEMAND")) => Ok(Some(StreamMode::OnDemand)),
        Some(_) => Err(CaptureError::InvalidField("StreamMode")),
    }
}

#[cfg(test)]
mod tests {
    use super::{MeterCaptureError, exact_meter_value};

    #[test]
    fn integral_meter_values_use_the_full_unsigned_range_without_wrapping() {
        assert_eq!(
            exact_meter_value(9_007_199_254_740_992.0).ok(),
            Some(1_u64 << 53)
        );
        assert_eq!(
            exact_meter_value(9_223_372_036_854_775_808.0).ok(),
            Some(1_u64 << 63)
        );
        assert_eq!(
            exact_meter_value(f64::from_bits((1087_u64 << 52) - 1)).ok(),
            Some(u64::MAX - 2047)
        );
        for value in [18_446_744_073_709_551_616.0, f64::MAX, -1.0, 0.25, f64::NAN] {
            assert!(matches!(
                exact_meter_value(value),
                Err(MeterCaptureError::InvalidMeterValue)
            ));
        }
    }
}
