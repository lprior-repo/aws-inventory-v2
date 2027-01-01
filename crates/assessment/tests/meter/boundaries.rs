use super::*;
use proptest::prelude::*;

#[path = "boundaries/compact_cbor.rs"]
mod compact_cbor;

fn complete_provenance() -> SeriesProvenance {
    SeriesProvenance {
        source_id: "cloudwatch:GetMetricData".to_owned(),
        source_evidence_id: "response-1".to_owned(),
        origin: SampleOrigin::CloudWatchMetric {
            requested_start_ms: FIX_START_MS,
            requested_at_ms: FIX_START_MS,
        },
        metric_unit: MetricUnit::Count,
        scope: ResourceScope::Known {
            id: "resource-1".to_owned(),
        },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    }
}

fn generic_provenance() -> SeriesProvenance {
    SeriesProvenance {
        source_id: "local:measurement".to_owned(),
        origin: SampleOrigin::Observed,
        ..complete_provenance()
    }
}

#[test]
fn equal_provenance_cannot_move_idle_to_another_series() -> Result<(), Box<dyn Error>> {
    let idle = SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    };
    let mut active = idle.clone();
    active
        .samples
        .first_mut()
        .ok_or("missing first point")?
        .value = 1.0;
    let frame = fixture_frame(vec![active, idle])?;
    let mut reversed = frame.clone();
    reversed.series.reverse();
    let mut publication = IdlePublication::default();
    let [published] = publication.replace(&frame)? else {
        return Err("expected one idle row".into());
    };
    assert_eq!(published.series_index, 1);
    let wire = encode_meter(&reversed)?;
    assert!(matches!(
        publication.replace_bytes(&wire),
        Err(PublicationError::WatermarkConflict { .. })
    ));
    assert!(publication.current_rows().is_empty());
    let [committed] = publication.committed_rows() else {
        return Err("lost prior commit".into());
    };
    assert_eq!(committed.series_index, 1);
    let [replayed] = publication.replace_bytes(&encode_meter(&frame)?)? else {
        return Err("expected one replayed row".into());
    };
    assert_eq!(replayed.series_index, 1);
    let mut fresh = IdlePublication::default();
    let [moved] = fresh.replace_bytes(&wire)? else {
        return Err("expected moved idle row".into());
    };
    assert_eq!(moved.series_index, 0);
    Ok(())
}

#[test]
fn standard_units_preserve_nonzero_evidence_across_cbor_widths() -> Result<(), Box<dyn Error>> {
    let mut samples = zero_samples();
    samples.first_mut().ok_or("missing first bucket")?.value = 0.000_001;
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples,
    }])?;
    let units = [
        MetricUnit::Count,
        MetricUnit::Bytes,
        MetricUnit::Milliseconds,
        MetricUnit::Seconds,
        MetricUnit::Percent,
        MetricUnit::Microseconds,
        MetricUnit::Kilobytes,
        MetricUnit::Megabytes,
        MetricUnit::Gigabytes,
        MetricUnit::Terabytes,
        MetricUnit::Bits,
        MetricUnit::Kilobits,
        MetricUnit::Megabits,
        MetricUnit::Gigabits,
        MetricUnit::Terabits,
        MetricUnit::BytesPerSecond,
        MetricUnit::KilobytesPerSecond,
        MetricUnit::MegabytesPerSecond,
        MetricUnit::GigabytesPerSecond,
        MetricUnit::TerabytesPerSecond,
        MetricUnit::BitsPerSecond,
        MetricUnit::KilobitsPerSecond,
        MetricUnit::MegabitsPerSecond,
        MetricUnit::GigabitsPerSecond,
        MetricUnit::TerabitsPerSecond,
        MetricUnit::CountPerSecond,
        MetricUnit::None,
    ];
    for unit in units {
        frame
            .series
            .first_mut()
            .ok_or("missing series")?
            .provenance
            .metric_unit = unit;
        let decoded = decode_meter(&encode_meter(&frame)?)?;
        assert_eq!(decoded, frame);
        let rows = classify_frame(&decoded)?;
        let [row] = rows.as_slice() else {
            return Err("expected one series".into());
        };
        assert_eq!(row.provenance.metric_unit, unit);
        assert_eq!(row.evidence.status, SeriesStatus::Active);
    }
    Ok(())
}

fn independent_metric_unit_wire(code: u8, origin: SampleOrigin) -> Result<Vec<u8>, Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: SeriesProvenance {
            origin,
            ..complete_provenance()
        },
        samples: zero_samples(),
    }])?;
    let mut wire = independent_meter_wire(&frame, origin)?;
    let metric_position = first_metric_unit_code(&wire)?.0;
    wire.splice(metric_position..metric_position + 1, [0x18, code]);
    Ok(wire)
}

fn encode_sample_origin(
    encoder: &mut minicbor::Encoder<Vec<u8>>,
    origin: SampleOrigin,
) -> Result<(), Box<dyn Error>> {
    match origin {
        SampleOrigin::Observed => {
            encoder.array(1)?.u8(0)?;
        }
        SampleOrigin::Derived => {
            encoder.array(1)?.u8(1)?;
        }
        SampleOrigin::Unknown => {
            encoder.array(1)?.u8(2)?;
        }
        SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        } => {
            encoder
                .array(3)?
                .u8(3)?
                .i64(requested_start_ms)?
                .i64(requested_at_ms)?;
        }
    }
    Ok(())
}

fn provenance_origin_offsets(wire: &[u8]) -> Result<(usize, usize, usize, usize), Box<dyn Error>> {
    let mut decoder = minicbor::Decoder::new(wire);
    if decoder.array()? != Some(5) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    for _ in 0..5 {
        decoder.i64()?;
    }
    if decoder.array()? != Some(1) || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    let sample_count = decoder.array()?.ok_or(MeterError::Malformed)?;
    for _ in 0..sample_count {
        if decoder.array()? != Some(2) {
            return Err(MeterError::Malformed.into());
        }
        decoder.i64()?;
        decoder.f64()?;
    }
    let provenance_start = decoder.position();
    if decoder.array()? != Some(7) {
        return Err(MeterError::Malformed.into());
    }
    decoder.str()?;
    decoder.str()?;
    let origin_start = decoder.position();
    let origin_len = decoder.array()?.ok_or(MeterError::Malformed)?;
    let tag_position = decoder.position();
    let tag = decoder.u8()?;
    match (tag, origin_len) {
        (0..=2, 1) => {}
        (3, 3) => {
            decoder.i64()?;
            decoder.i64()?;
        }
        _ => return Err(MeterError::Malformed.into()),
    }
    Ok((
        provenance_start,
        origin_start,
        tag_position,
        decoder.position(),
    ))
}

fn first_bucket_wire_offset(wire: &[u8]) -> Result<usize, Box<dyn Error>> {
    let mut decoder = minicbor::Decoder::new(wire);
    if decoder.array()? != Some(5) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.i64()?;
    decoder.i64()?;
    Ok(decoder.position())
}

fn first_metric_unit_code(wire: &[u8]) -> Result<(usize, u8), Box<dyn Error>> {
    let mut decoder = minicbor::Decoder::new(wire);
    if decoder.array()? != Some(5) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    for _ in 0..5 {
        decoder.i64()?;
    }
    if decoder.array()? != Some(1) || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    let Some(sample_count) = decoder.array()? else {
        return Err(MeterError::Malformed.into());
    };
    for _ in 0..sample_count {
        if decoder.array()? != Some(2) {
            return Err(MeterError::Malformed.into());
        }
        decoder.i64()?;
        decoder.f64()?;
    }
    if decoder.array()? != Some(7) {
        return Err(MeterError::Malformed.into());
    }
    decoder.str()?;
    decoder.str()?;
    match decoder.array()?.ok_or(MeterError::Malformed)? {
        1 => {
            decoder.u8()?;
        }
        3 => {
            decoder.u8()?;
            decoder.i64()?;
            decoder.i64()?;
        }
        _ => return Err(MeterError::Malformed.into()),
    }
    let position = decoder.position();

    Ok((position, decoder.u8()?))
}

