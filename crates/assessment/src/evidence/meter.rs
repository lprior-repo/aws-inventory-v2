pub mod decision;

#[cfg(kani)]
pub mod proofs;

pub use decision::{
    bucket_index, classify_code, CODE_ACTIVE, CODE_DELAYED, CODE_IDLE_ZERO, CODE_MISSING,
    CODE_PARTIAL,
};

pub const CBOR_VERSION: u8 = 1;
pub const MAX_SERIES: usize = 64;
pub const MAX_POINTS: usize = 512;
pub const MAX_BUCKETS: u32 = 4096;
pub const BUCKET_MS_MIN: i64 = 60_000;
pub const BUCKET_MS_MAX: i64 = 86_400_000;
pub const WINDOW_SPAN_MAX_MS: i64 = 604_800_000;
pub const LAG_BOUND_MS_MAX: i64 = 604_800_000;
pub const TS_ABS_MAX_MS: i64 = 253_402_300_799_999;
pub const VALUE_ABS_MAX: f64 = 1.0e15;

const UNIT_SECONDS_CODE: u8 = 0;
const UNIT_MILLIS_CODE: u8 = 1;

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

#[derive(Debug, Clone, PartialEq)]
pub struct SeriesWire {
    pub unit: TimestampUnit,
    pub samples: Vec<Sample>,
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
    pub fn new(start_ms: i64, end_ms: i64, bucket_ms: i64) -> Result<Self, MeterError> {
        if !(BUCKET_MS_MIN..=BUCKET_MS_MAX).contains(&bucket_ms) {
            return Err(MeterError::BucketMs(bucket_ms));
        }
        let span = end_ms
            .checked_sub(start_ms)
            .ok_or(MeterError::TimestampOverflow)?;
        if span < 0 || span > WINDOW_SPAN_MAX_MS {
            return Err(MeterError::WindowSpan(span));
        }
        if start_ms
            .checked_abs()
            .ok_or(MeterError::TimestampOverflow)?
            > TS_ABS_MAX_MS
        {
            return Err(MeterError::TimestampRange(start_ms));
        }
        if end_ms
            .checked_abs()
            .ok_or(MeterError::TimestampOverflow)?
            > TS_ABS_MAX_MS
        {
            return Err(MeterError::TimestampRange(end_ms));
        }
        let buckets = span
            .checked_div(bucket_ms)
            .ok_or(MeterError::TimestampOverflow)?
            .checked_add(1)
            .ok_or(MeterError::TimestampOverflow)?;
        if buckets > MAX_BUCKETS as i64 {
            let count = u32::try_from(buckets).map_err(|_| MeterError::TimestampOverflow)?;
            return Err(MeterError::BucketCount(count));
        }
        let count = u32::try_from(buckets).map_err(|_| MeterError::TimestampOverflow)?;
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
        if ts_ms > self.end_ms {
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
    if millis
        .checked_abs()
        .ok_or(MeterError::TimestampOverflow)?
        > TS_ABS_MAX_MS
    {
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

fn classify_series_into(
    window: &Window,
    samples: &[Sample],
    watermark_ms: i64,
    lag_bound_ms: i64,
    kept: &mut [Option<Sample>],
    conflicting: &mut [bool],
) -> Result<SeriesEvidence, MeterError> {
    if samples.len() > MAX_POINTS {
        return Err(MeterError::PointCount(samples.len()));
    }
    if watermark_ms
        .checked_abs()
        .ok_or(MeterError::TimestampOverflow)?
        > TS_ABS_MAX_MS
    {
        return Err(MeterError::WatermarkRange(watermark_ms));
    }
    if lag_bound_ms < 0 || lag_bound_ms > LAG_BOUND_MS_MAX {
        return Err(MeterError::LagBound(lag_bound_ms));
    }

    let expected = window.bucket_count();
    let mut present = 0u32;
    let mut duplicates = 0u32;
    let mut conflicts = 0u32;
    let mut latest: Option<i64> = None;
    let mut any_nonzero = false;

    for &sample in samples {
        validate_value(sample.value)?;
        let bucket = window
            .bucket_of(sample.timestamp_ms)
            .ok_or(MeterError::SampleOutsideWindow)?;
        let idx = bucket as usize;
        let slot = kept.get_mut(idx).ok_or(MeterError::Malformed)?;
        if sample.value != 0.0 {
            any_nonzero = true;
        }
        latest = Some(latest.map_or(sample.timestamp_ms, |m| {
            if sample.timestamp_ms > m {
                sample.timestamp_ms
            } else {
                m
            }
        }));
        match *slot {
            None => {
                *slot = Some(sample);
                present += 1;
            }
            Some(existing) => {
                duplicates += 1;
                if sample.value.to_bits() != existing.value.to_bits() && !conflicting[idx] {
                    conflicting[idx] = true;
                    conflicts += 1;
                }
                if (sample.timestamp_ms, sample.value.to_bits())
                    < (existing.timestamp_ms, existing.value.to_bits())
                {
                    *slot = Some(sample);
                }
            }
        }
    }

    let missing = expected.checked_sub(present).ok_or(MeterError::Malformed)?;
    let lagging = match latest {
        Some(l) => watermark_ms
            .checked_sub(l)
            .ok_or(MeterError::TimestampOverflow)?
            > lag_bound_ms,
        None => false,
    };
    let all_zero = conflicts == 0 && !any_nonzero;
    let code = classify_code(lagging, missing, present, all_zero);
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
        present_buckets: present,
        missing_buckets: missing,
        deduped_duplicates: duplicates,
        conflicting_buckets: conflicts,
    })
}

pub fn classify_series(
    window: &Window,
    samples: &[Sample],
    watermark_ms: i64,
    lag_bound_ms: i64,
) -> Result<SeriesEvidence, MeterError> {
    let expected = window.bucket_count() as usize;
    let mut kept: Vec<Option<Sample>> = vec![None; expected];
    let mut conflicting: Vec<bool> = vec![false; expected];
    classify_series_into(
        window,
        samples,
        watermark_ms,
        lag_bound_ms,
        &mut kept,
        &mut conflicting,
    )
}

pub fn classify_frame(frame: &MeterFrame) -> Result<Vec<SeriesEvidence>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    let expected = frame.window.bucket_count() as usize;
    let mut kept: Vec<Option<Sample>> = vec![None; expected];
    let mut conflicting: Vec<bool> = vec![false; expected];
    let mut evidence = Vec::with_capacity(frame.series.len());
    for series in &frame.series {
        for slot in kept[..expected].iter_mut() {
            *slot = None;
        }
        for flag in conflicting[..expected].iter_mut() {
            *flag = false;
        }
        evidence.push(classify_series_into(
            &frame.window,
            &series.samples,
            frame.watermark_ms,
            frame.lag_bound_ms,
            &mut kept,
            &mut conflicting,
        )?);
    }
    Ok(evidence)
}

fn unit_code(unit: TimestampUnit) -> u8 {
    match unit {
        TimestampUnit::Seconds => UNIT_SECONDS_CODE,
        TimestampUnit::Millis => UNIT_MILLIS_CODE,
    }
}

pub fn encode_meter(frame: &MeterFrame) -> Result<Vec<u8>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    Window::new(
        frame.window.start_ms(),
        frame.window.end_ms(),
        frame.window.bucket_ms(),
    )?;
    if frame.watermark_ms
        .checked_abs()
        .ok_or(MeterError::TimestampOverflow)?
        > TS_ABS_MAX_MS
    {
        return Err(MeterError::WatermarkRange(frame.watermark_ms));
    }
    if frame.lag_bound_ms < 0 || frame.lag_bound_ms > LAG_BOUND_MS_MAX {
        return Err(MeterError::LagBound(frame.lag_bound_ms));
    }
    for series in &frame.series {
        if series.samples.len() > MAX_POINTS {
            return Err(MeterError::PointCount(series.samples.len()));
        }
        for sample in &series.samples {
            validate_value(sample.value)?;
            if sample.timestamp_ms
                .checked_abs()
                .ok_or(MeterError::TimestampOverflow)?
                > TS_ABS_MAX_MS
            {
                return Err(MeterError::TimestampRange(sample.timestamp_ms));
            }
            if series.unit == TimestampUnit::Seconds && sample.timestamp_ms % 1_000 != 0 {
                return Err(MeterError::SecondsNotAligned(sample.timestamp_ms));
            }
        }
    }
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder.array(5).map_err(|_| MeterError::Encode)?;
    encoder.u8(CBOR_VERSION).map_err(|_| MeterError::Encode)?;
    encoder.array(3).map_err(|_| MeterError::Encode)?;
    encoder.i64(frame.window.start_ms()).map_err(|_| MeterError::Encode)?;
    encoder.i64(frame.window.end_ms()).map_err(|_| MeterError::Encode)?;
    encoder.i64(frame.window.bucket_ms()).map_err(|_| MeterError::Encode)?;
    encoder.i64(frame.watermark_ms).map_err(|_| MeterError::Encode)?;
    encoder.i64(frame.lag_bound_ms).map_err(|_| MeterError::Encode)?;
    encoder
        .array(frame.series.len() as u64)
        .map_err(|_| MeterError::Encode)?;
    for series in &frame.series {
        encoder.array(2).map_err(|_| MeterError::Encode)?;
        encoder.u8(unit_code(series.unit)).map_err(|_| MeterError::Encode)?;
        encoder
            .array(series.samples.len() as u64)
            .map_err(|_| MeterError::Encode)?;
        for sample in &series.samples {
            let wire_ts = match series.unit {
                TimestampUnit::Seconds => sample.timestamp_ms / 1_000,
                TimestampUnit::Millis => sample.timestamp_ms,
            };
            encoder.array(2).map_err(|_| MeterError::Encode)?;
            encoder.i64(wire_ts).map_err(|_| MeterError::Encode)?;
            encoder.f64(sample.value).map_err(|_| MeterError::Encode)?;
        }
    }
    Ok(encoder.into_writer())
}

