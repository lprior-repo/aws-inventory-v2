use super::*;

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

fn encode_text(encoder: &mut minicbor::Encoder<FrameBytes>, text: &str) -> Result<(), MeterError> {
    encoder.str(text).map_err(|_| MeterError::Encode)?;
    Ok(())
}

fn cbor_header_size(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=255 => 2,
        256..=65_535 => 3,
        65_536..=4_294_967_295 => 5,
        _ => 9,
    }
}

fn cbor_integer_size(value: i64) -> usize {
    let argument = if value < 0 {
        (!value).unsigned_abs()
    } else {
        value.unsigned_abs()
    };
    cbor_header_size(argument)
}

fn encoded_array_size(len: usize) -> Result<usize, MeterError> {
    let len = u64::try_from(len).map_err(|_| MeterError::Encode)?;
    Ok(cbor_header_size(len))
}

fn add_encoded_size(total: usize, additional: usize) -> Result<usize, MeterError> {
    total.checked_add(additional).ok_or(MeterError::Encode)
}

fn encoded_text_size(text: &str) -> Result<usize, MeterError> {
    let len = u64::try_from(text.len()).map_err(|_| MeterError::Encode)?;
    add_encoded_size(cbor_header_size(len), text.len())
}

fn add_text_size(total: usize, text: &str) -> Result<usize, MeterError> {
    add_encoded_size(total, encoded_text_size(text)?)
}

fn encoded_origin_size(origin: SampleOrigin) -> Result<usize, MeterError> {
    match origin {
        SampleOrigin::Observed | SampleOrigin::Derived | SampleOrigin::Unknown => Ok(2),
        SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        } => {
            let size = add_encoded_size(2, cbor_integer_size(requested_start_ms))?;
            add_encoded_size(size, cbor_integer_size(requested_at_ms))
        }
    }
}

fn encoded_provenance_size(provenance: &SeriesProvenance) -> Result<usize, MeterError> {
    let mut total = encoded_array_size(7)?;
    total = add_text_size(total, &provenance.source_id)?;
    total = add_text_size(total, &provenance.source_evidence_id)?;
    total = add_encoded_size(total, encoded_origin_size(provenance.origin)?)?;
    total = add_encoded_size(
        total,
        cbor_header_size(u64::from(provenance.metric_unit.code())),
    )?;
    total = match &provenance.scope {
        ResourceScope::Known { id } => {
            let size = add_encoded_size(encoded_array_size(2)?, 1)?;
            add_text_size(add_encoded_size(total, size)?, id)?
        }
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            let size = add_encoded_size(encoded_array_size(3)?, 1)?;
            let size = add_text_size(size, explanation)?;
            add_text_size(add_encoded_size(total, size)?, evidence_id)?
        }
    };
    total = match &provenance.eligibility {
        ResourceEligibility::Eligible | ResourceEligibility::Default => {
            add_encoded_size(total, add_encoded_size(encoded_array_size(1)?, 1)?)?
        }
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        }
        | ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => {
            let size = add_encoded_size(encoded_array_size(3)?, 1)?;
            let size = add_text_size(size, explanation)?;
            add_text_size(add_encoded_size(total, size)?, evidence_id)?
        }
    };
    match &provenance.completeness {
        SourceCompleteness::Complete => {
            add_encoded_size(total, add_encoded_size(encoded_array_size(1)?, 1)?)
        }
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        }
        | SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => {
            let size = add_encoded_size(encoded_array_size(3)?, 1)?;
            let size = add_text_size(size, explanation)?;
            add_text_size(add_encoded_size(total, size)?, evidence_id)
        }
    }
}

fn encoded_capacity(frame: &MeterFrame, clock: &Clock) -> Result<usize, MeterError> {
    let mut total = encoded_array_size(5)?;
    total = add_encoded_size(total, 1)?;
    total = add_encoded_size(total, encoded_array_size(3)?)?;
    total = add_encoded_size(total, cbor_integer_size(frame.window.start_ms()))?;
    total = add_encoded_size(total, cbor_integer_size(frame.window.end_ms()))?;
    total = add_encoded_size(total, cbor_integer_size(frame.window.bucket_ms()))?;
    total = add_encoded_size(total, cbor_integer_size(frame.watermark_ms))?;
    total = add_encoded_size(total, cbor_integer_size(frame.lag_bound_ms))?;
    total = add_encoded_size(total, encoded_array_size(frame.series.len())?)?;
    for series in &frame.series {
        if series.samples.len() > MAX_POINTS {
            return Err(MeterError::PointCount(series.samples.len()));
        }
        validate_provenance(&series.provenance)?;
        validate_source_window(
            &frame.window,
            &series.provenance.source_id,
            series.provenance.origin,
        )?;
        total = add_encoded_size(total, encoded_array_size(3)?)?;
        total = add_encoded_size(total, 1)?;
        total = add_encoded_size(total, encoded_array_size(series.samples.len())?)?;
        for sample in &series.samples {
            validated_value_bits(sample.value)?;
            align_timestamp(TimestampUnit::Millis, sample.timestamp_ms)?;
            validate_timestamp_unit(series.unit, sample.timestamp_ms)?;
            validate_sample_timestamp(&frame.window, sample.timestamp_ms, clock)?;
            let wire_ts = encode_timestamp(series.unit, sample.timestamp_ms);
            total = add_encoded_size(total, encoded_array_size(2)?)?;
            total = add_encoded_size(total, cbor_integer_size(wire_ts))?;
            total = add_encoded_size(total, 9)?;
        }
        total = add_encoded_size(total, encoded_provenance_size(&series.provenance)?)?;
    }
    if total > MAX_ENCODED_BYTES {
        return Err(MeterError::Encode);
    }
    Ok(total)
}

