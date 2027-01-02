#[cfg(inventory_verus)]
use vstd::prelude::*;

mod cloudwatch;
use cloudwatch::{CloudWatchPeriod, validate_cloudwatch_period, validate_source_window};
mod codec;
pub mod decision;
pub mod publication;

pub use codec::{decode_meter, encode_meter};

#[cfg(kani)]
mod upper_bound;

#[cfg(kani)]
pub mod proofs;

pub use decision::{
    CODE_ACTIVE, CODE_DELAYED, CODE_IDLE_ZERO, CODE_MISSING, CODE_PARTIAL, bucket_index,
};

pub const CBOR_VERSION: u8 = 3;
pub const MAX_SERIES: usize = 64;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_POINTS: usize = 512;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_BUCKETS: u32 = 512;
pub const MAX_METADATA_TEXT_BYTES: usize = 256;
pub const MAX_ENCODED_BYTES: usize = 1_000_000;
pub const BUCKET_MS_MIN: i64 = 1_000;
pub const BUCKET_MS_MAX: i64 = 86_400_000;
pub const WINDOW_SPAN_MAX_MS: i64 = 604_800_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LAG_BOUND_MS_MAX: i64 = 604_800_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const TS_ABS_MAX_MS: i64 = 253_402_300_799_999;
#[cfg_attr(inventory_verus, verus_verify)]
const VALUE_ABS_MAX_BITS: u64 = 0x430c_6bf5_2634_0000;
pub const VALUE_ABS_MAX: f64 = f64::from_bits(VALUE_ABS_MAX_BITS);

const UNIT_SECONDS_CODE: u8 = 0;
const UNIT_MILLIS_CODE: u8 = 1;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampUnit {
    Seconds,
    Millis,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesStatus {
    IdleZero,
    Missing,
    Partial,
    Delayed,
    Active,
    Unverified,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub timestamp_ms: i64,
    pub value: f64,
}

record! {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Window {
        start_ms: i64 => value,
        end_ms: i64 => value,
        bucket_ms: i64 => value,
        count: u32,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesEvidence {
    pub status: SeriesStatus,
    pub expected_buckets: u32,
    pub present_buckets: u32,
    pub missing_buckets: u32,
    pub deduped_duplicates: u32,
    pub conflicting_buckets: u32,
}

macro_rules! metric_units {
    ($($variant:ident = $code:literal),+ $(,)?) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum MetricUnit {
            $($variant),+
        }

        impl MetricUnit {
            const fn code(self) -> u8 {
                match self {
                    $(Self::$variant => $code),+
                }
            }

            fn from_code(code: u8) -> Result<Self, MeterError> {
                match code {
                    $($code => Ok(Self::$variant),)+
                    other => Err(MeterError::UnknownMetricUnit(other)),
                }
            }
        }
    };
}

metric_units! {
    Count = 0, Bytes = 1, Milliseconds = 2, Seconds = 3, Percent = 4, Microseconds = 5,
    Kilobytes = 6, Megabytes = 7, Gigabytes = 8, Terabytes = 9,
    Bits = 10, Kilobits = 11, Megabits = 12, Gigabits = 13, Terabits = 14,
    BytesPerSecond = 15, KilobytesPerSecond = 16, MegabytesPerSecond = 17,
    GigabytesPerSecond = 18, TerabytesPerSecond = 19, BitsPerSecond = 20,
    KilobitsPerSecond = 21, MegabitsPerSecond = 22, GigabitsPerSecond = 23,
    TerabitsPerSecond = 24, CountPerSecond = 25, None = 26,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleOrigin {
    Observed,
    Derived,
    Unknown,
    CloudWatchMetric {
        requested_start_ms: i64,
        requested_at_ms: i64,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesProvenance {
    pub source_id: String,
    pub source_evidence_id: String,
    pub origin: SampleOrigin,
    pub metric_unit: MetricUnit,
    pub scope: ResourceScope,
    pub eligibility: ResourceEligibility,
    pub completeness: SourceCompleteness,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, thiserror::Error)]
pub enum MeterError {
    #[error("window span {0} ms exceeds bound")]
    WindowSpan(i64),
    #[error("bucket {0} ms outside bounded range")]
    BucketMs(i64),
    #[error("expected the provider-effective CloudWatch start, got unaligned {0} ms")]
    UnalignedStart(i64),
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
    #[error("sample timestamp {0} ms exceeds watermark")]
    SampleAfterWatermark(i64),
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
    pub fn from_cloudwatch(
        effective_start_ms: i64,
        end_exclusive_ms: i64,
        period_seconds: u32,
    ) -> Result<Self, MeterError> {
        let bucket_ms = i64::from(period_seconds)
            .checked_mul(1_000)
            .ok_or(MeterError::TimestampOverflow)?;
        validate_cloudwatch_period(effective_start_ms, bucket_ms, CloudWatchPeriod::MetricQuery)?;
        Self::from_half_open(effective_start_ms, end_exclusive_ms, bucket_ms)
    }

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
        validate_window_end(end_ms)?;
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

    #[must_use]
    pub fn bucket_count(&self) -> u32 {
        self.count
    }

    #[must_use]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (end_ms < TS_ABS_MAX_MS),
    match result {
        Ok(()) => {
            let closing_clock = Clock { as_of_ms: TS_ABS_MAX_MS, lag_ms: 1 };
            valid_clock(&closing_clock) && closing_clock.as_of_ms > end_ms
        },
        Err(MeterError::TimestampRange(rejected)) => rejected == end_ms && end_ms >= TS_ABS_MAX_MS,
        Err(_) => false,
    },
))]
fn validate_window_end(end_ms: i64) -> Result<(), MeterError> {
    if decision::watermark_closes_window(TS_ABS_MAX_MS, end_ms) {
        Ok(())
    } else {
        Err(MeterError::TimestampRange(end_ms))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == timestamp_in_range(timestamp_millis(unit, raw)),
    match result {
        Ok(ms) => ms as int == timestamp_millis(unit, raw),
        Err(_) => true,
    },
))]
pub fn align_timestamp(unit: TimestampUnit, raw: i64) -> Result<i64, MeterError> {
    let millis = match unit {
        TimestampUnit::Seconds => raw
            .checked_mul(1_000)
            .ok_or(MeterError::TimestampOverflow)?,
        TimestampUnit::Millis => raw,
    };
    if millis == i64::MIN {
        return Err(MeterError::TimestampOverflow);
    }
    if !(-TS_ABS_MAX_MS..=TS_ABS_MAX_MS).contains(&millis) {
        return Err(MeterError::TimestampRange(millis));
    }
    Ok(millis)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == admissible_value_bits(bits),))]