pub fn decode_meter(bytes: &[u8]) -> Result<MeterFrame, MeterError> {
    let mut decoder = minicbor::Decoder::new(bytes);
    let frame_len = decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
    if frame_len != 5 {
        return Err(MeterError::Malformed);
    }
    let version = decoder.u8().map_err(|_| MeterError::Decode)?;
    if version != CBOR_VERSION {
        return Err(MeterError::Version(version));
    }
    let window_len = decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
    if window_len != 3 {
        return Err(MeterError::Malformed);
    }
    let start_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let end_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let bucket_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    let window = Window::new(start_ms, end_ms, bucket_ms)?;
    let watermark_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    if watermark_ms
        .checked_abs()
        .ok_or(MeterError::TimestampOverflow)?
        > TS_ABS_MAX_MS
    {
        return Err(MeterError::WatermarkRange(watermark_ms));
    }
    let lag_bound_ms = decoder.i64().map_err(|_| MeterError::Decode)?;
    if lag_bound_ms < 0 || lag_bound_ms > LAG_BOUND_MS_MAX {
        return Err(MeterError::LagBound(lag_bound_ms));
    }
    let series_len = decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
    if series_len > MAX_SERIES as u64 {
        return Err(MeterError::SeriesCount(series_len as usize));
    }
    let mut series = Vec::with_capacity(series_len as usize);
    for _ in 0..series_len {
        let series_len_fields =
            decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
        if series_len_fields != 2 {
            return Err(MeterError::Malformed);
        }
        let unit_code = decoder.u8().map_err(|_| MeterError::Decode)?;
        let unit = match unit_code {
            UNIT_SECONDS_CODE => TimestampUnit::Seconds,
            UNIT_MILLIS_CODE => TimestampUnit::Millis,
            other => return Err(MeterError::UnknownUnit(other)),
        };
        let points = decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
        if points > MAX_POINTS as u64 {
            return Err(MeterError::PointCount(points as usize));
        }
        let mut samples = Vec::with_capacity(points as usize);
        for _ in 0..points {
            let point_len =
                decoder.array().map_err(|_| MeterError::Decode)?.ok_or(MeterError::Malformed)?;
            if point_len != 2 {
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
        series.push(SeriesWire { unit, samples });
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