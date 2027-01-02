use super::{
    CBOR_VERSION, Clock, MAX_ENCODED_BYTES, MAX_POINTS, MAX_SERIES, MeterError, MeterFrame,
    MetricUnit, ResourceEligibility, ResourceScope, Sample, SampleOrigin, SeriesProvenance,
    SeriesWire, SourceCompleteness, TimestampUnit, UNIT_MILLIS_CODE, UNIT_SECONDS_CODE, Window,
    align_timestamp, validate_clock, validate_metadata_text, validate_provenance,
    validate_sample_timestamp, validate_source_window, validate_timestamp_unit,
    validated_value_bits,
};

fn unit_code(unit: TimestampUnit) -> u8 {
    match unit {
        TimestampUnit::Seconds => UNIT_SECONDS_CODE,
        TimestampUnit::Millis => UNIT_MILLIS_CODE,
    }
}

struct FrameBytes(Vec<u8>, usize);

impl minicbor::encode::Write for FrameBytes {
    type Error = ();

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        let limit = self.1.min(MAX_ENCODED_BYTES);
        if bytes.len() > limit.saturating_sub(self.0.len()) {
            return Err(());
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

fn encode_timestamp(unit: TimestampUnit, timestamp_ms: i64) -> i64 {
    match unit {
        TimestampUnit::Seconds => timestamp_ms / 1_000,
        TimestampUnit::Millis => timestamp_ms,
    }
}

#[derive(Default)]
struct FrameLength(usize);

impl minicbor::encode::Write for FrameLength {
    type Error = ();

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.0 = self.0.checked_add(bytes.len()).ok_or(())?;
        Ok(())
    }
}

pub fn encode_meter(frame: &MeterFrame) -> Result<Vec<u8>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    let clock = validate_clock(frame.watermark_ms, frame.lag_bound_ms)?;
    let FrameLength(size) = write_frame(frame, FrameLength::default(), Some(&clock))?;
    if size > MAX_ENCODED_BYTES {
        return Err(MeterError::Encode);
    }
    let output = crate::try_vec_exact(size, MeterError::Allocation)?;
    write_frame(frame, FrameBytes(output, size), None).map(|bytes| bytes.0)
}

fn write_frame<W: minicbor::encode::Write>(
    frame: &MeterFrame,
    writer: W,
    clock: Option<&Clock>,
) -> Result<W, MeterError> {
    let mut encoder = minicbor::Encoder::new(writer);
    let count = u64::try_from(frame.series.len()).map_err(|_| MeterError::Encode)?;
    encoder
        .array(5)
        .and_then(|e| e.u8(CBOR_VERSION))
        .and_then(|e| e.array(3))
        .and_then(|e| e.i64(frame.window.start_ms()))
        .and_then(|e| e.i64(frame.window.end_ms()))
        .and_then(|e| e.i64(frame.window.bucket_ms()))
        .and_then(|e| e.i64(frame.watermark_ms))
        .and_then(|e| e.i64(frame.lag_bound_ms))
        .and_then(|e| e.array(count))
        .map_err(|_| MeterError::Encode)?;
    for series in &frame.series {
        if clock.is_some() {
            validate_series(frame, series)?;
        }
        let points = u64::try_from(series.samples.len()).map_err(|_| MeterError::Encode)?;
        encoder
            .array(3)
            .and_then(|e| e.u8(unit_code(series.unit)))
            .and_then(|e| e.array(points))
            .map_err(|_| MeterError::Encode)?;
        for sample in &series.samples {
            write_sample(&mut encoder, frame, series, sample, clock)?;
        }
        encode_provenance(&mut encoder, &series.provenance).map_err(|_| MeterError::Encode)?;
    }
    Ok(encoder.into_writer())
}

fn write_sample<W: minicbor::encode::Write>(
    encoder: &mut minicbor::Encoder<W>,
    frame: &MeterFrame,
    series: &SeriesWire,
    sample: &Sample,
    clock: Option<&Clock>,
) -> Result<(), MeterError> {
    if let Some(present_clock) = clock {
        validate_sample(frame, series, sample, present_clock)?;
    }
    let wire_ts = encode_timestamp(series.unit, sample.timestamp_ms);
    encoder
        .array(2)
        .and_then(|e| e.i64(wire_ts))
        .and_then(|e| e.f64(sample.value))
        .map_err(|_| MeterError::Encode)?;
    Ok(())
}

fn validate_series(frame: &MeterFrame, series: &SeriesWire) -> Result<(), MeterError> {
    if series.samples.len() > MAX_POINTS {
        return Err(MeterError::PointCount(series.samples.len()));
    }
    validate_provenance(&series.provenance)?;
    validate_source_window(
        &frame.window,
        &series.provenance.source_id,
        series.provenance.origin,
    )
}

fn validate_sample(
    frame: &MeterFrame,
    series: &SeriesWire,
    sample: &Sample,
    clock: &Clock,
) -> Result<(), MeterError> {
    validated_value_bits(sample.value)?;
    align_timestamp(TimestampUnit::Millis, sample.timestamp_ms)?;
    validate_timestamp_unit(series.unit, sample.timestamp_ms)?;
    validate_sample_timestamp(&frame.window, sample.timestamp_ms, clock)
}