fn maximum_sample_wire_offsets(wire: &[u8]) -> Result<(usize, usize), Box<dyn Error>> {
    let mut decoder = minicbor::Decoder::new(wire);
    if decoder.array()? != Some(5) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    for _ in 0..5 {
        decoder.i64()?;
    }
    if decoder.array()? != Some(1) || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(512) {
        return Err(MeterError::Malformed.into());
    }
    let body_start = decoder.position();
    if decoder.array()? != Some(2) {
        return Err(MeterError::Malformed.into());
    }
    decoder.i64()?;
    Ok((body_start, decoder.position()))
}

#[test]
fn decode_truncated_maximum_sample_payload_reports_eof() -> Result<(), Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: (0..512)
            .map(|_| Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            })
            .collect(),
    }])?;
    let wire = encode_meter(&frame)?;
    assert_eq!(decode_meter(&wire)?, frame);

    let (body_start, partial_sample_end) = maximum_sample_wire_offsets(&wire)?;
    assert!(matches!(
        decode_meter(&wire[..body_start]),
        Err(MeterError::Decode)
    ));
    assert!(matches!(
        decode_meter(&wire[..partial_sample_end]),
        Err(MeterError::Decode)
    ));

    let mut malformed_pair = wire;
    assert_eq!(malformed_pair[body_start], 0x82);
    malformed_pair[body_start] = 0x81;
    assert!(matches!(
        decode_meter(&malformed_pair),
        Err(MeterError::Malformed)
    ));
    Ok(())
}

#[test]
fn metric_unit_wire_codes_are_stable_at_the_known_boundary() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    for (unit, expected_code) in [
        (MetricUnit::Count, 0),
        (MetricUnit::Bytes, 1),
        (MetricUnit::Milliseconds, 2),
        (MetricUnit::Seconds, 3),
        (MetricUnit::Percent, 4),
        (MetricUnit::GigabytesPerSecond, 18),
        (MetricUnit::GigabitsPerSecond, 23),
        (MetricUnit::TerabitsPerSecond, 24),
        (MetricUnit::CountPerSecond, 25),
        (MetricUnit::None, 26),
    ] {
        frame.series[0].provenance.metric_unit = unit;
        let wire = encode_meter(&frame)?;
        let (position, code) = first_metric_unit_code(&wire)?;
        assert_eq!(code, expected_code, "metric unit wire code at {position}");
        assert_eq!(decode_meter(&wire)?.series[0].provenance.metric_unit, unit);
        if expected_code >= 23 {
            let mut publication = IdlePublication::default();
            let [published] = publication.replace_bytes(&wire)? else {
                return Err("expected boundary metric unit to publish one idle row".into());
            };
            assert_eq!(published.provenance.metric_unit, unit);
            assert_eq!(published.evidence.status, SeriesStatus::IdleZero);
        }
    }
    Ok(())
}

#[test]
fn metric_unit_codes_25_and_26_decode_from_independent_cbor() -> Result<(), Box<dyn Error>> {
    for (unit, expected_code, swapped_unit, swapped_code) in [
        (MetricUnit::CountPerSecond, 25, MetricUnit::None, 26),
        (MetricUnit::None, 26, MetricUnit::CountPerSecond, 25),
    ] {
        let independent_wire = independent_metric_unit_wire(
            expected_code,
            SampleOrigin::CloudWatchMetric {
                requested_start_ms: FIX_START_MS,
                requested_at_ms: FIX_START_MS,
            },
        )?;
        let decoded = decode_meter(&independent_wire)?;
        assert_eq!(decoded.series[0].provenance.metric_unit, unit);
        let mut publication = IdlePublication::default();
        let [published] = publication.replace_bytes(&independent_wire)? else {
            return Err("expected independent wire to publish one idle row".into());
        };
        assert_eq!(published.provenance.metric_unit, unit);

        let adverse_swap_wire = independent_metric_unit_wire(
            swapped_code,
            SampleOrigin::CloudWatchMetric {
                requested_start_ms: FIX_START_MS,
                requested_at_ms: FIX_START_MS,
            },
        )?;
        let swapped = decode_meter(&adverse_swap_wire)?;
        assert_eq!(swapped.series[0].provenance.metric_unit, swapped_unit);
        assert_ne!(swapped.series[0].provenance.metric_unit, unit);
        let mut swapped_publication = IdlePublication::default();
        let [swapped_published] = swapped_publication.replace_bytes(&adverse_swap_wire)? else {
            return Err("expected swapped wire to publish one idle row".into());
        };
        assert_eq!(swapped_published.provenance.metric_unit, swapped_unit);

        let mut encoded_frame = fixture_frame(vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: zero_samples(),
        }])?;
        encoded_frame.series[0].provenance.metric_unit = unit;
        let encoded = encode_meter(&encoded_frame)?;
        let (position, code) = first_metric_unit_code(&encoded)?;
        assert_eq!(code, expected_code);
        assert_eq!(&encoded[position..position + 2], &[0x18, expected_code]);
        assert_eq!(encoded, independent_wire);
    }
    Ok(())
}

#[test]
fn first_unknown_metric_unit_code_rejects_wire_and_publication() -> Result<(), Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let valid_wire = encode_meter(&frame)?;
    let (position, code) = first_metric_unit_code(&valid_wire)?;
    assert_eq!(code, 0);

    let mut unknown_wire = valid_wire.clone();
    unknown_wire[position] = 0x18;
    unknown_wire.insert(position + 1, 27);
    assert!(matches!(
        decode_meter(&unknown_wire),
        Err(MeterError::UnknownMetricUnit(27))
    ));

    let mut publication = IdlePublication::default();
    let committed = publication.replace_bytes(&valid_wire)?.to_vec();
    assert_eq!(committed.len(), 1);
    assert!(matches!(
        publication.replace_bytes(&unknown_wire),
        Err(PublicationError::Meter(MeterError::UnknownMetricUnit(27)))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), committed);
    assert_eq!(publication.replace_bytes(&valid_wire)?, committed);
    Ok(())
}

#[test]
fn cloudwatch_period_is_enforced_on_frame_and_wire_admission() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::{IdlePublication, PublicationError};
    let valid_frame = MeterFrame {
        window: Window::from_half_open(0, 10_000, 10_000)?,
        watermark_ms: 10_000,
        lag_bound_ms: 10_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                origin: SampleOrigin::CloudWatchMetric {
                    requested_start_ms: 0,
                    requested_at_ms: 0,
                },
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: 0,
                value: 0.0,
            }],
        }],
    };
    let valid_wire = encode_meter(&valid_frame)?;
    let mut invalid_period_wire = valid_wire.clone();
    let mut decoder = minicbor::Decoder::new(&mut invalid_period_wire);
    decoder.array()?;
    decoder.u8()?;
    decoder.array()?;
    decoder.i64()?;
    decoder.i64()?;
    let offset = decoder.position();
    assert_eq!(decoder.i64()?, 10_000);
    let end = decoder.position();
    minicbor::Encoder::new(&mut invalid_period_wire[offset..end]).i64(7_000)?;
    let invalid_period_frame = MeterFrame {
        window: Window::from_half_open(0, 10_000, 7_000)?,
        ..valid_frame.clone()
    };
    assert!(matches!(
        classify_frame(&invalid_period_frame),
        Err(MeterError::BucketMs(7_000))
    ));
    assert!(matches!(
        encode_meter(&invalid_period_frame),
        Err(MeterError::BucketMs(7_000))
    ));
    assert!(matches!(
        decode_meter(&invalid_period_wire),
        Err(MeterError::BucketMs(7_000))
    ));
    let mut publication = IdlePublication::default();
    let committed = publication.replace_bytes(&valid_wire)?.to_vec();
    assert_eq!(committed.len(), 1);
    assert!(matches!(
        publication.replace_bytes(&invalid_period_wire),
        Err(PublicationError::Meter(MeterError::BucketMs(7_000)))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), committed);
    assert_eq!(publication.replace_bytes(&valid_wire)?, committed);

    let mut generic = invalid_period_frame;
    generic.window = Window::from_half_open(1, 7_000, 5_000)?;
    generic.watermark_ms = 7_000;
    generic.series[0].samples[0].timestamp_ms = 1;
    generic.series[0].provenance = generic_provenance();
    assert_eq!(
        decode_meter(&encode_meter(&generic)?)?.window,
        generic.window
    );
    Ok(())
}

