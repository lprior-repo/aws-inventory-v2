pub mod decision;

#[cfg(kani)]
pub mod proofs;

pub use decision::{
    CODE_ACTIVE, CODE_DELAYED, CODE_IDLE_ZERO, CODE_MISSING, CODE_PARTIAL, bucket_index,
};

pub const CBOR_VERSION: u8 = 2;
pub const MAX_SERIES: usize = 64;
pub const MAX_POINTS: usize = 512;
pub const MAX_BUCKETS: u32 = 512;
pub const MAX_METADATA_TEXT_BYTES: usize = 256;
pub const MAX_ENCODED_BYTES: usize = 1_000_000;
pub const BUCKET_MS_MIN: i64 = 60_000;
pub const BUCKET_MS_MAX: i64 = 86_400_000;
pub const WINDOW_SPAN_MAX_MS: i64 = 604_800_000;
pub const LAG_BOUND_MS_MAX: i64 = 604_800_000;
pub const TS_ABS_MAX_MS: i64 = 253_402_300_799_999;
pub const VALUE_ABS_MAX: f64 = 1.0e15;

const UNIT_SECONDS_CODE: u8 = 0;
const UNIT_MILLIS_CODE: u8 = 1;
const METRIC_COUNT_CODE: u8 = 0;
const METRIC_BYTES_CODE: u8 = 1;
const METRIC_MILLISECONDS_CODE: u8 = 2;
const METRIC_SECONDS_CODE: u8 = 3;
const METRIC_PERCENT_CODE: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampUnit {
    Seconds,
    Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesStatus {
    IdleZero,
    Missing,
    Partial,
    Delayed,
    Active,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub timestamp_ms: i64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    start_ms: i64,
    end_ms: i64,
    bucket_ms: i64,
    count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesEvidence {
    pub status: SeriesStatus,
    pub expected_buckets: u32,
    pub present_buckets: u32,
    pub missing_buckets: u32,
    pub deduped_duplicates: u32,
    pub conflicting_buckets: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricUnit {
    Count,
    Bytes,
    Milliseconds,
    Seconds,
    Percent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceScope {
    Known {
        id: String,
    },
    Unknown {
        explanation: String,
        evidence_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceEligibility {
    Eligible,
    Default,
    Ineligible {
        explanation: String,
        evidence_id: String,
    },
    Unknown {
        explanation: String,
        evidence_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCompleteness {
    Complete,
    Partial {
        explanation: String,
        evidence_id: String,
    },
    Unknown {
        explanation: String,
        evidence_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesProvenance {
    pub source_id: String,
    pub source_evidence_id: String,
    pub metric_unit: MetricUnit,
    pub scope: ResourceScope,
    pub eligibility: ResourceEligibility,
    pub completeness: SourceCompleteness,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeriesWire {
    pub unit: TimestampUnit,
    pub provenance: SeriesProvenance,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSeriesEvidence<'a> {
    pub timestamp_unit: TimestampUnit,
    pub provenance: &'a SeriesProvenance,
    pub evidence: SeriesEvidence,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterFrame {
    pub window: Window,
    pub watermark_ms: i64,
    pub lag_bound_ms: i64,
    pub series: Vec<SeriesWire>,
}

#[derive(Debug, thiserror::Error)]
pub enum MeterError {
    #[error("window span {0} ms exceeds bound")]
    WindowSpan(i64),
    #[error("bucket {0} ms outside bounded range")]
    BucketMs(i64),
    #[error("bucket count {0} exceeds bound")]
    BucketCount(u32),
    #[error("half-open window must contain at least one timestamp")]
    EmptyWindow,
    #[error("timestamp arithmetic overflow")]
    TimestampOverflow,
    #[error("timestamp {0} ms outside bounded range")]
    TimestampRange(i64),
    #[error("sample timestamp outside window")]
    SampleOutsideWindow,
    #[error("value {0} not finite or outside bounded magnitude")]
    ValueRange(f64),
    #[error("series count {0} exceeds bound")]
    SeriesCount(usize),
    #[error("point count {0} exceeds bound")]
    PointCount(usize),
    #[error("watermark {0} ms outside bounded range")]
    WatermarkRange(i64),
    #[error("lag bound {0} ms outside bounded range")]
    LagBound(i64),
    #[error("unsupported cbor version {0}")]
    Version(u8),
    #[error("unknown unit code {0}")]
    UnknownUnit(u8),
    #[error("unknown metric unit code {0}")]
    UnknownMetricUnit(u8),
    #[error("invalid source provenance")]
    InvalidProvenance,
    #[error("allocation failed")]
    Allocation,
    #[error("malformed cbor structure")]
    Malformed,
    #[error("cbor decode failed")]
    Decode,
    #[error("cbor encode failed")]
    Encode,
    #[error("trailing cbor bytes at offset {0}")]
    TrailingData(usize),
    #[error("seconds timestamp not aligned to 1000ms boundary: {0}")]
    SecondsNotAligned(i64),
    #[error("unknown classification code {0}")]
    UnknownCode(u32),
}

impl Window {
    pub fn from_half_open(
        start_ms: i64,
        end_exclusive_ms: i64,
        bucket_ms: i64,
    ) -> Result<Self, MeterError> {
        if end_exclusive_ms <= start_ms {
            return Err(MeterError::EmptyWindow);
        }
        if !(BUCKET_MS_MIN..=BUCKET_MS_MAX).contains(&bucket_ms) {
            return Err(MeterError::BucketMs(bucket_ms));
        }
        let span = end_exclusive_ms
            .checked_sub(start_ms)
            .ok_or(MeterError::TimestampOverflow)?;
        if span.checked_rem(bucket_ms) != Some(0) {
            return Err(MeterError::WindowSpan(span));
        }
        let inclusive_end = end_exclusive_ms
            .checked_sub(1)
            .ok_or(MeterError::TimestampOverflow)?;
        Self::new(start_ms, inclusive_end, bucket_ms)
    }

    pub fn new(start_ms: i64, end_ms: i64, bucket_ms: i64) -> Result<Self, MeterError> {
        if !(BUCKET_MS_MIN..=BUCKET_MS_MAX).contains(&bucket_ms) {
            return Err(MeterError::BucketMs(bucket_ms));
        }
        let span = end_ms
            .checked_sub(start_ms)
            .ok_or(MeterError::TimestampOverflow)?;
        if !(0..=WINDOW_SPAN_MAX_MS).contains(&span) {
            return Err(MeterError::WindowSpan(span));
        }
        if start_ms
            .checked_abs()
            .ok_or(MeterError::TimestampOverflow)?
            > TS_ABS_MAX_MS
        {
            return Err(MeterError::TimestampRange(start_ms));
        }
        if end_ms.checked_abs().ok_or(MeterError::TimestampOverflow)? > TS_ABS_MAX_MS {
            return Err(MeterError::TimestampRange(end_ms));
        }
        let buckets = span
            .checked_div(bucket_ms)
            .ok_or(MeterError::TimestampOverflow)?
            .checked_add(1)
            .ok_or(MeterError::TimestampOverflow)?;
        let count = u32::try_from(buckets).map_err(|_| MeterError::TimestampOverflow)?;
        if count > MAX_BUCKETS {
            return Err(MeterError::BucketCount(count));
        }
        Ok(Self {
            start_ms,
            end_ms,
            bucket_ms,
            count,
        })
    }

    pub fn start_ms(&self) -> i64 {
        self.start_ms
    }

    pub fn end_ms(&self) -> i64 {
        self.end_ms
    }

    pub fn bucket_ms(&self) -> i64 {
        self.bucket_ms
    }

    pub fn bucket_count(&self) -> u32 {
        self.count
    }

    pub fn bucket_of(&self, ts_ms: i64) -> Option<u32> {
        if ts_ms < self.start_ms || ts_ms > self.end_ms {
            return None;
        }
        let idx = bucket_index(ts_ms, self.start_ms, self.bucket_ms, self.count);
        if idx < 0 {
            None
        } else {
            u32::try_from(idx).ok()
        }
    }
}

pub fn align_timestamp(unit: TimestampUnit, raw: i64) -> Result<i64, MeterError> {
    let millis = match unit {
        TimestampUnit::Seconds => raw
            .checked_mul(1_000)
            .ok_or(MeterError::TimestampOverflow)?,
        TimestampUnit::Millis => raw,
    };
    if millis.checked_abs().ok_or(MeterError::TimestampOverflow)? > TS_ABS_MAX_MS {
        return Err(MeterError::TimestampRange(millis));
    }
    Ok(millis)
}

fn validate_value(value: f64) -> Result<(), MeterError> {
    if !value.is_finite() || value.abs() > VALUE_ABS_MAX {
        return Err(MeterError::ValueRange(value));
    }
    Ok(())
}

fn validate_metadata_text(text: &str) -> Result<(), MeterError> {
    if text.trim().is_empty() || text.len() > MAX_METADATA_TEXT_BYTES {
        return Err(MeterError::InvalidProvenance);
    }
    Ok(())
}

fn validate_provenance(provenance: &SeriesProvenance) -> Result<bool, MeterError> {
    validate_metadata_text(&provenance.source_id)?;
    validate_metadata_text(&provenance.source_evidence_id)?;
    let scope_known = match &provenance.scope {
        ResourceScope::Known { id } => {
            validate_metadata_text(id)?;
            true
        }
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            validate_metadata_text(explanation)?;
            validate_metadata_text(evidence_id)?;
            false
        }
    };
    let eligible = match &provenance.eligibility {
        ResourceEligibility::Eligible => true,
        ResourceEligibility::Default => false,
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        }
        | ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => {
            validate_metadata_text(explanation)?;
            validate_metadata_text(evidence_id)?;
            false
        }
    };
    match &provenance.completeness {
        SourceCompleteness::Complete => {}
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        }
        | SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => {
            validate_metadata_text(explanation)?;
            validate_metadata_text(evidence_id)?;
        }
    }
    Ok(scope_known && eligible && matches!(&provenance.completeness, SourceCompleteness::Complete))
}

fn validate_series_input(window: &Window, series: &SeriesWire) -> Result<bool, MeterError> {
    let trusted = validate_provenance(&series.provenance)?;
    if series.samples.len() > MAX_POINTS {
        return Err(MeterError::PointCount(series.samples.len()));
    }
    for sample in &series.samples {
        validate_value(sample.value)?;
        align_timestamp(TimestampUnit::Millis, sample.timestamp_ms)?;
        if series.unit == TimestampUnit::Seconds && sample.timestamp_ms % 1_000 != 0 {
            return Err(MeterError::SecondsNotAligned(sample.timestamp_ms));
        }
        if window.bucket_of(sample.timestamp_ms).is_none() {
            return Err(MeterError::SampleOutsideWindow);
        }
    }
    Ok(trusted)
}

use decision::{Bucket, Summary};

impl Summary {
    fn finish(self, expected: u32, watermark: i64, lag: i64) -> Result<SeriesEvidence, MeterError> {
        let (code, missing) = decision::classify_summary(&self, expected, watermark, lag)
            .ok_or(MeterError::Malformed)?;
        let status = match code {
            CODE_DELAYED => SeriesStatus::Delayed,
            CODE_MISSING => SeriesStatus::Missing,
            CODE_PARTIAL => SeriesStatus::Partial,
            CODE_IDLE_ZERO => SeriesStatus::IdleZero,
            CODE_ACTIVE => SeriesStatus::Active,
            unknown => return Err(MeterError::UnknownCode(unknown)),
        };
        Ok(SeriesEvidence {
            status,
            expected_buckets: expected,
            present_buckets: self.present,
            missing_buckets: missing,
            deduped_duplicates: self.duplicates,
            conflicting_buckets: self.conflicts,
        })
    }
}

fn validate_clock(watermark: i64, lag: i64) -> Result<(), MeterError> {
    if watermark
        .checked_abs()
        .ok_or(MeterError::TimestampOverflow)?
        > TS_ABS_MAX_MS
    {
        return Err(MeterError::WatermarkRange(watermark));
    }
    if !(0..=LAG_BOUND_MS_MAX).contains(&lag) {
        return Err(MeterError::LagBound(lag));
    }
    Ok(())
}

fn classify_series_into(
    window: &Window,
    samples: &[Sample],
    watermark_ms: i64,
    lag_bound_ms: i64,
    buckets: &mut [Bucket],
) -> Result<SeriesEvidence, MeterError> {
    if samples.len() > MAX_POINTS {
        return Err(MeterError::PointCount(samples.len()));
    }
    let expected = usize::try_from(window.bucket_count()).map_err(|_| MeterError::Malformed)?;
    if buckets.len() != expected {
        return Err(MeterError::Malformed);
    }
    let mut summary = Summary::default();
    let mut observed_latest = None;
    let mut observed_nonzero = false;
    for &sample in samples {
        validate_value(sample.value)?;
        let value_bits = sample.value.to_bits();
        observed_latest = Some(match observed_latest {
            Some(last) if last > sample.timestamp_ms => last,
            _ => sample.timestamp_ms,
        });
        observed_nonzero |= value_bits & 0x7fff_ffff_ffff_ffff != 0;
        let idx = window
            .bucket_of(sample.timestamp_ms)
            .ok_or(MeterError::SampleOutsideWindow)?;
        let index = usize::try_from(idx).map_err(|_| MeterError::Malformed)?;
        let bucket = buckets.get_mut(index).ok_or(MeterError::Malformed)?;
        let (next_bucket, next_summary) = decision::observe(
            summary,
            *bucket,
            sample.timestamp_ms,
            value_bits,
        );
        *bucket = next_bucket;
        summary = next_summary;
    }
    let (observed_present, observed_conflicts) = buckets.iter().fold(
        (0usize, 0usize),
        |(present, conflicts), bucket| match bucket {
            Bucket::Empty => (present, conflicts),
            Bucket::Value(_) => (present.saturating_add(1), conflicts),
            Bucket::Conflict => (present.saturating_add(1), conflicts.saturating_add(1)),
        },
    );
    let observed_present = u32::try_from(observed_present).map_err(|_| MeterError::Malformed)?;
    let observed_duplicates = u32::try_from(samples.len())
        .map_err(|_| MeterError::Malformed)?
        .checked_sub(observed_present)
        .ok_or(MeterError::Malformed)?;
    let observed_conflicts = u32::try_from(observed_conflicts).map_err(|_| MeterError::Malformed)?;
    if !decision::matches_fold(
        &summary,
        observed_present,
        observed_duplicates,
        observed_conflicts,
        observed_latest,
        observed_nonzero,
    ) {
        return Err(MeterError::Malformed);
    }
    summary.finish(window.bucket_count(), watermark_ms, lag_bound_ms)
}

fn allocate_buckets(window: &Window) -> Result<Vec<Bucket>, MeterError> {
    let count = usize::try_from(window.bucket_count()).map_err(|_| MeterError::Malformed)?;
    let mut buckets = Vec::new();
    buckets
        .try_reserve_exact(count)
        .map_err(|_| MeterError::Allocation)?;
    buckets.resize(count, Bucket::Empty);
    Ok(buckets)
}

pub fn classify_frame(frame: &MeterFrame) -> Result<Vec<FrameSeriesEvidence<'_>>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    validate_clock(frame.watermark_ms, frame.lag_bound_ms)?;
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(frame.series.len())
        .map_err(|_| MeterError::Allocation)?;
    if frame.series.is_empty() {
        return Ok(evidence);
    }
    let mut buckets = None;
    for series in &frame.series {
        let trusted = validate_series_input(&frame.window, series)?;
        let mut row = if series.samples.is_empty() {
            Summary::default().finish(
                frame.window.bucket_count(),
                frame.watermark_ms,
                frame.lag_bound_ms,
            )?
        } else {
            let scratch = match buckets.as_mut() {
                Some(scratch) => scratch,
                None => buckets.insert(allocate_buckets(&frame.window)?),
            };
            scratch.fill(Bucket::Empty);
            classify_series_into(
                &frame.window,
                &series.samples,
                frame.watermark_ms,
                frame.lag_bound_ms,
                scratch,
            )?
        };
        if !trusted {
            row.status = SeriesStatus::Unverified;
        }
        evidence.push(FrameSeriesEvidence {
            timestamp_unit: series.unit,
            provenance: &series.provenance,
            evidence: row,
        });
    }
    Ok(evidence)
}

fn unit_code(unit: TimestampUnit) -> u8 {
    match unit {
        TimestampUnit::Seconds => UNIT_SECONDS_CODE,
        TimestampUnit::Millis => UNIT_MILLIS_CODE,
    }
}

fn metric_unit_code(unit: MetricUnit) -> u8 {
    match unit {
        MetricUnit::Count => METRIC_COUNT_CODE,
        MetricUnit::Bytes => METRIC_BYTES_CODE,
        MetricUnit::Milliseconds => METRIC_MILLISECONDS_CODE,
        MetricUnit::Seconds => METRIC_SECONDS_CODE,
        MetricUnit::Percent => METRIC_PERCENT_CODE,
    }
}

fn encode_text(encoder: &mut minicbor::Encoder<Vec<u8>>, text: &str) -> Result<(), MeterError> {
    encoder.str(text).map_err(|_| MeterError::Encode)?;
    Ok(())
}

fn encoded_capacity(frame: &MeterFrame) -> Result<usize, MeterError> {
    frame.series.iter().try_fold(128usize, |total, series| {
        if series.samples.len() > MAX_POINTS {
            return Err(MeterError::PointCount(series.samples.len()));
        }
        validate_provenance(&series.provenance)?;
        for sample in &series.samples {
            validate_value(sample.value)?;
            align_timestamp(TimestampUnit::Millis, sample.timestamp_ms)?;
            if frame.window.bucket_of(sample.timestamp_ms).is_none() {
                return Err(MeterError::SampleOutsideWindow);
            }
            if series.unit == TimestampUnit::Seconds && sample.timestamp_ms % 1_000 != 0 {
                return Err(MeterError::SecondsNotAligned(sample.timestamp_ms));
            }
        }
        let sample_bytes = series
            .samples
            .len()
            .checked_mul(19)
            .ok_or(MeterError::Encode)?;
        let metadata_bytes = MAX_METADATA_TEXT_BYTES
            .checked_mul(8)
            .ok_or(MeterError::Encode)?;
        let series_bytes = sample_bytes
            .checked_add(metadata_bytes)
            .and_then(|value| value.checked_add(128))
            .ok_or(MeterError::Encode)?;
        total.checked_add(series_bytes).ok_or(MeterError::Encode)
    })
}

pub fn encode_meter(frame: &MeterFrame) -> Result<Vec<u8>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    validate_clock(frame.watermark_ms, frame.lag_bound_ms)?;
    let reserve = encoded_capacity(frame)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(reserve)
        .map_err(|_| MeterError::Allocation)?;
    let mut encoder = minicbor::Encoder::new(output);
    encoder.array(5).map_err(|_| MeterError::Encode)?;
    encoder.u8(CBOR_VERSION).map_err(|_| MeterError::Encode)?;
    encoder.array(3).map_err(|_| MeterError::Encode)?;
    encoder
        .i64(frame.window.start_ms())
        .map_err(|_| MeterError::Encode)?;
    encoder
        .i64(frame.window.end_ms())
        .map_err(|_| MeterError::Encode)?;
    encoder
        .i64(frame.window.bucket_ms())
        .map_err(|_| MeterError::Encode)?;
    encoder
        .i64(frame.watermark_ms)
        .map_err(|_| MeterError::Encode)?;
    encoder
        .i64(frame.lag_bound_ms)
        .map_err(|_| MeterError::Encode)?;
    encoder
        .array(u64::try_from(frame.series.len()).map_err(|_| MeterError::Encode)?)
        .map_err(|_| MeterError::Encode)?;
    for series in &frame.series {
        encoder.array(3).map_err(|_| MeterError::Encode)?;
        encoder
            .u8(unit_code(series.unit))
            .map_err(|_| MeterError::Encode)?;
        encoder
            .array(u64::try_from(series.samples.len()).map_err(|_| MeterError::Encode)?)
            .map_err(|_| MeterError::Encode)?;
        for sample in &series.samples {
            let wire_ts = match series.unit {
                TimestampUnit::Seconds if sample.timestamp_ms % 1_000 != 0 => {
                    return Err(MeterError::SecondsNotAligned(sample.timestamp_ms));
                }
                TimestampUnit::Seconds => sample.timestamp_ms / 1_000,
                TimestampUnit::Millis => sample.timestamp_ms,
            };
            encoder.array(2).map_err(|_| MeterError::Encode)?;
            encoder.i64(wire_ts).map_err(|_| MeterError::Encode)?;
            encoder.f64(sample.value).map_err(|_| MeterError::Encode)?;
        }
        encode_provenance(&mut encoder, &series.provenance)?;
    }
    Ok(encoder.into_writer())
}

fn encode_provenance(
    encoder: &mut minicbor::Encoder<Vec<u8>>,
    provenance: &SeriesProvenance,
) -> Result<(), MeterError> {
    encoder.array(6).map_err(|_| MeterError::Encode)?;
    encode_text(encoder, &provenance.source_id)?;
    encode_text(encoder, &provenance.source_evidence_id)?;
    encoder
        .u8(metric_unit_code(provenance.metric_unit))
        .map_err(|_| MeterError::Encode)?;
    match &provenance.scope {
        ResourceScope::Known { id } => {
            encoder.array(2).map_err(|_| MeterError::Encode)?;
            encoder.u8(0).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, id)?;
        }
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder.array(3).map_err(|_| MeterError::Encode)?;
            encoder.u8(1).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, explanation)?;
            encode_text(encoder, evidence_id)?;
        }
    }
    match &provenance.eligibility {
        ResourceEligibility::Eligible => {
            encoder.array(1).map_err(|_| MeterError::Encode)?;
            encoder.u8(0).map_err(|_| MeterError::Encode)?;
        }
        ResourceEligibility::Default => {
            encoder.array(1).map_err(|_| MeterError::Encode)?;
            encoder.u8(1).map_err(|_| MeterError::Encode)?;
        }
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        } => {
            encoder.array(3).map_err(|_| MeterError::Encode)?;
            encoder.u8(2).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, explanation)?;
            encode_text(encoder, evidence_id)?;
        }
        ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder.array(3).map_err(|_| MeterError::Encode)?;
            encoder.u8(3).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, explanation)?;
            encode_text(encoder, evidence_id)?;
        }
    }
    match &provenance.completeness {
        SourceCompleteness::Complete => {
            encoder.array(1).map_err(|_| MeterError::Encode)?;
            encoder.u8(0).map_err(|_| MeterError::Encode)?;
        }
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        } => {
            encoder.array(3).map_err(|_| MeterError::Encode)?;
            encoder.u8(1).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, explanation)?;
            encode_text(encoder, evidence_id)?;
        }
        SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder.array(3).map_err(|_| MeterError::Encode)?;
            encoder.u8(2).map_err(|_| MeterError::Encode)?;
            encode_text(encoder, explanation)?;
            encode_text(encoder, evidence_id)?;
        }
    }
    Ok(())
}