fn encode_provenance<W: minicbor::encode::Write>(
    encoder: &mut minicbor::Encoder<W>,
    provenance: &SeriesProvenance,
) -> Result<(), minicbor::encode::Error<W::Error>> {
    encoder
        .array(7)?
        .str(&provenance.source_id)?
        .str(&provenance.source_evidence_id)?;
    match provenance.origin {
        SampleOrigin::Observed => encoder.array(1)?.u8(0)?,
        SampleOrigin::Derived => encoder.array(1)?.u8(1)?,
        SampleOrigin::Unknown => encoder.array(1)?.u8(2)?,
        SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        } => encoder
            .array(3)?
            .u8(3)?
            .i64(requested_start_ms)?
            .i64(requested_at_ms)?,
    };
    encoder.u8(provenance.metric_unit.code())?;
    match &provenance.scope {
        ResourceScope::Known { id } => encoder.array(2)?.u8(0)?.str(id)?,
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => encoder
            .array(3)?
            .u8(1)?
            .str(explanation)?
            .str(evidence_id)?,
    };
    match &provenance.eligibility {
        ResourceEligibility::Eligible => encoder.array(1)?.u8(0)?,
        ResourceEligibility::Default => encoder.array(1)?.u8(1)?,
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        } => encoder
            .array(3)?
            .u8(2)?
            .str(explanation)?
            .str(evidence_id)?,
        ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => encoder
            .array(3)?
            .u8(3)?
            .str(explanation)?
            .str(evidence_id)?,
    };
    match &provenance.completeness {
        SourceCompleteness::Complete => encoder.array(1)?.u8(0)?,
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        } => encoder
            .array(3)?
            .u8(1)?
            .str(explanation)?
            .str(evidence_id)?,
        SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => encoder
            .array(3)?
            .u8(2)?
            .str(explanation)?
            .str(evidence_id)?,
    };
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

fn decode_origin(decoder: &mut minicbor::Decoder<'_>) -> Result<SampleOrigin, MeterError> {
    match array_len(decoder)? {
        1 => match decoder.u8().map_err(|_| MeterError::Decode)? {
            0 => Ok(SampleOrigin::Observed),
            1 => Ok(SampleOrigin::Derived),
            2 => Ok(SampleOrigin::Unknown),
            _ => Err(MeterError::Malformed),
        },
        3 => {
            if decoder.u8().map_err(|_| MeterError::Decode)? != 3 {
                return Err(MeterError::Malformed);
            }
            Ok(SampleOrigin::CloudWatchMetric {
                requested_start_ms: decoder.i64().map_err(|_| MeterError::Decode)?,
                requested_at_ms: decoder.i64().map_err(|_| MeterError::Decode)?,
            })
        }
        _ => Err(MeterError::Malformed),
    }
}

fn decode_scope(decoder: &mut minicbor::Decoder<'_>) -> Result<ResourceScope, MeterError> {
    match array_len(decoder)? {
        2 => {
            if decoder.u8().map_err(|_| MeterError::Decode)? != 0 {
                return Err(MeterError::Malformed);
            }
            Ok(ResourceScope::Known {
                id: decode_text(decoder)?,
            })
        }
        3 => {
            if decoder.u8().map_err(|_| MeterError::Decode)? != 1 {
                return Err(MeterError::Malformed);
            }
            Ok(ResourceScope::Unknown {
                explanation: decode_text(decoder)?,
                evidence_id: decode_text(decoder)?,
            })
        }
        _ => Err(MeterError::Malformed),
    }
}

fn decode_eligibility(
    decoder: &mut minicbor::Decoder<'_>,
) -> Result<ResourceEligibility, MeterError> {
    match array_len(decoder)? {
        1 => match decoder.u8().map_err(|_| MeterError::Decode)? {
            0 => Ok(ResourceEligibility::Eligible),
            1 => Ok(ResourceEligibility::Default),
            _ => Err(MeterError::Malformed),
        },
        3 => {
            let tag = decoder.u8().map_err(|_| MeterError::Decode)?;
            let explanation = decode_text(decoder)?;
            let evidence_id = decode_text(decoder)?;
            match tag {
                2 => Ok(ResourceEligibility::Ineligible {
                    explanation,
                    evidence_id,
                }),
                3 => Ok(ResourceEligibility::Unknown {
                    explanation,
                    evidence_id,
                }),
                _ => Err(MeterError::Malformed),
            }
        }
        _ => Err(MeterError::Malformed),
    }
}