#[test]
fn cloudwatch_partial_final_period_is_not_published_idle() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::IdlePublication;
    let valid = cloudwatch_metric_frame(10_000, 10_000, 30_000, 10_000)?;
    let mut partial = cloudwatch_metric_frame(10_000, 10_000, 27_000, 10_000)?;
    partial.window = Window::from_half_open(10_000, 17_000, 10_000)?;
    partial.watermark_ms = 27_000;
    partial.lag_bound_ms = 10_000;
    let evidence = classify_frame(&partial)?[0].evidence;
    assert_eq!(evidence.status, SeriesStatus::Partial);
    assert_eq!(
        (
            evidence.expected_buckets,
            evidence.present_buckets,
            evidence.missing_buckets
        ),
        (1, 1, 0)
    );
    let partial_wire = encode_meter(&partial)?;
    assert_eq!(
        classify_frame(&decode_meter(&partial_wire)?)?[0]
            .evidence
            .status,
        SeriesStatus::Partial
    );
    let mut generic = partial.clone();
    generic.series[0].provenance = generic_provenance();
    assert_eq!(
        classify_frame(&generic)?[0].evidence.status,
        SeriesStatus::IdleZero
    );
    let generic_wire = encode_meter(&generic)?;
    let mut generic_publication = IdlePublication::default();
    assert_eq!(
        generic_publication.replace(&generic)?[0].evidence.status,
        SeriesStatus::IdleZero
    );
    let mut generic_wire_publication = IdlePublication::default();
    assert_eq!(
        generic_wire_publication.replace_bytes(&generic_wire)?[0]
            .evidence
            .status,
        SeriesStatus::IdleZero
    );

    for encoded in [false, true] {
        let mut publication = IdlePublication::default();
        let prior = if encoded {
            publication.replace_bytes(&encode_meter(&valid)?)?
        } else {
            publication.replace(&valid)?
        }
        .to_vec();
        assert_eq!(prior.len(), 1);
        let rows = if encoded {
            publication.replace_bytes(&partial_wire)?
        } else {
            publication.replace(&partial)?
        };
        assert!(rows.is_empty());
        assert!(publication.current_rows().is_empty());
        assert!(publication.committed_rows().is_empty());
        assert_eq!(
            publication
                .committed_period()
                .ok_or("missing partial commit")?
                .watermark_ms,
            partial.watermark_ms
        );
        let mut recovered = cloudwatch_metric_frame(10_000, 10_000, 30_000, 10_000)?;
        recovered.watermark_ms = partial.watermark_ms + 1;
        recovered.lag_bound_ms = 7_001;
        recovered.series[0].provenance.origin = SampleOrigin::CloudWatchMetric {
            requested_start_ms: 10_000,
            requested_at_ms: recovered.watermark_ms,
        };
        let next_rows = if encoded {
            publication.replace_bytes(&encode_meter(&recovered)?)?
        } else {
            publication.replace(&recovered)?
        };
        assert_eq!(next_rows.len(), 1);
        assert_eq!(next_rows[0].evidence.status, SeriesStatus::IdleZero);
        assert_eq!(publication.current_rows(), publication.committed_rows());
        assert_eq!(publication.current_rows().len(), 1);
    }
    Ok(())
}

#[test]
fn cloudwatch_get_metric_statistics_accepts_twenty_seconds_and_rejects_unaligned_start()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::{IdlePublication, PublicationError};
    let start = FIX_START_MS;
    let mut statistics = cloudwatch_metric_frame(start, start, start + 20_000, 20_000)?;
    statistics.watermark_ms = start + 20_000;
    statistics.lag_bound_ms = 0;
    statistics.series[0].provenance.source_id = "cloudwatch:GetMetricStatistics".to_owned();
    statistics.series[0].provenance.origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: start,
        requested_at_ms: statistics.watermark_ms,
    };
    let statistics_wire = encode_meter(&statistics)?;
    let evidence = classify_frame(&statistics)?[0].evidence;
    assert_eq!(evidence.status, SeriesStatus::IdleZero);
    assert_eq!(
        (
            evidence.expected_buckets,
            evidence.present_buckets,
            evidence.missing_buckets
        ),
        (1, 1, 0)
    );
    assert_eq!(decode_meter(&statistics_wire)?, statistics);

    let unaligned_start = start + 10_000;
    let mut unaligned =
        cloudwatch_metric_frame(unaligned_start, unaligned_start, unaligned_start, 20_000)?;
    unaligned.series[0].provenance.source_id = "cloudwatch:GetMetricStatistics".to_owned();
    let unaligned_wire = independent_meter_wire(&unaligned, unaligned.series[0].provenance.origin)?;
    assert!(matches!(
        Window::from_cloudwatch(unaligned_start, unaligned_start + 20_000, 20),
        Err(MeterError::UnalignedStart(timestamp)) if timestamp == unaligned_start
    ));
    assert!(matches!(
        classify_frame(&unaligned),
        Err(MeterError::UnalignedStart(timestamp)) if timestamp == unaligned_start
    ));
    assert!(matches!(
        encode_meter(&unaligned),
        Err(MeterError::UnalignedStart(timestamp)) if timestamp == unaligned_start
    ));
    assert!(matches!(
        decode_meter(&unaligned_wire),
        Err(MeterError::UnalignedStart(timestamp)) if timestamp == unaligned_start
    ));

    for encoded in [false, true] {
        let mut publication = IdlePublication::default();
        let prior = if encoded {
            publication.replace_bytes(&statistics_wire)?
        } else {
            publication.replace(&statistics)?
        }
        .to_vec();
        assert_eq!(prior.len(), 1);
        assert_eq!(prior[0].evidence.status, SeriesStatus::IdleZero);
        assert_eq!(
            publication
                .committed_period()
                .ok_or("missing GetMetricStatistics commit")?
                .window
                .bucket_ms(),
            20_000
        );
        assert!(matches!(
            if encoded {
                publication.replace_bytes(&unaligned_wire)
            } else {
                publication.replace(&unaligned)
            },
            Err(PublicationError::Meter(MeterError::UnalignedStart(timestamp)))
                if timestamp == unaligned_start
        ));
        assert!(publication.current_rows().is_empty());
        assert_eq!(publication.committed_rows(), prior);
        let recovered = if encoded {
            publication.replace_bytes(&statistics_wire)?
        } else {
            publication.replace(&statistics)?
        };
        assert_eq!(recovered, prior);
        assert_eq!(publication.current_rows(), prior);
    }
    Ok(())
}

fn cloudwatch_metric_frame(
    effective_start_ms: i64,
    requested_start_ms: i64,
    requested_at_ms: i64,
    bucket_ms: i64,
) -> Result<MeterFrame, MeterError> {
    let end_ms = effective_start_ms
        .checked_add(bucket_ms)
        .ok_or(MeterError::TimestampOverflow)?;
    Ok(MeterFrame {
        window: Window::from_half_open(effective_start_ms, end_ms, bucket_ms)?,
        watermark_ms: end_ms,
        lag_bound_ms: bucket_ms,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "cloudwatch:GetMetricData".to_owned(),
                source_evidence_id: "boundary-response".to_owned(),
                origin: SampleOrigin::CloudWatchMetric {
                    requested_start_ms,
                    requested_at_ms,
                },
                metric_unit: MetricUnit::Count,
                scope: ResourceScope::Known {
                    id: "resource-1".to_owned(),
                },
                eligibility: ResourceEligibility::Eligible,
                completeness: SourceCompleteness::Complete,
            },
            samples: vec![Sample {
                timestamp_ms: effective_start_ms,
                value: 0.0,
            }],
        }],
    })
}

fn wrong_effective_window(frame: &MeterFrame) -> Result<MeterFrame, MeterError> {
    let start_ms = frame
        .window
        .start_ms()
        .checked_add(frame.window.bucket_ms())
        .ok_or(MeterError::TimestampOverflow)?;
    let requested_start_ms = match frame.series.first().map(|series| series.provenance.origin) {
        Some(SampleOrigin::CloudWatchMetric {
            requested_start_ms, ..
        }) => requested_start_ms,
        _ => return Err(MeterError::InvalidProvenance),
    };
    let end_ms = start_ms
        .checked_add(frame.window.bucket_ms())
        .and_then(|end| {
            requested_start_ms
                .checked_add(1)
                .map(|requested_end| end.max(requested_end))
        })
        .ok_or(MeterError::TimestampOverflow)?;
    let mut wrong = frame.clone();
    wrong.window = Window::from_half_open(start_ms, end_ms, frame.window.bucket_ms())?;
    wrong.watermark_ms = end_ms;
    wrong.series[0].samples[0].timestamp_ms = start_ms;
    Ok(wrong)
}

