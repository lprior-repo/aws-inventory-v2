use super::*;
use inventory_assessment::evidence::meter::publication::PublishedIdleRow;
use inventory_assessment::evidence::meter::{MAX_POINTS, MAX_SERIES};
use std::borrow::Cow;

const SAMPLE_BYTES: usize = 7;
const PROVENANCE_BYTES: usize = 16;
const EMPTY_SERIES_BYTES: usize = 3 + PROVENANCE_BYTES;
const FRAME_PREFIX_BYTES: usize = 15;
const FULL_SERIES_HEADER_BYTES: usize = 5;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
type Encoder = minicbor::Encoder<Vec<u8>>;

fn compact_frame_prefix(series_count: usize, capacity: usize) -> TestResult<Encoder> {
    let mut encoder = Encoder::new(Vec::with_capacity(capacity));
    encoder
        .array(5)?
        .u8(3)?
        .array(3)?
        .i64(0)?
        .i64(1)?
        .i64(1_000)?
        .i64(1_000)?
        .i64(1_000)?
        .array(u64::try_from(series_count)?)?;
    Ok(encoder)
}

fn write_minimal_provenance(encoder: &mut Encoder, evidence_id: &str) -> TestResult {
    encoder
        .array(7)?
        .str("s")?
        .str(evidence_id)?
        .array(1)?
        .u8(0)?
        .u8(0)?
        .array(2)?
        .u8(0)?
        .str("r")?
        .array(1)?
        .u8(0)?
        .array(1)?
        .u8(0)?;
    Ok(())
}

fn minimal_provenance(evidence_id: &str) -> SeriesProvenance {
    SeriesProvenance {
        source_id: "s".into(),
        source_evidence_id: evidence_id.into(),
        origin: SampleOrigin::Observed,
        metric_unit: MetricUnit::Count,
        scope: ResourceScope::Known { id: "r".into() },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    }
}

fn idle_row(
    series_index: usize,
    timestamp_unit: TimestampUnit,
    provenance: &SeriesProvenance,
    duplicates: u32,
) -> PublishedIdleRow<'_> {
    PublishedIdleRow {
        series_index,
        timestamp_unit,
        provenance: Cow::Borrowed(provenance),
        evidence: SeriesEvidence {
            status: SeriesStatus::IdleZero,
            expected_buckets: 1,
            present_buckets: 1,
            missing_buckets: 0,
            deduped_duplicates: duplicates,
            conflicting_buckets: 0,
        },
    }
}

#[test]
fn decode_retains_maximum_series_at_exact_minimum_body_length() -> TestResult {
    const BODY_BYTES: usize = MAX_SERIES * EMPTY_SERIES_BYTES;
    let mut encoder = compact_frame_prefix(MAX_SERIES, FRAME_PREFIX_BYTES + 1 + BODY_BYTES)?;
    let body_start = encoder.writer().len();
    for _ in 0..MAX_SERIES {
        encoder.array(3)?.u8(1)?.array(0)?;
        write_minimal_provenance(&mut encoder, "m")?;
    }
    let bytes = encoder.into_writer();
    assert_eq!(bytes.len().checked_sub(body_start), Some(BODY_BYTES));

    let decoded = decode_meter(&bytes)?;
    assert_eq!(decoded.series.len(), MAX_SERIES);
    let expected = minimal_provenance("m");
    for series in &decoded.series {
        assert_eq!(series.unit, TimestampUnit::Millis);
        assert_eq!(series.provenance, expected);
        assert!(series.samples.is_empty());
    }
    let (_, truncated) = bytes.split_last().ok_or("missing final provenance tag")?;
    assert!(matches!(decode_meter(truncated), Err(MeterError::Decode)));
    Ok(())
}