fn encode_timestamp(unit: TimestampUnit, timestamp_ms: i64) -> i64 {
    match unit {
        TimestampUnit::Seconds => timestamp_ms / 1_000,
        TimestampUnit::Millis => timestamp_ms,
    }
}

pub fn encode_meter(frame: &MeterFrame) -> Result<Vec<u8>, MeterError> {
    if frame.series.len() > MAX_SERIES {
        return Err(MeterError::SeriesCount(frame.series.len()));
    }
    let clock = validate_clock(frame.watermark_ms, frame.lag_bound_ms)?;
    let reserve = encoded_capacity(frame, &clock)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(reserve)
        .map_err(|_| MeterError::Allocation)?;
    let mut encoder = minicbor::Encoder::new(FrameBytes(output, reserve));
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
            let wire_ts = encode_timestamp(series.unit, sample.timestamp_ms);
            encoder.array(2).map_err(|_| MeterError::Encode)?;
            encoder.i64(wire_ts).map_err(|_| MeterError::Encode)?;
            encoder.f64(sample.value).map_err(|_| MeterError::Encode)?;
        }
        encode_provenance(&mut encoder, &series.provenance)?;
    }
    Ok(encoder.into_writer().0)
}

fn encode_origin(
    encoder: &mut minicbor::Encoder<FrameBytes>,
    origin: SampleOrigin,
) -> Result<(), MeterError> {
    let (tag, request) = match origin {
        SampleOrigin::Observed => (0, None),
        SampleOrigin::Derived => (1, None),
        SampleOrigin::Unknown => (2, None),
        SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        } => (3, Some((requested_start_ms, requested_at_ms))),
    };
    encoder
        .array(if request.is_some() { 3 } else { 1 })
        .map_err(|_| MeterError::Encode)?;
    encoder.u8(tag).map_err(|_| MeterError::Encode)?;
    if let Some((requested_start_ms, requested_at_ms)) = request {
        encoder
            .i64(requested_start_ms)
            .map_err(|_| MeterError::Encode)?;
        encoder
            .i64(requested_at_ms)
            .map_err(|_| MeterError::Encode)?;
    }
    Ok(())
}

fn encode_provenance(
    encoder: &mut minicbor::Encoder<FrameBytes>,
    provenance: &SeriesProvenance,
) -> Result<(), MeterError> {
    encoder.array(7).map_err(|_| MeterError::Encode)?;
    encode_text(encoder, &provenance.source_id)?;
    encode_text(encoder, &provenance.source_evidence_id)?;
    encode_origin(encoder, provenance.origin)?;
    encoder
        .u8(provenance.metric_unit.code())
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

fn decode_provenance(decoder: &mut minicbor::Decoder<'_>) -> Result<SeriesProvenance, MeterError> {
    if array_len(decoder)? != 7 {
        return Err(MeterError::Malformed);
    }
    let source_id = decode_text(decoder)?;
    let source_evidence_id = decode_text(decoder)?;
    let origin = decode_origin(decoder)?;
    let code = decoder.u8().map_err(|_| MeterError::Decode)?;
    let metric_unit = MetricUnit::from_code(code)?;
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
    let mut items = Vec::new();
    items
        .try_reserve_exact(count)
        .map_err(|_| MeterError::Allocation)?;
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
        if let Some(samples) = &mut samples {
            samples.push(Sample {
                timestamp_ms,
                value,
            });
        }
    }
    let provenance = decode_provenance(decoder)?;
    validate_source_window(window, &provenance.source_id, provenance.origin)?;
    Ok(samples.map(|samples| SeriesWire {
        unit,
        provenance,
        samples,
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
        if let Some(series) = &mut series {
            series.push(decoded.ok_or(MeterError::Decode)?);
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