fn wrong_period_frame(frame: &MeterFrame, bucket_ms: i64) -> Result<MeterFrame, MeterError> {
    let start_ms = frame.window.start_ms();
    let end_ms = frame
        .window
        .end_ms()
        .checked_add(1)
        .ok_or(MeterError::TimestampOverflow)?;
    let mut wrong = frame.clone();
    wrong.window = Window::from_half_open(start_ms, end_ms, bucket_ms)?;
    wrong.watermark_ms = end_ms;
    wrong.lag_bound_ms = bucket_ms;
    wrong.series[0].samples[0].timestamp_ms = start_ms;
    Ok(wrong)
}

fn test_metric_unit_code(unit: MetricUnit) -> u8 {
    match unit {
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
    }
}

fn encode_test_provenance(
    encoder: &mut minicbor::Encoder<Vec<u8>>,
    provenance: &SeriesProvenance,
    origin: SampleOrigin,
) -> Result<(), Box<dyn Error>> {
    encoder
        .array(7)?
        .str(&provenance.source_id)?
        .str(&provenance.source_evidence_id)?;
    encode_sample_origin(encoder, origin)?;
    encoder.u8(test_metric_unit_code(provenance.metric_unit))?;
    match &provenance.scope {
        ResourceScope::Known { id } => {
            encoder.array(2)?.u8(0)?.str(id)?;
        }
        ResourceScope::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder
                .array(3)?
                .u8(1)?
                .str(explanation)?
                .str(evidence_id)?;
        }
    }
    match &provenance.eligibility {
        ResourceEligibility::Eligible => {
            encoder.array(1)?.u8(0)?;
        }
        ResourceEligibility::Default => {
            encoder.array(1)?.u8(1)?;
        }
        ResourceEligibility::Ineligible {
            explanation,
            evidence_id,
        } => {
            encoder
                .array(3)?
                .u8(2)?
                .str(explanation)?
                .str(evidence_id)?;
        }
        ResourceEligibility::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder
                .array(3)?
                .u8(3)?
                .str(explanation)?
                .str(evidence_id)?;
        }
    }
    match &provenance.completeness {
        SourceCompleteness::Complete => {
            encoder.array(1)?.u8(0)?;
        }
        SourceCompleteness::Partial {
            explanation,
            evidence_id,
        } => {
            encoder
                .array(3)?
                .u8(1)?
                .str(explanation)?
                .str(evidence_id)?;
        }
        SourceCompleteness::Unknown {
            explanation,
            evidence_id,
        } => {
            encoder
                .array(3)?
                .u8(2)?
                .str(explanation)?
                .str(evidence_id)?;
        }
    }
    Ok(())
}

fn independent_meter_wire(
    frame: &MeterFrame,
    origin: SampleOrigin,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let series = frame.series.first().ok_or("missing wire series")?;
    let mut encoder = minicbor::Encoder::new(Vec::new());
    encoder
        .array(5)?
        .u8(3)?
        .array(3)?
        .i64(frame.window.start_ms())?
        .i64(frame.window.end_ms())?
        .i64(frame.window.bucket_ms())?
        .i64(frame.watermark_ms)?
        .i64(frame.lag_bound_ms)?
        .array(1)?
        .array(3)?
        .u8(match series.unit {
            TimestampUnit::Seconds => 0,
            TimestampUnit::Millis => 1,
        })?
        .array(u64::try_from(series.samples.len())?)?;
    for sample in &series.samples {
        let wire_timestamp = match series.unit {
            TimestampUnit::Seconds if sample.timestamp_ms % 1_000 == 0 => {
                sample.timestamp_ms / 1_000
            }
            TimestampUnit::Seconds => {
                return Err(MeterError::SecondsNotAligned(sample.timestamp_ms).into());
            }
            TimestampUnit::Millis => sample.timestamp_ms,
        };
        encoder.array(2)?.i64(wire_timestamp)?.f64(sample.value)?;
    }
    encode_test_provenance(&mut encoder, &series.provenance, origin)?;
    Ok(encoder.into_writer())
}

#[test]
fn cloudwatch_request_age_rounding_tiers_match_direct_and_wire_admission()
-> Result<(), Box<dyn Error>> {
    let minute = 60_000i64;
    let five_minutes = 5 * minute;
    let hour = 60 * minute;
    let three_hours = 3 * hour;
    let fifteen_days = 15 * 24 * hour;
    let sixty_three_days = 63 * 24 * hour;
    let requested_start_ms = FIX_START_MS + 123_456;
    let cases = [
        (three_hours - 1, 1_000, 1_000, 2_000),
        (three_hours, minute, minute, 1_000),
        (fifteen_days - 1, minute, minute, 30_000),
        (fifteen_days, five_minutes, five_minutes, minute),
        (sixty_three_days - 1, five_minutes, five_minutes, minute),
        (sixty_three_days, hour, hour, five_minutes),
    ];
    for (age_ms, bucket_ms, alignment_ms, invalid_bucket_ms) in cases {
        let requested_at_ms = requested_start_ms
            .checked_add(age_ms)
            .ok_or(MeterError::TimestampOverflow)?;
        let effective_start_ms = requested_start_ms.div_euclid(alignment_ms) * alignment_ms;
        let frame = cloudwatch_metric_frame(
            effective_start_ms,
            requested_start_ms,
            requested_at_ms,
            bucket_ms,
        )?;
        assert_eq!(frame.window.start_ms(), effective_start_ms);
        let direct = classify_frame(&frame)?;
        assert_eq!(direct[0].evidence.status, SeriesStatus::IdleZero);
        assert_eq!(decode_meter(&encode_meter(&frame)?)?, frame);

        let valid_wire = encode_meter(&frame)?;
        let invalid_period = wrong_period_frame(&frame, invalid_bucket_ms)?;
        let expected_invalid_bucket = invalid_bucket_ms;
        assert!(matches!(
            classify_frame(&invalid_period),
            Err(MeterError::BucketMs(bucket)) if bucket == expected_invalid_bucket
        ));
        assert!(matches!(
            encode_meter(&invalid_period),
            Err(MeterError::BucketMs(bucket)) if bucket == expected_invalid_bucket
        ));
        let invalid_period_wire =
            independent_meter_wire(&invalid_period, invalid_period.series[0].provenance.origin)?;
        let mut inner_invalid_period_wire = invalid_period_wire;
        if invalid_bucket_ms == 2_000 {
            let period_position = first_bucket_wire_offset(&inner_invalid_period_wire)?;
            inner_invalid_period_wire[period_position + 1] = 0x07;
            inner_invalid_period_wire[period_position + 2] = 0xd0;
        }
        assert!(matches!(
            decode_meter(&inner_invalid_period_wire),
            Err(MeterError::BucketMs(bucket)) if bucket == expected_invalid_bucket
        ));
        let mut direct_publication = IdlePublication::default();
        let mut invalid_period_direct = IdlePublication::default();
        assert_eq!(invalid_period_direct.replace(&frame)?.len(), 1);
        assert!(matches!(
            invalid_period_direct.replace(&invalid_period),
            Err(PublicationError::Meter(MeterError::BucketMs(bucket)))
                if bucket == expected_invalid_bucket
        ));
        assert!(invalid_period_direct.current_rows().is_empty());
        assert_eq!(invalid_period_direct.committed_rows().len(), 1);
        assert_eq!(invalid_period_direct.replace(&frame)?.len(), 1);
        let mut invalid_period_wire_publication = IdlePublication::default();
        assert_eq!(
            invalid_period_wire_publication
                .replace_bytes(&valid_wire)?
                .len(),
            1
        );
        assert!(matches!(
            invalid_period_wire_publication.replace_bytes(&inner_invalid_period_wire),
            Err(PublicationError::Meter(MeterError::BucketMs(bucket)))
                if bucket == expected_invalid_bucket
        ));
        assert!(invalid_period_wire_publication.current_rows().is_empty());
        assert_eq!(invalid_period_wire_publication.committed_rows().len(), 1);
        assert_eq!(
            invalid_period_wire_publication
                .replace_bytes(&valid_wire)?
                .len(),
            1
        );
        assert_eq!(direct_publication.replace(&frame)?.len(), 1);
        let wrong = wrong_effective_window(&frame)?;
        assert!(matches!(
            classify_frame(&wrong),
            Err(MeterError::UnalignedStart(start)) if start == wrong.window.start_ms()
        ));
        assert!(matches!(
            direct_publication.replace(&wrong),
            Err(PublicationError::Meter(MeterError::UnalignedStart(_)))
        ));
        assert!(direct_publication.current_rows().is_empty());
        assert_eq!(direct_publication.committed_rows().len(), 1);
        assert_eq!(direct_publication.replace(&frame)?.len(), 1);

        let invalid_wire = independent_meter_wire(&wrong, wrong.series[0].provenance.origin)?;
        assert!(matches!(
            decode_meter(&invalid_wire),
            Err(MeterError::UnalignedStart(_))
        ));
        let mut wire_publication = IdlePublication::default();
        assert_eq!(wire_publication.replace_bytes(&valid_wire)?.len(), 1);
        assert!(matches!(
            wire_publication.replace_bytes(&invalid_wire),
            Err(PublicationError::Meter(MeterError::UnalignedStart(_)))
        ));
        assert!(wire_publication.current_rows().is_empty());
        assert_eq!(wire_publication.committed_rows().len(), 1);
        assert_eq!(wire_publication.replace_bytes(&valid_wire)?.len(), 1);
    }
    Ok(())
}