fn decode_text(decoder: &mut minicbor::Decoder<'_>) -> Result<String, MeterError> {
    let value = decoder.str().map_err(|_| MeterError::Decode)?;
    validate_metadata_text(value)?;
    let mut text = String::new();
    text.try_reserve_exact(value.len())
        .map_err(|_| MeterError::Allocation)?;
    text.push_str(value);
    Ok(text)
}

fn decode_provenance(decoder: &mut minicbor::Decoder<'_>) -> Result<SeriesProvenance, MeterError> {
    if array_len(decoder)? != 6 {
        return Err(MeterError::Malformed);
    }
    let source_id = decode_text(decoder)?;
    let source_evidence_id = decode_text(decoder)?;
    let metric_unit = match decoder.u8().map_err(|_| MeterError::Decode)? {
        METRIC_COUNT_CODE => MetricUnit::Count,
        METRIC_BYTES_CODE => MetricUnit::Bytes,
        METRIC_MILLISECONDS_CODE => MetricUnit::Milliseconds,
        METRIC_SECONDS_CODE => MetricUnit::Seconds,
        METRIC_PERCENT_CODE => MetricUnit::Percent,
        other => return Err(MeterError::UnknownMetricUnit(other)),
    };
    let scope = match array_len(decoder)? {
        2 => {
            if decoder.u8().map_err(|_| MeterError::Decode)? != 0 {
                return Err(MeterError::Malformed);
            }
            ResourceScope::Known {
                id: decode_text(decoder)?,
            }
        }
        3 => {
            if decoder.u8().map_err(|_| MeterError::Decode)? != 1 {
                return Err(MeterError::Malformed);
            }
            ResourceScope::Unknown {
                explanation: decode_text(decoder)?,
                evidence_id: decode_text(decoder)?,
            }
        }
        _ => return Err(MeterError::Malformed),
    };
    let eligibility = match array_len(decoder)? {
        1 => match decoder.u8().map_err(|_| MeterError::Decode)? {
            0 => ResourceEligibility::Eligible,
            1 => ResourceEligibility::Default,
            _ => return Err(MeterError::Malformed),
        },
        3 => {
            let tag = decoder.u8().map_err(|_| MeterError::Decode)?;
            let explanation = decode_text(decoder)?;
            let evidence_id = decode_text(decoder)?;
            match tag {
                2 => ResourceEligibility::Ineligible {
                    explanation,
                    evidence_id,
                },
                3 => ResourceEligibility::Unknown {
                    explanation,
                    evidence_id,
                },
                _ => return Err(MeterError::Malformed),
            }
        }
        _ => return Err(MeterError::Malformed),
    };
    let completeness = match array_len(decoder)? {
        1 => match decoder.u8().map_err(|_| MeterError::Decode)? {
            0 => SourceCompleteness::Complete,
            _ => return Err(MeterError::Malformed),
        },
        3 => {
            let tag = decoder.u8().map_err(|_| MeterError::Decode)?;
            let explanation = decode_text(decoder)?;
            let evidence_id = decode_text(decoder)?;
            match tag {
                1 => SourceCompleteness::Partial {
                    explanation,
                    evidence_id,
                },
                2 => SourceCompleteness::Unknown {
                    explanation,
                    evidence_id,
                },
                _ => return Err(MeterError::Malformed),
            }
        }
        _ => return Err(MeterError::Malformed),
    };
    let provenance = SeriesProvenance {
        source_id,
        source_evidence_id,
        metric_unit,
        scope,
        eligibility,
        completeness,
    };
    validate_provenance(&provenance)?;
    Ok(provenance)
}

