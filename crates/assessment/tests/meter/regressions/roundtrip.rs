use super::*;
use proptest::prelude::*;

#[test]
fn public_frame_sequence_preserves_success_missing_and_recovery() -> Result<(), Box<dyn Error>> {
    let mut accepted = fixture_frame(vec![
        SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: zero_samples(),
        },
        SeriesWire {
            unit: TimestampUnit::Seconds,
            provenance: complete_provenance(),
            samples: zero_samples(),
        },
    ])?;
    accepted.series[0].provenance.source_evidence_id = "success-millis".to_owned();
    accepted.series[1].provenance.source_evidence_id = "success-seconds".to_owned();
    let accepted_wire = decode_meter(&encode_meter(&accepted)?)?;
    let first = classify_frame(&accepted_wire)?;
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].timestamp_unit, TimestampUnit::Millis);
    assert_eq!(first[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(first[0].provenance, &accepted.series[0].provenance);
    assert_eq!(first[1].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(first[1].provenance, &accepted.series[1].provenance);
    assert_eq!(first[1].timestamp_unit, TimestampUnit::Seconds);
    for row in &first {
        assert_eq!(row.evidence.expected_buckets, 4);
        assert_eq!(row.evidence.present_buckets, 4);
        assert_eq!(row.evidence.missing_buckets, 0);
        assert_eq!(row.evidence.deduped_duplicates, 0);
        assert_eq!(row.evidence.conflicting_buckets, 0);
    }
    assert_eq!(
        classify_frame(&decode_meter(&encode_meter(&accepted)?)?)?,
        first
    );

    let mut adverse = accepted.clone();
    adverse.series[0].samples.remove(1);
    adverse.series[0].provenance.source_evidence_id = "missing-millis".to_owned();
    adverse.series[1].provenance.source_evidence_id = "remaining-seconds".to_owned();
    adverse.watermark_ms = FIX_WATERMARK_MS + 1;
    adverse.lag_bound_ms = FIX_LAG_MS + 1;
    let adverse_wire = decode_meter(&encode_meter(&adverse)?)?;
    let adverse_rows = classify_frame(&adverse_wire)?;
    assert_eq!(adverse_rows.len(), 2);
    assert_eq!(adverse_rows[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(adverse_rows[0].evidence.missing_buckets, 1);
    assert_eq!(adverse_rows[0].provenance, &adverse.series[0].provenance);
    assert_ne!(adverse_rows[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(adverse_rows[1].evidence, first[1].evidence);

    let mut invalid = accepted.clone();
    invalid.watermark_ms = adverse.watermark_ms + 1;
    invalid.series[1].samples.push(Sample {
        timestamp_ms: FIX_START_MS + FIX_SPAN_MS + 1,
        value: 0.0,
    });
    assert!(matches!(
        encode_meter(&invalid),
        Err(MeterError::SampleOutsideWindow)
    ));
    assert!(matches!(
        classify_frame(&invalid),
        Err(MeterError::SampleOutsideWindow)
    ));

    let mut publication = IdlePublication::default();
    assert_eq!(publication.replace(&accepted_wire)?.len(), 2);
    let [retained] = publication.replace(&adverse_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(retained.provenance.as_ref(), &adverse.series[1].provenance);
    assert_eq!(retained.timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(retained.evidence, first[1].evidence);
    let previous = retained.clone();
    let mut invalid_first = invalid.clone();
    invalid_first.series.reverse();
    for rejected in [&invalid_first, &invalid] {
        assert!(matches!(
            publication.replace(rejected),
            Err(PublicationError::Meter(MeterError::SampleOutsideWindow))
        ));
        assert!(publication.current_rows().is_empty());
        assert_eq!(
            publication.committed_rows(),
            std::slice::from_ref(&previous)
        );
        let period = publication.committed_period().ok_or("missing period")?;
        assert_eq!(period.window, adverse.window);
        assert_eq!(period.watermark_ms, adverse.watermark_ms);
        assert_eq!(period.lag_bound_ms, adverse.lag_bound_ms);
    }
    let mut recovered = accepted;
    recovered.watermark_ms = adverse.watermark_ms + 1;
    recovered.series[0].provenance.source_evidence_id = "recovered-millis".to_owned();
    recovered.series[1].provenance.source_evidence_id = "recovered-seconds".to_owned();
    let recovered_wire = decode_meter(&encode_meter(&recovered)?)?;
    let recovery = classify_frame(&recovered_wire)?;
    assert_eq!(recovery.len(), first.len());
    let [millis, seconds] = publication.replace(&recovered_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(millis.evidence, first[0].evidence);
    assert_eq!(seconds.evidence, first[1].evidence);
    assert_eq!(millis.provenance.as_ref(), &recovered.series[0].provenance);
    assert_eq!(seconds.provenance.as_ref(), &recovered.series[1].provenance);
    for (row, original) in recovery.iter().zip(&first) {
        assert_eq!(row.evidence, original.evidence);
        assert_eq!(row.timestamp_unit, original.timestamp_unit);
    }
    assert_eq!(recovery[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(recovery[0].provenance, &recovered.series[0].provenance);
    assert_eq!(recovery[1].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(recovery[1].provenance, &recovered.series[1].provenance);
    Ok(())
}

#[test]
fn timestamp_and_metric_units_survive_public_roundtrip() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Seconds,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    frame.series[0].provenance.metric_unit = MetricUnit::Bytes;
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    assert_eq!(decoded, frame);
    let rows = classify_frame(&decoded)?;
    assert_eq!(rows[0].timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(rows[0].provenance.metric_unit, MetricUnit::Bytes);
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    Ok(())
}

proptest! {
    #[test]
    fn generated_sample_after_watermark_is_rejected(offset in 1i64..FIX_BUCKET_MS) {
        let timestamp_ms = FIX_START_MS + offset;
        let frame = MeterFrame {
            window: Window::new(FIX_START_MS, FIX_START_MS + FIX_BUCKET_MS - 1, FIX_BUCKET_MS)?,
            watermark_ms: timestamp_ms - 1,
            lag_bound_ms: FIX_BUCKET_MS,
            series: vec![SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: complete_provenance(),
                samples: vec![Sample { timestamp_ms, value: 0.0 }],
            }],
        };
        prop_assert!(matches!(
            classify_frame(&frame),
            Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == timestamp_ms
        ));
    }
}