#[test]
fn origin_tags_roundtrip_and_legacy_provenance_is_rejected() -> Result<(), Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: generic_provenance(),
        samples: zero_samples(),
    }])?;
    for origin in [
        SampleOrigin::Observed,
        SampleOrigin::Derived,
        SampleOrigin::Unknown,
    ] {
        let wire = independent_meter_wire(&frame, origin)?;
        let decoded = decode_meter(&wire)?;
        assert_eq!(decoded.series[0].provenance.origin, origin);
        let mut origin_frame = frame.clone();
        origin_frame.series[0].provenance.origin = origin;
        let encoded = encode_meter(&origin_frame)?;
        assert_eq!(decode_meter(&encoded)?, origin_frame);
        assert_eq!(encoded, wire);
    }
    let metric_origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: FIX_START_MS,
        requested_at_ms: FIX_START_MS,
    };
    let metric_wire = independent_meter_wire(
        &MeterFrame {
            series: vec![SeriesWire {
                provenance: complete_provenance(),
                ..frame.series[0].clone()
            }],
            ..frame.clone()
        },
        metric_origin,
    )?;
    assert_eq!(
        decode_meter(&metric_wire)?.series[0].provenance.origin,
        metric_origin
    );
    let metric_frame = MeterFrame {
        series: vec![SeriesWire {
            provenance: complete_provenance(),
            ..frame.series[0].clone()
        }],
        ..frame.clone()
    };
    let mut inner_metric_frame = metric_frame;
    inner_metric_frame.series[0].provenance.origin = metric_origin;
    let encoded_metric = encode_meter(&inner_metric_frame)?;
    assert_eq!(decode_meter(&encoded_metric)?, inner_metric_frame);
    assert_eq!(encoded_metric, metric_wire);

    let (provenance_start, origin_start, tag_position, origin_end) =
        provenance_origin_offsets(&metric_wire)?;
    assert_eq!(metric_wire[provenance_start], 0x87);
    let mut legacy = metric_wire.clone();
    legacy[provenance_start] = 0x86;
    legacy.drain(origin_start..origin_end);
    assert!(matches!(decode_meter(&legacy), Err(MeterError::Malformed)));

    let mut unknown_tag = metric_wire;
    unknown_tag[tag_position] = 4;
    assert!(matches!(
        decode_meter(&unknown_tag),
        Err(MeterError::Malformed)
    ));
    Ok(())
}

#[test]
fn observed_alarm_and_non_cloudwatch_origins_remain_admissible() -> Result<(), Box<dyn Error>> {
    let mut frame =
        cloudwatch_metric_frame(FIX_START_MS, FIX_START_MS, FIX_START_MS, FIX_BUCKET_MS)?;
    for source_id in [
        "arn:aws:cloudwatch:us-east-1:123456789012:alarm:cpu-high",
        "local:measurement",
    ] {
        frame.series[0].provenance.source_id = source_id.to_owned();
        frame.series[0].provenance.origin = SampleOrigin::Observed;
        assert_eq!(
            classify_frame(&frame)?[0].evidence.status,
            SeriesStatus::IdleZero
        );
        let wire = encode_meter(&frame)?;
        assert_eq!(
            decode_meter(&wire)?.series[0].provenance.origin,
            SampleOrigin::Observed
        );
        let mut direct_publication = IdlePublication::default();
        assert_eq!(direct_publication.replace(&frame)?.len(), 1);
        let mut wire_publication = IdlePublication::default();
        assert_eq!(wire_publication.replace_bytes(&wire)?.len(), 1);
    }
    Ok(())
}

#[test]
fn cloudwatch_fill_derived_and_unknown_origins_never_publish_zero_as_idle()
-> Result<(), Box<dyn Error>> {
    let observed = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let observed_wire = encode_meter(&observed)?;
    for origin in [SampleOrigin::Derived, SampleOrigin::Unknown] {
        let mut unverified = observed.clone();
        unverified.series[0].provenance.origin = origin;
        assert_eq!(
            classify_frame(&unverified)?[0].evidence.status,
            SeriesStatus::Unverified
        );
        let wire = independent_meter_wire(&unverified, origin)?;
        let decoded = decode_meter(&wire)?;
        assert_eq!(decoded.series[0].provenance.origin, origin);
        assert_eq!(
            classify_frame(&decoded)?[0].evidence.status,
            SeriesStatus::Unverified
        );

        let mut direct_publication = IdlePublication::default();
        let committed = direct_publication.replace(&observed)?.to_vec();
        assert_eq!(committed.len(), 1);
        assert!(matches!(
            direct_publication.replace(&unverified),
            Err(PublicationError::WatermarkConflict { watermark_ms })
                if watermark_ms == observed.watermark_ms
        ));
        assert!(direct_publication.current_rows().is_empty());
        assert_eq!(direct_publication.committed_rows(), committed);
        assert_eq!(direct_publication.replace(&observed)?, committed);

        let mut wire_publication = IdlePublication::default();
        assert_eq!(wire_publication.replace_bytes(&observed_wire)?, committed);
        assert!(matches!(
            wire_publication.replace_bytes(&wire),
            Err(PublicationError::WatermarkConflict { watermark_ms })
                if watermark_ms == observed.watermark_ms
        ));
        assert!(wire_publication.current_rows().is_empty());
        assert_eq!(wire_publication.committed_rows(), committed);
        assert_eq!(wire_publication.replace_bytes(&observed_wire)?, committed);
    }
    Ok(())
}