fn array_len(decoder: &mut minicbor::Decoder<'_>) -> Result<usize, MeterError> {
    let count = decoder
        .array()
        .map_err(|_| MeterError::Decode)?
        .ok_or(MeterError::Malformed)?;
    usize::try_from(count).map_err(|_| MeterError::Malformed)
}

fn decode_series(
    decoder: &mut minicbor::Decoder<'_>,
    window: &Window,
) -> Result<SeriesWire, MeterError> {
    if array_len(decoder)? != 3 {
        return Err(MeterError::Malformed);
    }
    let unit = match decoder.u8().map_err(|_| MeterError::Decode)? {
        UNIT_SECONDS_CODE => TimestampUnit::Seconds,
        UNIT_MILLIS_CODE => TimestampUnit::Millis,
        other => return Err(MeterError::UnknownUnit(other)),
    };
    let points = array_len(decoder)?;
    if points > MAX_POINTS {
        return Err(MeterError::PointCount(points));
    }
    let mut samples = Vec::new();
    samples
        .try_reserve_exact(points)
        .map_err(|_| MeterError::Allocation)?;
    for _ in 0..points {
        if array_len(decoder)? != 2 {
            return Err(MeterError::Malformed);
        }
        let raw_ts = decoder.i64().map_err(|_| MeterError::Decode)?;
        let value = decoder.f64().map_err(|_| MeterError::Decode)?;
        let timestamp_ms = align_timestamp(unit, raw_ts)?;
        validate_value(value)?;
        samples.push(Sample {
            timestamp_ms,
            value,
        });
    }
    let provenance = decode_provenance(decoder)?;
    let series = SeriesWire {
        unit,
        provenance,
        samples,
    };
    validate_series_input(window, &series)?;
    Ok(series)
}