fn compact_maximum_series_with_last_idle() -> TestResult<(MeterFrame, Vec<u8>)> {
    const IDLE_SERIES_INDEX: usize = 63;
    if MAX_SERIES <= IDLE_SERIES_INDEX {
        return Err("maximum series does not include index 63".into());
    }
    let capacity = FRAME_PREFIX_BYTES
        + 1
        + MAX_SERIES * (FULL_SERIES_HEADER_BYTES + SAMPLE_BYTES + PROVENANCE_BYTES);
    let mut encoder = compact_frame_prefix(MAX_SERIES, capacity)?;
    let mut series = Vec::with_capacity(MAX_SERIES);
    for series_index in 0..MAX_SERIES {
        let idle = series_index == IDLE_SERIES_INDEX;
        let evidence_id = if idle { "z" } else { "a" };
        let wire_value = if idle { 0.0_f32 } else { 1.0_f32 };
        series.push(SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: minimal_provenance(evidence_id),
            samples: vec![Sample {
                timestamp_ms: 0,
                value: f64::from(wire_value),
            }],
        });
        encoder
            .array(3)?
            .u8(1)?
            .array(1)?
            .array(2)?
            .i64(0)?
            .f32(wire_value)?;
        write_minimal_provenance(&mut encoder, evidence_id)?;
    }
    Ok((
        MeterFrame {
            window: Window::new(0, 1, 1_000)?,
            watermark_ms: 1_000,
            lag_bound_ms: 1_000,
            series,
        },
        encoder.into_writer(),
    ))
}

#[test]
fn maximum_series_publishes_only_last_idle_row_through_frame_and_cbor() -> TestResult {
    const IDLE_SERIES_INDEX: usize = 63;
    let (frame, bytes) = compact_maximum_series_with_last_idle()?;
    let last_provenance = minimal_provenance("z");
    let expected = [idle_row(
        IDLE_SERIES_INDEX,
        TimestampUnit::Millis,
        &last_provenance,
        0,
    )];
    let mut publication = IdlePublication::default();

    assert_eq!(publication.replace(&frame)?, expected.as_slice());
    assert_eq!(publication.current_rows(), expected.as_slice());
    assert_eq!(publication.committed_rows(), expected.as_slice());
    assert_eq!(publication.replace_bytes(&bytes)?, expected.as_slice());
    assert_eq!(publication.current_rows(), expected.as_slice());
    assert_eq!(publication.committed_rows(), expected.as_slice());

    let (_, malformed) = bytes.split_last().ok_or("empty compact frame")?;
    assert!(matches!(
        publication.replace_bytes(malformed),
        Err(PublicationError::Meter(MeterError::Decode))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), expected.as_slice());
    let period = publication
        .committed_period()
        .ok_or("malformed replay lost prior period")?;
    assert_eq!(period.window, frame.window);
    assert_eq!(period.watermark_ms, frame.watermark_ms);
    assert_eq!(period.lag_bound_ms, frame.lag_bound_ms);
    Ok(())
}

fn compact_capped_samples() -> TestResult<(Vec<u8>, usize)> {
    const POINT_BYTES: usize = MAX_POINTS * SAMPLE_BYTES;
    const WIRE_BYTES: usize = FRAME_PREFIX_BYTES
        + 2 * EMPTY_SERIES_BYTES
        + SAMPLE_BYTES
        + FULL_SERIES_HEADER_BYTES
        + POINT_BYTES
        + PROVENANCE_BYTES;
    let mut encoder = compact_frame_prefix(3, WIRE_BYTES)?;
    encoder
        .array(3)?
        .u8(0)?
        .array(1)?
        .array(2)?
        .i64(0)?
        .f32(0.0)?;
    write_minimal_provenance(&mut encoder, "a")?;
    encoder.array(3)?.u8(1)?.array(0)?;
    write_minimal_provenance(&mut encoder, "m")?;
    encoder.array(3)?.u8(1)?.array(u64::try_from(MAX_POINTS)?)?;
    let body_start = encoder.writer().len();
    for _ in 0..MAX_POINTS {
        encoder.array(2)?.i64(1)?.f32(-0.0)?;
    }
    assert_eq!(
        encoder.writer().len().checked_sub(body_start),
        Some(POINT_BYTES)
    );
    write_minimal_provenance(&mut encoder, "b")?;
    let bytes = encoder.into_writer();
    assert_eq!(
        bytes.len().checked_sub(body_start),
        Some(POINT_BYTES + PROVENANCE_BYTES)
    );
    Ok((bytes, body_start))
}