fn value_bits_in_range(bits: u64) -> bool {
    bits & 0x7fff_ffff_ffff_ffff <= VALUE_ABS_MAX_BITS
}

fn validated_value_bits(value: f64) -> Result<u64, MeterError> {
    let bits = value.to_bits();
    if value_bits_in_range(bits) {
        Ok(bits)
    } else {
        Err(MeterError::ValueRange(value))
    }
}

fn validate_metadata_text(text: &str) -> Result<(), MeterError> {
    if text.len() > MAX_METADATA_TEXT_BYTES || text.trim().is_empty() {
        return Err(MeterError::InvalidProvenance);
    }
    Ok(())
}

fn validate_provenance(provenance: &SeriesProvenance) -> Result<(), MeterError> {
    validate_metadata_text(&provenance.source_id)?;
    validate_metadata_text(&provenance.source_evidence_id)?;
    match &provenance.scope {
        ResourceScope::Known { id } => validate_metadata_text(id)?,
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            validate_metadata_text(explanation)?;
            validate_metadata_text(evidence_id)?;
        }
    }
    match &provenance.eligibility {
        ResourceEligibility::Eligible | ResourceEligibility::Default => {}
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
        }
    }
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
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(trusted => ensures trusted == trusted_provenance(provenance),))]
fn provenance_trusted(provenance: &SeriesProvenance) -> bool {
    matches!(
        provenance.origin,
        SampleOrigin::Observed | SampleOrigin::CloudWatchMetric { .. }
    ) && matches!(&provenance.scope, ResourceScope::Known { .. })
        && matches!(&provenance.eligibility, ResourceEligibility::Eligible)
        && matches!(&provenance.completeness, SourceCompleteness::Complete)
}

use decision::{Bucket, Summary};