#[test]
fn observed_cloudwatch_query_origin_rejects_and_preserves_commits() -> Result<(), Box<dyn Error>> {
    let valid = cloudwatch_metric_frame(FIX_START_MS, FIX_START_MS, FIX_START_MS, FIX_BUCKET_MS)?;
    let mut observed = valid.clone();
    observed.series[0].provenance.origin = SampleOrigin::Observed;
    assert!(matches!(
        classify_frame(&observed),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&observed),
        Err(MeterError::InvalidProvenance)
    ));
    let invalid_wire = independent_meter_wire(&observed, SampleOrigin::Observed)?;
    assert!(matches!(
        decode_meter(&invalid_wire),
        Err(MeterError::InvalidProvenance)
    ));

    let valid_wire = encode_meter(&valid)?;
    let mut direct_publication = IdlePublication::default();
    assert_eq!(direct_publication.replace(&valid)?.len(), 1);
    assert!(matches!(
        direct_publication.replace(&observed),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(direct_publication.current_rows().is_empty());
    assert_eq!(direct_publication.committed_rows().len(), 1);
    assert_eq!(direct_publication.replace(&valid)?.len(), 1);

    let mut wire_publication = IdlePublication::default();
    assert_eq!(wire_publication.replace_bytes(&valid_wire)?.len(), 1);
    assert!(matches!(
        wire_publication.replace_bytes(&invalid_wire),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(wire_publication.current_rows().is_empty());
    assert_eq!(wire_publication.committed_rows().len(), 1);
    assert_eq!(wire_publication.replace_bytes(&valid_wire)?.len(), 1);
    Ok(())
}

#[test]
fn provenance_error_precedes_late_sample_on_direct_admission() -> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: generic_provenance(),
        samples: zero_samples(),
    }])?;
    let valid_wire = encode_meter(&accepted)?;
    let mut adverse = accepted.clone();
    adverse.watermark_ms = FIX_START_MS;
    adverse.series[0].provenance.source_id.clear();
    adverse.series[0].samples = vec![Sample {
        timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
        value: 0.0,
    }];
    assert!(matches!(
        classify_frame(&adverse),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&adverse),
        Err(MeterError::InvalidProvenance)
    ));

    let adverse_wire = independent_meter_wire(&adverse, SampleOrigin::Observed)?;
    assert!(matches!(
        decode_meter(&adverse_wire),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == FIX_START_MS + FIX_BUCKET_MS
    ));
    let mut adverse_order = adverse.clone();
    adverse_order.series[0].provenance.source_id = "".to_owned();
    adverse_order.series[0].samples = vec![Sample {
        timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
        value: 0.0,
    }];
    assert!(matches!(
        classify_frame(&adverse_order),
        Err(MeterError::InvalidProvenance)
    ));

    let mut direct_publication = IdlePublication::default();
    let committed = direct_publication.replace(&accepted)?.to_vec();
    assert_eq!(committed.len(), 1);
    assert!(matches!(
        direct_publication.replace(&adverse),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(direct_publication.current_rows().is_empty());
    assert_eq!(direct_publication.committed_rows(), committed);
    assert_eq!(direct_publication.replace(&accepted)?, committed);

    let mut wire_publication = IdlePublication::default();
    assert_eq!(wire_publication.replace_bytes(&valid_wire)?, committed);
    assert!(matches!(
        wire_publication.replace_bytes(&adverse_wire),
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == FIX_START_MS + FIX_BUCKET_MS
    ));
    assert!(wire_publication.current_rows().is_empty());
    assert_eq!(wire_publication.committed_rows(), committed);
    assert_eq!(wire_publication.replace_bytes(&valid_wire)?, committed);
    Ok(())
}

#[test]
fn cloudwatch_effective_start_and_period_survive_reopen() -> Result<(), Box<dyn Error>> {
    let start = (12 * 60 + 32) * 60_000;
    let end = start + 60_000;
    assert!(matches!(
        Window::from_cloudwatch(start + 34_000, end, 60),
        Err(MeterError::UnalignedStart(_))
    ));
    for period in [1, 5, 10, 20, 30, 60, 300] {
        let window = Window::from_cloudwatch(start, end, period)?;
        assert_eq!(window.bucket_of(start), Some(0));
        assert_eq!(window.bucket_of(end), None);
        assert_eq!(window.bucket_count(), 60u32.div_ceil(period));
    }
    assert!(matches!(
        Window::from_cloudwatch(start, end, 7),
        Err(MeterError::BucketMs(7_000))
    ));
    let mut frame = MeterFrame {
        window: Window::from_cloudwatch(start, end, 10)?,
        watermark_ms: start + 1,
        lag_bound_ms: 60_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                origin: SampleOrigin::CloudWatchMetric {
                    requested_start_ms: start,
                    requested_at_ms: start,
                },
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: start,
                value: 0.0,
            }],
        }],
    };
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    let rows = classify_frame(&decoded)?;
    assert_eq!(rows[0].evidence.expected_buckets, 6);
    assert_eq!(rows[0].evidence.missing_buckets, 5);
    assert_eq!(rows[0].evidence.status, SeriesStatus::Partial);
    assert!(matches!(
        classify_series(
            &frame.window,
            &[Sample {
                timestamp_ms: start + 2,
                value: 0.0,
            }],
            start + 1,
            60_000,
        ),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == start + 2
    ));
    frame.series[0].samples.push(Sample {
        timestamp_ms: end,
        value: 0.0,
    });
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::SampleOutsideWindow)
    ));
    Ok(())
}

#[test]
fn zero_lag_closes_only_after_the_full_reference_end_plus_one() -> Result<(), Box<dyn Error>> {
    let window = Window::from_half_open(0, 3_000, 1_000)?;
    let samples = [
        Sample {
            timestamp_ms: 0,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 1_000,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 2_000,
            value: 0.0,
        },
    ];
    let full_reference_end_plus_one = window.end_ms() + 1;
    assert_eq!(full_reference_end_plus_one, 3_000);

    let before_close = classify_series(&window, &samples, full_reference_end_plus_one - 1, 0)?;
    assert_eq!(before_close.status, SeriesStatus::Partial);
    let at_close = classify_series(&window, &samples, full_reference_end_plus_one, 0)?;
    assert_eq!(at_close.status, SeriesStatus::IdleZero);
    let after_close = classify_series(&window, &samples, full_reference_end_plus_one + 1, 0)?;
    assert_eq!(after_close.status, SeriesStatus::Delayed);
    Ok(())
}

#[test]
fn meter_window_endpoint_counts_once_in_last_bucket() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
    let open_tail_window = Window::new(0, 120_000, 60_000)?;
    let zero_tail = [
        Sample {
            timestamp_ms: 0,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 60_000,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 120_000,
            value: 0.0,
        },
    ];
    let before_tail_closes = classify_series(&open_tail_window, &zero_tail, 120_000, 60_000)?;
    assert_eq!(before_tail_closes.status, SeriesStatus::Partial);
    assert_eq!(before_tail_closes.missing_buckets, 0);
    assert_eq!(before_tail_closes.present_buckets, 3);
    let at_tail_close = classify_series(&open_tail_window, &zero_tail, 120_001, 60_000)?;
    assert_eq!(at_tail_close.status, SeriesStatus::IdleZero);
    assert_eq!(at_tail_close.present_buckets, 3);
    assert_eq!(at_tail_close.missing_buckets, 0);
    let endpoint = FIX_START_MS + FIX_SPAN_MS;
    let samples = vec![Sample {
        timestamp_ms: endpoint,
        value: 1.0,
    }];
    let ev = classify_series(&window, &samples, endpoint, FIX_LAG_MS)?;
    check_eq!(
        ev.present_buckets,
        1,
        "endpoint occupies exactly one bucket"
    );
    check_eq!(
        ev.missing_buckets,
        3,
        "endpoint does not fill other buckets"
    );
    check_eq!(ev.deduped_duplicates, 0, "endpoint is not a duplicate");
    check_eq!(
        ev.status,
        SeriesStatus::Partial,
        "endpoint alone is partial"
    );
    check_eq!(
        bucket_index(endpoint, FIX_START_MS, FIX_BUCKET_MS, 4),
        3,
        "endpoint index is last bucket"
    );
    Ok(())
}

#[test]
fn seconds_wire_duplicates_and_collisions_keep_exact_counts_after_reopen()
-> Result<(), Box<dyn Error>> {
    let mut samples = zero_samples();
    let last_bucket = FIX_START_MS + 3 * FIX_BUCKET_MS;
    samples.extend([
        Sample {
            timestamp_ms: last_bucket,
            value: 0.0,
        },
        Sample {
            timestamp_ms: last_bucket,
            value: 1.0,
        },
    ]);
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Seconds,
        provenance: complete_provenance(),
        samples,
    }])?;
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    assert_eq!(decoded, frame);

    let rows = classify_frame(&decoded)?;
    let [row] = rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(row.evidence.status, SeriesStatus::Active);
    assert_eq!(
        (
            row.evidence.expected_buckets,
            row.evidence.present_buckets,
            row.evidence.missing_buckets,
            row.evidence.deduped_duplicates,
            row.evidence.conflicting_buckets,
        ),
        (4, 4, 0, 2, 1)
    );
    Ok(())
}