#[test]
fn compact_f32_at_point_cap_retains_samples_and_sparse_wire_indices() -> TestResult {
    const PARTIAL_SAMPLE_BYTES: usize = SAMPLE_BYTES - 1;
    let (bytes, body_start) = compact_capped_samples()?;
    let decoded = decode_meter(&bytes)?;
    let [first, missing, last] = decoded.series.as_slice() else {
        return Err("expected two populated series separated by an empty series".into());
    };
    assert_eq!(first.unit, TimestampUnit::Seconds);
    assert_eq!(
        first.samples.as_slice(),
        &[Sample {
            timestamp_ms: 0,
            value: 0.0,
        }]
    );
    assert!(missing.samples.is_empty());
    assert_eq!(last.unit, TimestampUnit::Millis);
    assert_eq!(last.samples.len(), MAX_POINTS);
    for sample in &last.samples {
        assert_eq!(sample.timestamp_ms, 1);
        assert_eq!(sample.value.to_bits(), (-0.0_f64).to_bits());
    }
    drop(decoded);

    let first_provenance = minimal_provenance("a");
    let last_provenance = minimal_provenance("b");
    let expected = [
        idle_row(0, TimestampUnit::Seconds, &first_provenance, 0),
        idle_row(2, TimestampUnit::Millis, &last_provenance, 511),
    ];
    let mut publication = IdlePublication::default();
    assert_eq!(publication.replace_bytes(&bytes)?, expected.as_slice());

    let sample_end = body_start
        .checked_add(PARTIAL_SAMPLE_BYTES)
        .ok_or("sample offset overflow")?;
    let partial_sample = bytes.get(..sample_end).ok_or("missing sample prefix")?;
    let (_, partial_provenance) = bytes.split_last().ok_or("missing final provenance tag")?;
    for truncated in [partial_sample, partial_provenance] {
        assert!(matches!(
            publication.replace_bytes(truncated),
            Err(PublicationError::Meter(MeterError::Decode))
        ));
        assert!(publication.current_rows().is_empty());
        assert_eq!(publication.committed_rows(), expected.as_slice());
    }
    Ok(())
}

#[test]
fn misaligned_seconds_in_second_series_preserves_only_the_prior_commit() -> TestResult {
    const LAG_MS: i64 = 1_001;
    let frame = |watermark_ms, first_id: &str, second_unit| -> Result<MeterFrame, MeterError> {
        Ok(MeterFrame {
            window: Window::new(0, 1, 1_000)?,
            watermark_ms,
            lag_bound_ms: LAG_MS,
            series: vec![
                SeriesWire {
                    unit: TimestampUnit::Seconds,
                    provenance: minimal_provenance(first_id),
                    samples: vec![Sample {
                        timestamp_ms: 0,
                        value: 0.0,
                    }],
                },
                SeriesWire {
                    unit: second_unit,
                    provenance: minimal_provenance("b"),
                    samples: vec![Sample {
                        timestamp_ms: 1,
                        value: 0.0,
                    }],
                },
            ],
        })
    };
    let accepted = frame(1_000, "a", TimestampUnit::Millis)?;
    let invalid = frame(1_001, "c", TimestampUnit::Seconds)?;
    let [first, second] = accepted.series.as_slice() else {
        return Err("expected two aligned series".into());
    };
    let expected = [
        idle_row(0, TimestampUnit::Seconds, &first.provenance, 0),
        idle_row(1, TimestampUnit::Millis, &second.provenance, 0),
    ];
    let mut publication = IdlePublication::default();
    assert_eq!(publication.replace(&accepted)?, expected.as_slice());
    assert!(matches!(
        publication.replace(&invalid),
        Err(PublicationError::Meter(MeterError::SecondsNotAligned(1)))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), expected.as_slice());
    let period = publication.committed_period().ok_or("lost prior period")?;
    assert_eq!(
        (&period.window, period.watermark_ms, period.lag_bound_ms),
        (&accepted.window, 1_000, LAG_MS)
    );
    Ok(())
}