#[cfg_attr(inventory_verus, verus_verify)]
struct Clock {
    as_of_ms: i64,
    lag_ms: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct SeriesVerdict {
    summary: Summary,
    #[cfg(inventory_verus)]
    samples: Ghost<Seq<(i64, u64)>>,
}
#[cfg_attr(inventory_verus, verus_verify)]
struct SeriesContext<'a> {
    window: &'a Window,
    unit: TimestampUnit,
    clock: &'a Clock,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn timestamp_millis(unit: TimestampUnit, raw: i64) -> int {
        match unit {
            TimestampUnit::Millis => raw as int,
            TimestampUnit::Seconds => raw as int * 1_000,
        }
    }

    pub open spec fn timestamp_in_range(ms: int) -> bool {
        -(TS_ABS_MAX_MS as int) <= ms <= TS_ABS_MAX_MS as int
    }

    spec fn admissible_value_bits(bits: u64) -> bool {
        bits & 0x7fff_ffff_ffff_ffff <= VALUE_ABS_MAX_BITS
    }

    spec fn unit_aligned(unit: TimestampUnit, ms: i64) -> bool {
        unit == TimestampUnit::Millis || ms % 1_000 == 0
    }

    spec fn trusted_provenance(provenance: &SeriesProvenance) -> bool {
        &&& (provenance.origin is Observed || provenance.origin is CloudWatchMetric)
        &&& provenance.scope is Known
        &&& provenance.eligibility is Eligible
        &&& provenance.completeness is Complete
    }

    spec fn valid_clock(clock: &Clock) -> bool {
        -TS_ABS_MAX_MS <= clock.as_of_ms <= TS_ABS_MAX_MS
            && 0 <= clock.lag_ms <= LAG_BOUND_MS_MAX
    }

    spec fn late_at(latest: Option<i64>, clock: &Clock, complete: bool, end: i64) -> bool {
        if complete {
            end as int + 1 < clock.as_of_ms as int - clock.lag_ms as int
        } else {
            match latest {
                Some(last) => (last as int) < clock.as_of_ms as int - clock.lag_ms as int,
                None => false,
            }
        }
    }

    spec fn complete_idle_period(window: &Window, origin: SampleOrigin) -> bool {
        let span = window.end_ms as int - window.start_ms as int + 1;
        !(origin is CloudWatchMetric)
            || (0 < span <= i64::MAX && span == window.bucket_ms as int * window.count as int)
    }

    spec fn idle_window_ready(window: &Window, clock: &Clock, origin: SampleOrigin) -> bool {
        clock.as_of_ms > window.end_ms && complete_idle_period(window, origin)
    }

    spec fn status_for(trusted: bool, late: bool, present: int, expected: int, all_zero: bool, idle_ready: bool) -> SeriesStatus {
        if !trusted { SeriesStatus::Unverified }
        else if late { SeriesStatus::Delayed }
        else if present == 0 { SeriesStatus::Missing }
        else if present < expected { SeriesStatus::Partial }
        else if !all_zero { SeriesStatus::Active }
        else if idle_ready { SeriesStatus::IdleZero }
        else { SeriesStatus::Partial }
    }

    spec fn sample_admissible(sample: (i64, u64), unit: TimestampUnit, bounds: (i64, i64, i64, u32), watermark: i64) -> bool {
        &&& admissible_value_bits(sample.1)
        &&& timestamp_in_range(sample.0 as int)
        &&& unit_aligned(unit, sample.0)
        &&& bounds.0 <= sample.0 <= bounds.1
        &&& sample.0 <= watermark
        &&& 0 <= decision::exact_bucket_index(sample.0, bounds.0, bounds.2, bounds.3 as int) < bounds.3
    }

    spec fn zero_samples(samples: Seq<(i64, u64)>) -> bool {
        forall |i: int| 0 <= i < samples.len() ==> (#[trigger] samples[i]).1 & 0x7fff_ffff_ffff_ffff == 0
    }

    spec fn projection_total<F: Fn(f64) -> u64>(input: Seq<Sample>, project: F) -> bool {
        forall |i: int| 0 <= i < input.len() ==>
            project.requires(((#[trigger] input[i]).value,))
    }

    spec fn projected_sample<F: Fn(f64) -> u64>(recorded: (i64, u64), actual: Sample, project: F) -> bool {
        recorded.0 == actual.timestamp_ms && project.ensures((actual.value,), recorded.1)
    }

    spec fn input_prefix<F: Fn(f64) -> u64>(recorded: Seq<(i64, u64)>, input: Seq<Sample>, project: F) -> bool {
        &&& recorded.len() <= input.len()
        &&& forall |i: int| 0 <= i < recorded.len() ==>
            projected_sample(#[trigger] recorded[i], input[i], project)
    }

    proof fn extend_input_prefix<F: Fn(f64) -> u64>(
        recorded: Seq<(i64, u64)>, input: Seq<Sample>, project: F, next: (i64, u64),
    )
        requires
            input_prefix(recorded, input, project),
            recorded.len() < input.len(),
            projected_sample(next, input[recorded.len() as int], project),
        ensures input_prefix(recorded.push(next), input, project),
    {
        let extended = recorded.push(next);
        assert forall |i: int| 0 <= i < extended.len() implies
            projected_sample(#[trigger] extended[i], input[i], project) by {
            if i < recorded.len() {
                assert(extended[i] == recorded[i]);
            } else {
                assert(i == recorded.len());
                assert(extended[i] == next);
            }
        };
    }

    spec fn rejected_series_input<F: Fn(f64) -> u64>(
        window: &Window, series: &SeriesWire, clock: &Clock, project: F,
    ) -> bool {
        let input = series.samples@;
        let bounds = (window.start_ms, window.end_ms, window.bucket_ms, window.count);
        exists |i: int, bits: u64| 0 <= i < input.len()
            && #[trigger] project.ensures((input[i].value,), bits)
            && !sample_admissible((input[i].timestamp_ms, bits), series.unit, bounds, clock.as_of_ms)
    }

    spec fn series_row_matches(
        row: SeriesEvidence, samples: Seq<(i64, u64)>, window: &Window, series: &SeriesWire, clock: &Clock,
    ) -> bool {
        let bounds = (window.start_ms, window.end_ms, window.bucket_ms, window.count);
        let full = forall |i: int| 0 <= i < window.count ==> #[trigger] sample_in_bucket(samples, bounds, i);
        &&& forall |i: int| 0 <= i < samples.len() ==>
            sample_admissible(#[trigger] samples[i], series.unit, bounds, clock.as_of_ms)
        &&& row.expected_buckets == window.count
        &&& row.present_buckets as int + row.missing_buckets as int == window.count
        &&& row.present_buckets as int + row.deduped_duplicates as int == samples.len()
        &&& row.conflicting_buckets <= row.deduped_duplicates
        &&& (row.missing_buckets == 0 <==> full)
        &&& row.status == status_for(trusted_provenance(&series.provenance),
            late_at(latest_observation(samples), clock, row.missing_buckets == 0, window.end_ms),
            row.present_buckets as int, window.count as int, zero_samples(samples),
            idle_window_ready(window, clock, series.provenance.origin))
        &&& (row.status == SeriesStatus::IdleZero <==> trusted_provenance(&series.provenance)
            && !late_at(latest_observation(samples), clock, true, window.end_ms)
            && full && zero_samples(samples) && idle_window_ready(window, clock, series.provenance.origin))
    }

    proof fn extend_zero_samples(samples: Seq<(i64, u64)>, sample: (i64, u64))
        ensures zero_samples(samples.push(sample)) <==>
            zero_samples(samples) && sample.1 & 0x7fff_ffff_ffff_ffff == 0,
    {
        let extended = samples.push(sample);
        assert(extended[samples.len() as int] == sample);
        if zero_samples(extended) {
            assert(sample.1 & 0x7fff_ffff_ffff_ffff == 0);
            assert forall |i: int| 0 <= i < samples.len() implies
                (#[trigger] samples[i]).1 & 0x7fff_ffff_ffff_ffff == 0 by {
                assert(extended[i] == samples[i]);
            };
        }
        if zero_samples(samples) && sample.1 & 0x7fff_ffff_ffff_ffff == 0 {
            assert forall |i: int| 0 <= i < extended.len() implies
                (#[trigger] extended[i]).1 & 0x7fff_ffff_ffff_ffff == 0 by {
                if i < samples.len() { assert(extended[i] == samples[i]); }
            };
        }
    }

    spec fn sample_in_bucket(samples: Seq<(i64, u64)>, bounds: (i64, i64, i64, u32), bucket: int) -> bool {
        exists |i: int| 0 <= i < samples.len()
            && decision::exact_bucket_index((#[trigger] samples[i]).0, bounds.0, bounds.2, bounds.3 as int) == bucket
    }

    spec fn latest_observation(samples: Seq<(i64, u64)>) -> Option<i64>
        decreases samples.len(),
    {
        if samples.len() == 0 { None }
        else {
            let ts = samples.last().0;
            Some(match latest_observation(samples.drop_last()) {
                Some(last) if last > ts => last,
                _ => ts,
            })
        }
    }

    spec fn observed_buckets(samples: Seq<(i64, u64)>, bounds: (i64, i64, i64, u32), buckets: Seq<Bucket>) -> bool {
        forall |i: int| 0 <= i < buckets.len() ==>
            (#[trigger] buckets[i] != Bucket::Empty <==> sample_in_bucket(samples, bounds, i))
    }

    spec fn verdict_state(verdict: SeriesVerdict, buckets: Seq<Bucket>, bounds: (i64, i64, i64, u32), unit: TimestampUnit, watermark: i64) -> bool {
        let samples = verdict.samples@;
        let summary = verdict.summary;
        &&& buckets.len() == bounds.3 as int
        &&& decision::prefix_summary_state(buckets, summary)
        &&& summary.present as int + summary.duplicates as int == samples.len()
        &&& !summary.nonzero == decision::all_zero_or_empty(buckets)
        &&& decision::all_zero_or_empty(buckets) == zero_samples(samples)
        &&& summary.latest == latest_observation(samples)
        &&& observed_buckets(samples, bounds, buckets)
        &&& (forall |i: int| 0 <= i < samples.len() ==> sample_admissible(#[trigger] samples[i], unit, bounds, watermark))
    }

    proof fn extend_observed_buckets(
        samples: Seq<(i64, u64)>, sample: (i64, u64), bounds: (i64, i64, i64, u32), before: Seq<Bucket>, target: int, updated: Bucket,
    )
        requires
            0 <= target < before.len(),
            observed_buckets(samples, bounds, before),
            target == decision::exact_bucket_index(sample.0, bounds.0, bounds.2, bounds.3 as int),
            updated != Bucket::Empty,
        ensures observed_buckets(samples.push(sample), bounds, before.update(target, updated)),
    {
        let after = before.update(target, updated);
        let extended = samples.push(sample);
        assert(extended[samples.len() as int] == sample);
        assert forall |i: int| 0 <= i < after.len() implies
            (#[trigger] after[i] != Bucket::Empty <==> sample_in_bucket(extended, bounds, i)) by {
            if i == target {
                assert(after[i] == updated);
                assert(sample_in_bucket(extended, bounds, i)) by {
                    assert(decision::exact_bucket_index(extended[samples.len() as int].0, bounds.0, bounds.2, bounds.3 as int) == i);
                }
            } else {
                assert(after[i] == before[i]);
                assert(before[i] != Bucket::Empty <==> sample_in_bucket(samples, bounds, i));
                if before[i] != Bucket::Empty {
                    let j = choose |j: int| 0 <= j < samples.len()
                        && decision::exact_bucket_index((#[trigger] samples[j]).0, bounds.0, bounds.2, bounds.3 as int) == i;
                    assert(extended[j] == samples[j]);
                    assert(sample_in_bucket(extended, bounds, i));
                }
                if sample_in_bucket(extended, bounds, i) {
                    let j = choose |j: int| 0 <= j < extended.len()
                        && decision::exact_bucket_index((#[trigger] extended[j]).0, bounds.0, bounds.2, bounds.3 as int) == i;
                    assert(j < samples.len());
                    assert(extended[j] == samples[j]);
                    assert(sample_in_bucket(samples, bounds, i));
                }
            }
        }
    }

    spec fn fully_occupied(buckets: Seq<Bucket>) -> bool {
        forall |i: int| 0 <= i < buckets.len() ==> #[trigger] buckets[i] != Bucket::Empty
    }

    proof fn bucket_count_bounds(buckets: Seq<Bucket>)
        ensures
            0 <= decision::occupied(buckets) <= buckets.len(),
            decision::occupied(buckets) == buckets.len() <==> fully_occupied(buckets),
        decreases buckets.len(),
    {
        if buckets.len() > 0 {
            let prefix = buckets.drop_last();
            let last = buckets.len() - 1;
            assert(prefix.len() == last);
            bucket_count_bounds(prefix);
            assert(buckets.last() == buckets[last]);
            if fully_occupied(buckets) {
                assert(buckets[last] != Bucket::Empty);
                assert forall |i: int| 0 <= i < prefix.len() implies
                    #[trigger] prefix[i] != Bucket::Empty by {
                    assert(prefix[i] == buckets[i]);
                }
            }
            if fully_occupied(prefix) && buckets[last] != Bucket::Empty {
                assert forall |i: int| 0 <= i < buckets.len() implies
                    #[trigger] buckets[i] != Bucket::Empty by {
                    if i < last {
                        assert(buckets[i] == prefix[i]);
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures complete == complete_idle_period(window, *origin),))]
fn has_complete_idle_period(window: &Window, origin: &SampleOrigin) -> bool {
    if !matches!(*origin, SampleOrigin::CloudWatchMetric { .. }) {
        return true;
    }
    let Some(full_span) = window.bucket_ms.checked_mul(i64::from(window.count)) else {
        return false;
    };
    let Some(last_offset) = full_span.checked_sub(1) else {
        return false;
    };
    last_offset >= 0
        && matches!(window.end_ms.checked_sub(window.start_ms), Some(offset) if offset == last_offset)
}

impl Summary {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => requires
        window.count > 0,
        valid_clock(clock),
        ensures
        result.is_ok() == (self.present <= window.count),
        match result {
            Ok(row) => {
                &&& row.expected_buckets == window.count
                &&& row.present_buckets == self.present
                &&& row.missing_buckets as int == window.count as int - self.present as int
                &&& row.deduped_duplicates == self.duplicates
                &&& row.conflicting_buckets == self.conflicts
                &&& row.status == status_for(trusted_provenance(provenance),
                    late_at(self.latest, clock, self.present == window.count, window.end_ms),
                    self.present as int, window.count as int, !self.nonzero,
                    idle_window_ready(window, clock, provenance.origin))
            },
            Err(MeterError::Malformed) => self.present > window.count,
            Err(_) => false,
        },
    ))]
    fn finish(
        self,
        window: &Window,
        clock: &Clock,
        provenance: &SeriesProvenance,
    ) -> Result<SeriesEvidence, MeterError> {
        let (code, missing) = decision::classify_summary(
            &self,
            window.count,
            clock.as_of_ms,
            clock.lag_ms,
            window.end_ms,
            provenance_trusted(provenance),
        )
        .ok_or(MeterError::Malformed)?;
        let status = match code {
            CODE_DELAYED => SeriesStatus::Delayed,
            CODE_MISSING => SeriesStatus::Missing,
            CODE_PARTIAL => SeriesStatus::Partial,
            CODE_IDLE_ZERO => {
                if has_complete_idle_period(window, &provenance.origin) {
                    SeriesStatus::IdleZero
                } else {
                    SeriesStatus::Partial
                }
            }
            CODE_ACTIVE => SeriesStatus::Active,
            decision::CODE_UNVERIFIED => SeriesStatus::Unverified,
            unknown => return Err(MeterError::UnknownCode(unknown)),
        };
        Ok(SeriesEvidence {
            status,
            expected_buckets: window.count,
            present_buckets: self.present,
            missing_buckets: missing,
            deduped_duplicates: self.duplicates,
            conflicting_buckets: self.conflicts,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (window.start_ms <= timestamp_ms <= window.end_ms && timestamp_ms <= clock.as_of_ms),
))]
fn validate_sample_timestamp(
    window: &Window,
    timestamp_ms: i64,
    clock: &Clock,
) -> Result<(), MeterError> {
    if timestamp_ms < window.start_ms || timestamp_ms > window.end_ms {
        return Err(MeterError::SampleOutsideWindow);
    }
    if timestamp_ms > clock.as_of_ms {
        return Err(MeterError::SampleAfterWatermark(timestamp_ms));
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.is_ok() == unit_aligned(unit, timestamp_ms),))]
fn validate_timestamp_unit(unit: TimestampUnit, timestamp_ms: i64) -> Result<(), MeterError> {
    match unit {
        TimestampUnit::Seconds if timestamp_ms % 1_000 != 0 => {
            Err(MeterError::SecondsNotAligned(timestamp_ms))
        }
        TimestampUnit::Seconds | TimestampUnit::Millis => Ok(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (-TS_ABS_MAX_MS <= watermark <= TS_ABS_MAX_MS && 0 <= lag <= LAG_BOUND_MS_MAX),
    match result {
        Ok(clock) => valid_clock(&clock) && clock.as_of_ms == watermark && clock.lag_ms == lag,
        Err(_) => true,
    },
))]
fn validate_clock(watermark: i64, lag: i64) -> Result<Clock, MeterError> {
    if watermark == i64::MIN {
        return Err(MeterError::TimestampOverflow);
    }
    if !(-TS_ABS_MAX_MS..=TS_ABS_MAX_MS).contains(&watermark) {
        return Err(MeterError::WatermarkRange(watermark));
    }
    if !(0..=LAG_BOUND_MS_MAX).contains(&lag) {
        return Err(MeterError::LagBound(lag));
    }
    Ok(Clock {
        as_of_ms: watermark,
        lag_ms: lag,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid_clock(clock),
    window.count > 0,
    ensures
    result.is_ok(),
    match result {
        Ok(row) => {
            &&& row.status == if trusted_provenance(provenance) { SeriesStatus::Missing } else { SeriesStatus::Unverified }
            &&& row.expected_buckets == window.count
            &&& row.present_buckets == 0
            &&& row.missing_buckets == window.count
            &&& row.deduped_duplicates == 0
            &&& row.conflicting_buckets == 0
        },
        Err(_) => false,
    },
))]
fn classify_empty_series(
    window: &Window,
    provenance: &SeriesProvenance,
    clock: &Clock,
) -> Result<SeriesEvidence, MeterError> {
    decision::empty_summary().finish(window, clock, provenance)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    0 < window.count <= MAX_BUCKETS,
    ensures
    result.is_ok() == (old(buckets)@.len() == window.count as int),
    match result {
        Err(_) => true,
        Ok(verdict) => {
            &&& verdict.samples@ == Seq::<(i64, u64)>::empty()
            &&& verdict_state(verdict, final(buckets)@,
                (window.start_ms, window.end_ms, window.bucket_ms, window.count), _unit, _clock.as_of_ms)
        },
    },
))]
fn start_series_verdict(
    window: &Window,
    _unit: TimestampUnit,
    _clock: &Clock,
    buckets: &mut [Bucket],
) -> Result<SeriesVerdict, MeterError> {
    let expected = usize::try_from(window.count).map_err(|_| MeterError::Malformed)?;
    if !decision::scratch_matches(expected, buckets.len()) {
        return Err(MeterError::Malformed);
    }
    decision::reset_buckets(buckets);
    let verdict = SeriesVerdict {
        summary: decision::empty_summary(),
        #[cfg(inventory_verus)]
        samples: verus_exec_expr!(Ghost(Seq::empty())),
    };
    #[cfg(inventory_verus)]
    proof! {
        let bounds = (window.start_ms, window.end_ms, window.bucket_ms, window.count);
        assert(observed_buckets(verdict.samples@, bounds, buckets@));
        assert(decision::all_zero_or_empty(buckets@));
        assert(verdict_state(verdict, buckets@, bounds, _unit, _clock.as_of_ms));
    }
    Ok(verdict)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    verdict.samples@.len() < MAX_POINTS,
    verdict_state(verdict, old(buckets)@, (context.window.start_ms, context.window.end_ms, context.window.bucket_ms, context.window.count), context.unit, context.clock.as_of_ms),
    ensures
    {
        let bounds = (context.window.start_ms, context.window.end_ms, context.window.bucket_ms, context.window.count);
        match result {
            Err(_) => admissible_value_bits(bits)
                && !sample_admissible((timestamp_ms, bits), context.unit, bounds, context.clock.as_of_ms),
            Ok(None) => !admissible_value_bits(bits),
            Ok(Some(next)) => {
                &&& sample_admissible((timestamp_ms, bits), context.unit, bounds, context.clock.as_of_ms)
                &&& next.samples@ == verdict.samples@.push((timestamp_ms, bits))
                &&& verdict_state(next, final(buckets)@, bounds, context.unit, context.clock.as_of_ms)
            },
        }
    },
))]
fn record_sample_bits(
    context: &SeriesContext<'_>,
    buckets: &mut [Bucket],
    verdict: SeriesVerdict,
    timestamp_ms: i64,
    bits: u64,
) -> Result<Option<SeriesVerdict>, MeterError> {
    let window = context.window;
    let unit = context.unit;
    let clock = context.clock;
    if !value_bits_in_range(bits) {
        return Ok(None);
    }
    align_timestamp(TimestampUnit::Millis, timestamp_ms)?;
    validate_timestamp_unit(unit, timestamp_ms)?;
    validate_sample_timestamp(window, timestamp_ms, clock)?;
    let bounds = (
        window.start_ms,
        window.end_ms,
        window.bucket_ms,
        window.count,
    );
    #[cfg(inventory_verus)]
    let before: Ghost<Seq<Bucket>> = verus_exec_expr!(Ghost(buckets@));
    #[cfg(inventory_verus)]
    let prior = verdict.samples;
    #[cfg(inventory_verus)]
    proof! {
        assert(verdict.summary.present as int + verdict.summary.duplicates as int == prior@.len());
    }
    let summary = decision::record_sample(buckets, verdict.summary, bounds, timestamp_ms, bits)
        .ok_or(MeterError::SampleOutsideWindow)?;
    #[cfg(inventory_verus)]
    let samples: Ghost<Seq<(i64, u64)>> =
        verus_exec_expr!(Ghost(prior@.push((timestamp_ms, bits))));
    #[cfg(inventory_verus)]
    proof! {
        let target = decision::exact_bucket_index(timestamp_ms, bounds.0, bounds.2, bounds.3 as int);
        extend_observed_buckets(prior@, (timestamp_ms, bits), bounds, before@, target, buckets@[target]);
        extend_zero_samples(prior@, (timestamp_ms, bits));
        assert(samples@.drop_last() =~= prior@);
        assert(samples@.last() == (timestamp_ms, bits));
        assert(summary.latest == latest_observation(samples@));
        assert forall |i: int| 0 <= i < samples@.len() implies
            sample_admissible(#[trigger] samples@[i], unit, bounds, clock.as_of_ms) by {
            if i < prior@.len() {
                assert(samples@[i] == prior@[i]);
            } else {
                assert(samples@[i] == (timestamp_ms, bits));
            }
        }
    }
    Ok(Some(SeriesVerdict {
        summary,
        #[cfg(inventory_verus)]
        samples,
    }))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid_clock(context.clock),
    context.window.count > 0,
    verdict_state(verdict, _buckets@, (context.window.start_ms, context.window.end_ms, context.window.bucket_ms, context.window.count), context.unit, context.clock.as_of_ms),
    ensures
    result.is_ok(),
    match result {
        Err(_) => false,
        Ok(row) => {
            let buckets = _buckets;
            let samples = verdict.samples@;
            let window = context.window;
            let clock = context.clock;
            let bounds = (window.start_ms, window.end_ms, window.bucket_ms, window.count);
            &&& row.expected_buckets == window.count
            &&& row.present_buckets as int == decision::occupied(buckets@)
            &&& row.missing_buckets as int == buckets@.len() as int - decision::occupied(buckets@)
            &&& (row.missing_buckets == 0 <==> (forall |i: int| 0 <= i < window.count ==>
                #[trigger] sample_in_bucket(samples, bounds, i)))
            &&& row.deduped_duplicates as int + row.present_buckets as int == samples.len()
            &&& row.conflicting_buckets <= row.deduped_duplicates
            &&& row.status == status_for(trusted_provenance(provenance),
                late_at(latest_observation(samples), clock, row.missing_buckets == 0, window.end_ms),
                row.present_buckets as int, window.count as int, zero_samples(samples),
                idle_window_ready(window, clock, provenance.origin))
            &&& (row.status == SeriesStatus::IdleZero <==> trusted_provenance(provenance)
                && !late_at(latest_observation(samples), clock, true, window.end_ms)
                && row.missing_buckets == 0 && zero_samples(samples)
                && idle_window_ready(window, clock, provenance.origin))
            &&& (row.missing_buckets > 0 || !idle_window_ready(window, clock, provenance.origin)
                ==> row.status != SeriesStatus::IdleZero)
        },
    },
))]
fn finish_series_verdict(
    context: &SeriesContext<'_>,
    provenance: &SeriesProvenance,
    _buckets: &[Bucket],
    verdict: SeriesVerdict,
) -> Result<SeriesEvidence, MeterError> {
    let window = context.window;
    let clock = context.clock;
    #[cfg(inventory_verus)]
    proof! {
        let buckets = _buckets;
        bucket_count_bounds(buckets@);
        let samples = verdict.samples@;
        let bounds = (window.start_ms, window.end_ms, window.bucket_ms, window.count);
        if fully_occupied(buckets@) {
            assert forall |i: int| 0 <= i < window.count implies
                #[trigger] sample_in_bucket(samples, bounds, i) by {
                assert(buckets@[i] != Bucket::Empty);
            }
        }
        if (forall |i: int| 0 <= i < window.count ==> #[trigger] sample_in_bucket(samples, bounds, i)) {
            assert forall |i: int| 0 <= i < buckets@.len() implies #[trigger] buckets@[i] != Bucket::Empty by {
                assert(sample_in_bucket(samples, bounds, i));
            }
        }
    }
    verdict.summary.finish(window, clock, provenance)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid_clock(context.clock),
    context.window.count > 0,
    input_prefix(verdict.samples@, series.samples@, _project),
    verdict.samples@.len() == series.samples@.len(),
    verdict_state(verdict, _buckets@, (context.window.start_ms, context.window.end_ms, context.window.bucket_ms, context.window.count), context.unit, context.clock.as_of_ms),
    ensures
    match result {
        Err(_) => false,
        Ok(row) => {
            &&& series_row_matches(row, verdict.samples@, context.window, series, context.clock)
            &&& exists |samples: Seq<(i64, u64)>|
                #[trigger] input_prefix(samples, series.samples@, _project)
                    && samples.len() == series.samples@.len()
                    && series_row_matches(row, samples, context.window, series, context.clock)
        },
    },
))]
fn finish_projected_series<F: Fn(f64) -> u64>(
    context: &SeriesContext<'_>,
    series: &SeriesWire,
    _buckets: &[Bucket],
    verdict: SeriesVerdict,
    _project: F,
) -> Result<SeriesEvidence, MeterError> {
    #[cfg(inventory_verus)]
    let completed: Ghost<Seq<(i64, u64)>> = verus_exec_expr!(Ghost(verdict.samples@));
    let result = finish_series_verdict(context, &series.provenance, _buckets, verdict);
    #[cfg(inventory_verus)]
    proof! {
        if let Ok(row) = result {
            assert(series_row_matches(row, completed@, context.window, series, context.clock));
            assert(exists |samples: Seq<(i64, u64)>|
                #[trigger] input_prefix(samples, series.samples@, _project)
                    && samples.len() == series.samples@.len()
                    && series_row_matches(row, samples, context.window, series, context.clock));
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    0 < window.count <= MAX_BUCKETS,
    valid_clock(clock),
    old(buckets)@.len() == window.count as int,
    series.samples@.len() <= MAX_POINTS,
    projection_total(series.samples@, project),
    ensures
    match result {
        Err(_) => rejected_series_input(window, series, clock, project),
        Ok(row) => exists |samples: Seq<(i64, u64)>|
            #[trigger] input_prefix(samples, series.samples@, project)
                && samples.len() == series.samples@.len()
                && series_row_matches(row, samples, window, series, clock),
    },
))]
fn classify_series_into<F: Fn(f64) -> u64>(
    window: &Window,
    series: &SeriesWire,
    clock: &Clock,
    buckets: &mut [Bucket],
    project: F,
) -> Result<SeriesEvidence, MeterError> {
    let context = SeriesContext {
        window,
        unit: series.unit,
        clock,
    };
    let mut verdict = start_series_verdict(window, series.unit, clock, buckets)?;
    let input = series.samples.as_slice();
    let mut index = 0_usize;
    #[cfg(inventory_verus)]
    let bounds = (
        window.start_ms,
        window.end_ms,
        window.bucket_ms,
        window.count,
    );
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            0 < window.count <= MAX_BUCKETS,
            valid_clock(clock),
            input@ == series.samples@,
            index as int <= input@.len() <= MAX_POINTS,
            projection_total(input@, project),
            verdict.samples@.len() == index as int,
            input_prefix(verdict.samples@, input@, project),
            verdict_state(verdict, buckets@, bounds, series.unit, clock.as_of_ms),
        decreases input@.len() - index,
    ))]
    while index < input.len() {
        let sample = input.get(index).ok_or(MeterError::Malformed)?;
        #[cfg(inventory_verus)]
        proof! {
            assert(*sample == input@[index as int]);
            assert(project.requires((sample.value,)));
            assert(verdict.samples@.len() < MAX_POINTS);
        }
        let bits = project(sample.value);
        #[cfg(inventory_verus)]
        let prior = verdict.samples;
        let step = record_sample_bits(&context, buckets, verdict, sample.timestamp_ms, bits);
        #[cfg(inventory_verus)]
        proof! {
            assert(projected_sample((sample.timestamp_ms, bits), input@[index as int], project));
            if !sample_admissible((sample.timestamp_ms, bits), series.unit, bounds, clock.as_of_ms) {
                assert(project.ensures((series.samples@[index as int].value,), bits));
                assert(rejected_series_input(window, series, clock, project));
            }
        }
        let next = step?.ok_or(MeterError::ValueRange(sample.value))?;
        #[cfg(inventory_verus)]
        proof! {
            extend_input_prefix(prior@, input@, project, (sample.timestamp_ms, bits));
        }
        verdict = next;
        index = index.saturating_add(1);
    }
    finish_projected_series(&context, series, buckets, verdict, project)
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
    let clock = validate_clock(frame.watermark_ms, frame.lag_bound_ms)?;
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(frame.series.len())
        .map_err(|_| MeterError::Allocation)?;
    let mut buckets: Option<Vec<Bucket>> = None;
    for series in &frame.series {
        validate_provenance(&series.provenance)?;
        validate_source_window(
            &frame.window,
            &series.provenance.source_id,
            series.provenance.origin,
        )?;
        if series.samples.len() > MAX_POINTS {
            return Err(MeterError::PointCount(series.samples.len()));
        }
        if series.samples.is_empty() {
            let row = classify_empty_series(&frame.window, &series.provenance, &clock)?;
            evidence.push(FrameSeriesEvidence {
                timestamp_unit: series.unit,
                provenance: &series.provenance,
                evidence: row,
            });
            continue;
        }
        let scratch = match buckets.as_mut() {
            Some(scratch) => scratch,
            None => buckets.insert(allocate_buckets(&frame.window)?),
        };
        let row = classify_series_into(&frame.window, series, &clock, scratch, f64::to_bits)?;
        evidence.push(FrameSeriesEvidence {
            timestamp_unit: series.unit,
            provenance: &series.provenance,
            evidence: row,
        });
    }
    Ok(evidence)
}