#[test]
fn meter_adjacent_and_repeated_boundary_buckets_count_once() -> Result<(), Box<dyn Error>> {
    let window = Window::new(0, 120_000, 60_000)?;
    let samples = vec![
        Sample {
            timestamp_ms: 59_999,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 59_999,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 60_000,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 60_001,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 120_000,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 120_000,
            value: 0.0,
        },
    ];
    let row = classify_series(&window, &samples, 120_001, 60_000)?;
    assert_eq!(row.status, SeriesStatus::IdleZero);
    assert_eq!(
        (
            row.expected_buckets,
            row.present_buckets,
            row.missing_buckets
        ),
        (3, 3, 0)
    );
    assert_eq!(row.deduped_duplicates, 3);
    assert_eq!(bucket_index(59_999, 0, 60_000, 3), 0);
    assert_eq!(bucket_index(60_000, 0, 60_000, 3), 1);
    assert_eq!(bucket_index(120_000, 0, 60_000, 3), 2);
    assert_eq!(bucket_index(120_001, 0, 60_000, 3), 2);
    assert_eq!(bucket_index(180_000, 0, 60_000, 3), -1);
    assert_eq!(bucket_index(1, 0, -60_000, 1), -1);
    assert_eq!(window.bucket_of(120_001), None);
    assert!(matches!(
        classify_series(
            &window,
            &[Sample {
                timestamp_ms: 120_001,
                value: 0.0
            }],
            120_000,
            60_000
        ),
        Err(MeterError::SampleOutsideWindow)
    ));
    Ok(())
}

#[test]
fn first_sample_error_wins_even_after_accumulating_a_valid_bucket() -> Result<(), Box<dyn Error>> {
    let window = Window::new(0, 120_000, 60_000)?;
    let mut samples = [
        Sample {
            timestamp_ms: 0,
            value: 0.0,
        },
        Sample {
            timestamp_ms: 120_001,
            value: 1.0,
        },
        Sample {
            timestamp_ms: 60_000,
            value: f64::NAN,
        },
    ];
    assert!(matches!(
        classify_series(&window, &samples, 120_000, 60_000),
        Err(MeterError::SampleOutsideWindow)
    ));
    samples.swap(1, 2);
    assert!(matches!(
        classify_series(&window, &samples, 120_000, 60_000),
        Err(MeterError::ValueRange(value)) if value.is_nan()
    ));
    Ok(())
}

#[test]
fn one_millisecond_is_one_complete_bucket() -> Result<(), Box<dyn Error>> {
    let window = Window::from_half_open(17, 18, 60_000)?;
    let full_second_window = Window::from_half_open(17, 1_017, 1_000)?;
    assert_eq!(Window::from_half_open(17, 1_018, 1_000)?.bucket_count(), 2);
    assert_eq!(full_second_window.bucket_count(), 1);
    let before_close = classify_series(
        &full_second_window,
        &[Sample {
            timestamp_ms: 17,
            value: 0.0,
        }],
        1_016,
        1_000,
    )?;
    assert_eq!(before_close.status, SeriesStatus::Partial);
    let at_close = classify_series(
        &full_second_window,
        &[Sample {
            timestamp_ms: 17,
            value: 0.0,
        }],
        1_017,
        1_000,
    )?;
    assert_eq!(at_close.status, SeriesStatus::IdleZero);
    assert_eq!(
        (window.start_ms(), window.end_ms(), window.bucket_count()),
        (17, 17, 1)
    );
    assert_eq!(window.bucket_of(17), Some(0));
    assert_eq!(window.bucket_of(18), None);
    let first = Sample {
        timestamp_ms: 17,
        value: 0.0,
    };
    let zero = classify_series(&window, &[first], 18, 60_000)?;
    assert_eq!(zero.status, SeriesStatus::IdleZero);
    assert_eq!(
        (
            zero.expected_buckets,
            zero.present_buckets,
            zero.missing_buckets
        ),
        (1, 1, 0)
    );
    let signed = classify_series(
        &window,
        &[
            first,
            Sample {
                value: -0.0,
                ..first
            },
        ],
        18,
        60_000,
    )?;
    assert_eq!(signed.status, SeriesStatus::IdleZero);
    assert_eq!(
        (signed.deduped_duplicates, signed.conflicting_buckets),
        (1, 0)
    );
    Ok(())
}

#[test]
fn half_open_window_excludes_request_end() -> Result<(), Box<dyn Error>> {
    let window = Window::from_half_open(0, 120_000, 60_000)?;
    let complete = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: generic_provenance(),
        samples: vec![
            Sample {
                timestamp_ms: 0,
                value: 0.0,
            },
            Sample {
                timestamp_ms: 60_000,
                value: 0.0,
            },
        ],
    }])?;
    let mut frame = MeterFrame {
        window: window.clone(),
        watermark_ms: 119_999,
        ..complete
    };
    let open_tail = classify_frame(&frame)?;
    assert_eq!(open_tail[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(open_tail[0].evidence.missing_buckets, 0);
    frame.watermark_ms = 120_000;
    let row = classify_frame(&frame)?;
    assert_eq!(row[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(
        (
            row[0].evidence.expected_buckets,
            row[0].evidence.present_buckets
        ),
        (2, 2)
    );
    assert_eq!(decode_meter(&encode_meter(&frame)?)?, frame);
    frame.series[0].samples.truncate(1);
    let missing = classify_frame(&frame)?;
    assert_eq!(missing[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(
        (
            missing[0].evidence.present_buckets,
            missing[0].evidence.missing_buckets
        ),
        (1, 1)
    );
    frame.series[0].samples.push(Sample {
        timestamp_ms: 120_000,
        value: 0.0,
    });
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::SampleOutsideWindow)
    ));
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::SampleOutsideWindow)
    ));
    let largest = Window::new(0, 30_660_000, 60_000)?;
    assert_eq!(largest.bucket_count(), 512);
    assert!(matches!(
        Window::new(0, 30_720_000, 60_000),
        Err(MeterError::BucketCount(513))
    ));
    assert_eq!(
        (window.start_ms(), window.end_ms(), window.bucket_count()),
        (0, 119_999, 2)
    );
    assert_eq!(window.bucket_of(60_000), Some(1));
    assert_eq!(window.bucket_of(120_000), None);
    assert!(matches!(
        Window::from_half_open(0, 0, 60_000),
        Err(MeterError::EmptyWindow)
    ));
    frame.window = Window::from_half_open(0, 120_001, 60_000)?;
    assert_eq!(frame.window.bucket_count(), 3);
    frame.watermark_ms = 120_002;
    assert_eq!(frame.window.bucket_of(120_000), Some(2));
    assert_eq!(frame.window.bucket_of(120_001), None);
    frame.series[0].samples.push(Sample {
        timestamp_ms: 60_000,
        value: 0.0,
    });
    let resolved_complete = classify_frame(&frame)?;
    assert_eq!(resolved_complete[0].evidence.present_buckets, 3);
    assert_eq!(resolved_complete[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(decode_meter(&encode_meter(&frame)?)?, frame);
    frame.series[0].samples.push(Sample {
        timestamp_ms: 120_001,
        value: 0.0,
    });
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::SampleOutsideWindow)
    ));
    Ok(())
}

#[test]
fn provenance_text_256_bytes_roundtrips_and_257_bytes_rejects() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: SeriesProvenance {
            origin: SampleOrigin::Observed,
            ..complete_provenance()
        },
        samples: zero_samples(),
    }])?;
    frame.series[0].provenance.source_id = "x".repeat(256);
    frame.series[0].provenance.origin = SampleOrigin::Observed;
    let accepted_provenance = frame.series[0].provenance.clone();
    let encoded = encode_meter(&frame)?;
    let decoded = decode_meter(&encoded)?;
    assert_eq!(decoded.series[0].provenance, accepted_provenance);
    let rows = classify_frame(&decoded)?;
    let [row] = rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(row.provenance, &accepted_provenance);

    let mut oversized = frame;
    oversized.series[0].provenance.source_id = "x".repeat(257);
    assert!(matches!(
        classify_frame(&oversized),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&oversized),
        Err(MeterError::InvalidProvenance)
    ));

    let mut oversized_wire = encoded;
    let source_bytes = accepted_provenance.source_id.as_bytes();
    let value_start = oversized_wire
        .windows(source_bytes.len())
        .position(|bytes| bytes == source_bytes)
        .ok_or("encoded source provenance not found")?;
    let header_start = value_start
        .checked_sub(3)
        .ok_or("invalid text header offset")?;
    assert_eq!(
        &oversized_wire[header_start..value_start],
        &[0x79, 0x01, 0x00]
    );
    oversized_wire[header_start + 2] = 1;
    oversized_wire.insert(value_start + source_bytes.len(), b'x');
    assert!(matches!(
        decode_meter(&oversized_wire),
        Err(MeterError::InvalidProvenance)
    ));
    Ok(())
}