pub fn decode_meter(bytes: &[u8]) -> Result<MeterFrame, MeterError> {
    if bytes.len() > MAX_ENCODED_BYTES {
        return Err(MeterError::Malformed);
    }
    let mut decoder = minicbor::Decoder::new(bytes);
    let frame_len = decoder
        .array()
        .map_err(|_| MeterError::Decode)?
        .ok_or(MeterError::Malformed)?;
    if frame_len != 5 {
        return Err(MeterError::Malformed);
    }
    let version = decoder.u8().map_err(|_| MeterError::Decode)?;
    if version != CBOR_VERSION {
        return Err(MeterError::Version(version));
    }
    let window_len = decoder
        .array()
        .map_err(|_| MeterError::Decode)?
        .ok_or(MeterError::Malformed)?;
    if window_len != 3 {
        return Err(MeterError::Malformed);
    }
    let start_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let end_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let bucket_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let window = Window::new(start_ms, end_ms, bucket_ms)?;
    let watermark_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let lag_bound_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    validate_clock(watermark_ms, lag_bound_ms)?;
    let series_len = array_len(&mut decoder)?;
    if series_len > MAX_SERIES {
        return Err(MeterError::SeriesCount(series_len));
    }
    let mut series = Vec::new();
    series
        .try_reserve_exact(series_len)
        .map_err(|_| MeterError::Allocation)?;
    for _ in 0..series_len {
        series.push(decode_series(&mut decoder, &window)?);
    }
    if decoder.position() != bytes.len() {
        return Err(MeterError::TrailingData(decoder.position()));
    }
    Ok(MeterFrame {
        window,
        watermark_ms,
        lag_bound_ms,
        series,
    })
}