fn decode_completeness(
    decoder: &mut minicbor::Decoder<'_>,
) -> Result<SourceCompleteness, MeterError> {
    match array_len(decoder)? {
        1 => match decoder.u8().map_err(|_| MeterError::Decode)? {
            0 => Ok(SourceCompleteness::Complete),
            _ => Err(MeterError::Malformed),
        },
        3 => {
            let tag = decoder.u8().map_err(|_| MeterError::Decode)?;
            let explanation = decode_text(decoder)?;
            let evidence_id = decode_text(decoder)?;
            match tag {
                1 => Ok(SourceCompleteness::Partial {
                    explanation,
                    evidence_id,
                }),
                2 => Ok(SourceCompleteness::Unknown {
                    explanation,
                    evidence_id,
                }),
                _ => Err(MeterError::Malformed),
            }
        }
        _ => Err(MeterError::Malformed),
    }
}

fn decode_provenance(decoder: &mut minicbor::Decoder<'_>) -> Result<SeriesProvenance, MeterError> {
    if array_len(decoder)? != 7 {
        return Err(MeterError::Malformed);
    }
    let source_id = decode_text(decoder)?;
    let source_evidence_id = decode_text(decoder)?;
    let origin = decode_origin(decoder)?;
    let code = decoder.u8().map_err(|_| MeterError::Decode)?;
    let metric_unit = MetricUnit::from_code(code)?;
    let scope = decode_scope(decoder)?;
    let eligibility = decode_eligibility(decoder)?;
    let completeness = decode_completeness(decoder)?;
    Ok(SeriesProvenance {
        source_id,
        source_evidence_id,
        origin,
        metric_unit,
        scope,
        eligibility,
        completeness,
    })
}

fn array_len(decoder: &mut minicbor::Decoder<'_>) -> Result<usize, MeterError> {
    let count = decoder
        .array()
        .map_err(|_| MeterError::Decode)?
        .ok_or(MeterError::Malformed)?;
    usize::try_from(count).map_err(|_| MeterError::Malformed)
}

const MIN_PROVENANCE_BYTES: usize = 16;
const MIN_SERIES_BYTES: usize = 3 + MIN_PROVENANCE_BYTES;

fn minimum_sample_bytes() -> usize {
    if minicbor::Decoder::new(&[0xf9, 0, 0]).f64().is_ok() {
        5
    } else if minicbor::Decoder::new(&[0xfa, 0, 0, 0, 0]).f64().is_ok() {
        7
    } else {
        11
    }
}

fn remaining_bytes(decoder: &minicbor::Decoder<'_>) -> usize {
    decoder.input().len().saturating_sub(decoder.position())
}

fn reserve_decoded<T>(count: usize, retain: bool) -> Result<Option<Vec<T>>, MeterError> {
    if !retain {
        return Ok(None);
    }
    let items = crate::try_vec_exact(count, MeterError::Allocation)?;
    Ok(Some(items))
}

fn decode_series(
    decoder: &mut minicbor::Decoder<'_>,
    window: &Window,
    clock: &Clock,
    min_sample_bytes: usize,
    retain: bool,
) -> Result<Option<SeriesWire>, MeterError> {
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
    let min_body_bytes = points
        .saturating_mul(min_sample_bytes)
        .saturating_add(MIN_PROVENANCE_BYTES);
    let retain_samples = retain && min_body_bytes <= remaining_bytes(decoder);
    let mut samples = reserve_decoded(points, retain_samples)?;
    for _ in 0..points {
        if array_len(decoder)? != 2 {
            return Err(MeterError::Malformed);
        }
        let raw_ts = decoder.i64().map_err(|_| MeterError::Decode)?;
        let value = decoder.f64().map_err(|_| MeterError::Decode)?;
        let timestamp_ms = align_timestamp(unit, raw_ts)?;
        validated_value_bits(value)?;
        validate_sample_timestamp(window, timestamp_ms, clock)?;
        if let Some(present_samples) = &mut samples {
            present_samples.push(Sample {
                timestamp_ms,
                value,
            });
        }
    }
    let provenance = decode_provenance(decoder)?;
    validate_source_window(window, &provenance.source_id, provenance.origin)?;
    Ok(samples.map(|item_samples| SeriesWire {
        unit,
        provenance,
        samples: item_samples,
    }))
}

fn decode_series_list(
    decoder: &mut minicbor::Decoder<'_>,
    window: &Window,
    clock: &Clock,
) -> Result<Vec<SeriesWire>, MeterError> {
    let count = array_len(decoder)?;
    if count > MAX_SERIES {
        return Err(MeterError::SeriesCount(count));
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    let min_body_bytes = count.saturating_mul(MIN_SERIES_BYTES);
    let mut series = reserve_decoded(count, min_body_bytes <= remaining_bytes(decoder))?;
    let min_sample_bytes = minimum_sample_bytes();
    for _ in 0..count {
        let decoded = decode_series(decoder, window, clock, min_sample_bytes, series.is_some())?;
        if let Some(present_series) = &mut series {
            present_series.push(decoded.ok_or(MeterError::Decode)?);
        }
    }
    series.ok_or(MeterError::Decode)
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
    let clock = validate_clock(watermark_ms, lag_bound_ms)?;
    let series = decode_series_list(&mut decoder, &window, &clock)?;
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