proptest! {
    #[test]
    fn meter_proptest_missing_and_duplicate_bucket_oracle(mask in 0u8..16, duplicate in 0u32..4) {
        let mut samples = Vec::new();
        for bucket in 0..4u32 {
            if mask & (1 << bucket) != 0 {
                let sample = Sample {
                    timestamp_ms: FIX_START_MS + i64::from(bucket) * FIX_BUCKET_MS,
                    value: 0.0,
                };
                samples.push(sample);
                if duplicate == bucket {
                    samples.push(sample);
                }
            }
        }
        let frame = fixture_frame(vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples,
        }])?;
        let rows = classify_frame(&frame)?;
        let [row] = rows.as_slice() else {
            return Err(TestCaseError::fail("expected exactly one classified series"));
        };
        let present = mask.count_ones();
        prop_assert_eq!(row.evidence.expected_buckets, 4);
        prop_assert_eq!(row.evidence.present_buckets, present);
        prop_assert_eq!(row.evidence.missing_buckets, 4 - present);
        prop_assert_eq!(
            row.evidence.deduped_duplicates,
            u32::from(duplicate < 4 && mask & (1 << duplicate) != 0)
        );
        let expected = match present {
            0 => SeriesStatus::Missing,
            4 => SeriesStatus::IdleZero,
            _ if mask & 0b1000 == 0 => SeriesStatus::Delayed,
            _ => SeriesStatus::Partial,
        };
        prop_assert_eq!(row.evidence.status, expected);
    }

    #[test]
    fn meter_proptest_permutation_invariance(
        rotate in 0usize..4,
        reverse in any::<bool>(),
    ) {
        let mut samples = zero_samples();
        samples[1].value = 2.5;
        samples[3].value = 4.25;
        let baseline = classify_samples(&samples)?;
        if reverse { samples.reverse(); }
        let rotated: Vec<Sample> = samples[rotate..].iter().chain(&samples[..rotate]).cloned().collect();
        let permuted = classify_samples(&rotated)?;
        prop_assert_eq!(baseline, permuted);
    }

    #[test]
    fn meter_proptest_cbor_roundtrip_both_units(
        bucket_choice in 0u8..3,
        bucket_idx in 0u32..4,
        offset_steps in 0u32..600,
        subsecond_ms in 1i64..1_000,
        seconds in any::<bool>(),
        value in any::<f64>(),
    ) {
        let bucket_ms = match bucket_choice { 0 => 60_000i64, 1 => 300_000, _ => 1_800_000 };
        let start = 1_735_689_600_000i64;
        let count = 4u32;
        let offset_ms = offset_steps % u32::try_from(bucket_ms / 1000)
            .map_err(|_| TestCaseError::fail("fixture bucket step does not fit u32"))?;
        let inner_offset_ms = offset_ms * 1000;
        let ts = start + i64::from(bucket_idx) * bucket_ms + i64::from(inner_offset_ms)
            + if seconds { 0 } else { subsecond_ms };
        let finite_value = if value.is_finite() && value.abs() <= 1.0e15 { value } else { 1.25 };
        let unit = if seconds { TimestampUnit::Seconds } else { TimestampUnit::Millis };
        let window = Window::from_half_open(start, start + i64::from(count) * bucket_ms, bucket_ms)?;
        let frame = MeterFrame {
            window,
            watermark_ms: start + count as i64 * bucket_ms + 300_000,
            lag_bound_ms: 300_000,
            series: vec![SeriesWire { unit, provenance: generic_provenance(), samples: vec![Sample { timestamp_ms: ts, value: finite_value }] }],
        };
        let decoded = decode_meter(&encode_meter(&frame)?)?;
        prop_assert_eq!(decoded.window.start_ms(), frame.window.start_ms());
        prop_assert_eq!(decoded.window.end_ms(), frame.window.end_ms());
        prop_assert_eq!(decoded.window.bucket_ms(), frame.window.bucket_ms());
        prop_assert_eq!(decoded.series[0].samples[0].timestamp_ms, frame.series[0].samples[0].timestamp_ms);
        prop_assert_eq!(decoded.series[0].samples[0].value.to_bits(), frame.series[0].samples[0].value.to_bits());
        let ev = classify_frame(&decoded)?;
        prop_assert_eq!(decoded.window.bucket_of(ts), Some(bucket_idx));
        prop_assert_eq!(ev[0].timestamp_unit, unit);
        prop_assert_eq!(ev[0].evidence.expected_buckets, count);
        prop_assert_eq!(ev[0].evidence.present_buckets, 1);
        prop_assert_eq!(ev[0].evidence.missing_buckets, count - 1);
    }

    #[test]
    fn meter_proptest_collisions_have_exact_counts_status_and_provenance(
        first_mask in 1u8..16,
        first_collision_count in 1u8..5,
        second_mask in 1u8..16,
        second_collision_count in 1u8..5,
        reverse in any::<bool>(),
    ) {
        let make_samples = |mask: u8, collision_count: u8| {
            let mut samples = Vec::new();
            for bucket in 0..4u8 {
                samples.push(Sample {
                    timestamp_ms: FIX_START_MS + i64::from(bucket) * FIX_BUCKET_MS,
                    value: 0.0,
                });
                if mask & (1 << bucket) != 0 {
                    for _ in 0..collision_count {
                        samples.push(Sample {
                            timestamp_ms: FIX_START_MS + i64::from(bucket) * FIX_BUCKET_MS,
                            value: 1.0,
                        });
                    }
                }
            }
            if reverse {
                samples.reverse();
            }
            samples
        };
        let mut first_provenance = complete_provenance();
        first_provenance.source_id = "cloudwatch:GetMetricData".to_owned();
        first_provenance.source_evidence_id = "response-first".to_owned();
        if let ResourceScope::Known { id } = &mut first_provenance.scope {
            *id = "resource-first".to_owned();
        }
        let mut second_provenance = complete_provenance();
        second_provenance.source_id = "cloudwatch:GetMetricStatistics".to_owned();
        second_provenance.source_evidence_id = "response-second".to_owned();
        second_provenance.metric_unit = MetricUnit::Bytes;
        if let ResourceScope::Known { id } = &mut second_provenance.scope {
            *id = "resource-second".to_owned();
        }
        let frame = fixture_frame(vec![
            SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: first_provenance.clone(),
                samples: make_samples(first_mask, first_collision_count),
            },
            SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: second_provenance.clone(),
                samples: make_samples(second_mask, second_collision_count),
            },
        ])?;
        let decoded = decode_meter(&encode_meter(&frame)?)?;
        let rows = classify_frame(&decoded)?;
        prop_assert_eq!(rows.len(), 2);
        for (row, provenance, mask, collision_count) in [
            (&rows[0], &first_provenance, first_mask, first_collision_count),
            (&rows[1], &second_provenance, second_mask, second_collision_count),
        ] {
            let conflicts = if collision_count == 0 { 0 } else { mask.count_ones() };
            let duplicates = mask.count_ones() * u32::from(collision_count);
            let status = if conflicts == 0 { SeriesStatus::IdleZero } else { SeriesStatus::Active };
            prop_assert_eq!(row.provenance, provenance);
            prop_assert_eq!(row.evidence.status, status);
            prop_assert_eq!(row.evidence.expected_buckets, 4);
            prop_assert_eq!(row.evidence.present_buckets, 4);
            prop_assert_eq!(row.evidence.missing_buckets, 0);
            prop_assert_eq!(row.evidence.deduped_duplicates, duplicates);
            prop_assert_eq!(row.evidence.conflicting_buckets, conflicts);
        }
    }
}
