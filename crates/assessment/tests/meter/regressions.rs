use super::*;
use inventory_assessment::evidence::meter::{CBOR_VERSION, SampleOrigin};

#[path = "regressions/late_misaligned.rs"]
mod late_misaligned;
#[path = "regressions/provenance_order.rs"]
mod provenance_order;
#[path = "regressions/roundtrip.rs"]
mod roundtrip;

#[test]
fn cloudwatch_source_validation_is_narrow_and_checks_empty_series() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::{IdlePublication, PublicationError};
    let mut invalid_period = MeterFrame {
        window: Window::from_half_open(0, 7_000, 7_000)?,
        watermark_ms: 7_000,
        lag_bound_ms: 7_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "  cLoUdWaTcH :GetMetricData".to_owned(),
                ..complete_provenance()
            },
            samples: Vec::new(),
        }],
    };
    set_cloudwatch_metric_origin(&mut invalid_period);
    assert!(matches!(
        classify_frame(&invalid_period),
        Err(MeterError::BucketMs(7_000))
    ));
    assert!(matches!(
        encode_meter(&invalid_period),
        Err(MeterError::BucketMs(7_000))
    ));

    let mut arn_invalid_period = invalid_period.clone();
    arn_invalid_period.series[0].provenance.source_id =
        "arn:aws:CloudWatch:us-east-1:123456789012:metric:test".to_owned();
    assert!(matches!(
        encode_meter(&arn_invalid_period),
        Err(MeterError::BucketMs(7_000))
    ));

    let mut generic = invalid_period.clone();
    generic.series[0].provenance.source_id = "local:measurement".to_owned();
    generic.series[0].provenance.origin = SampleOrigin::Observed;
    generic.series[0].samples.push(Sample {
        timestamp_ms: 0,
        value: 0.0,
    });
    let decoded = decode_meter(&encode_meter(&generic)?)?;
    assert_eq!(decoded, generic);
    let rows = classify_frame(&decoded)?;
    let [row] = rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);

    let mut unaligned = MeterFrame {
        window: Window::from_half_open(1, 5_001, 5_000)?,
        watermark_ms: 5_001,
        lag_bound_ms: 5_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "  cLoUdWaTcH :GetMetricData".to_owned(),
                ..complete_provenance()
            },
            samples: Vec::new(),
        }],
    };
    set_cloudwatch_metric_origin(&mut unaligned);
    assert!(matches!(
        classify_frame(&unaligned),
        Err(MeterError::UnalignedStart(1))
    ));
    assert!(matches!(
        encode_meter(&unaligned),
        Err(MeterError::UnalignedStart(1))
    ));

    let cloudwatch_source_id = "  cLoUdWaTcH :GetMetricData";
    let mut generic_unaligned = unaligned.clone();
    generic_unaligned.series[0].provenance.source_id = "x".repeat(cloudwatch_source_id.len());
    generic_unaligned.series[0].provenance.origin = SampleOrigin::Observed;
    let mut unaligned_wire = encode_meter(&generic_unaligned)?;
    let mut decoder = minicbor::Decoder::new(&unaligned_wire);
    if decoder.array()? != Some(5) || decoder.u8()? != CBOR_VERSION || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.i64()?;
    decoder.i64()?;
    decoder.i64()?;
    decoder.i64()?;
    decoder.i64()?;
    if decoder.array()? != Some(1) || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.u8()?;
    if decoder.array()? != Some(0) || decoder.array()? != Some(7) {
        return Err(MeterError::Malformed.into());
    }
    let source = decoder.str()?;
    if source != generic_unaligned.series[0].provenance.source_id {
        return Err(MeterError::Malformed.into());
    }
    let source_end = decoder.position();
    let source_start = source_end - source.len();
    unaligned_wire[source_start..source_end].copy_from_slice(cloudwatch_source_id.as_bytes());
    assert!(matches!(
        decode_meter(&unaligned_wire),
        Err(MeterError::InvalidProvenance)
    ));
    let mut publication = IdlePublication::default();
    assert!(matches!(
        publication.replace_bytes(&unaligned_wire),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    Ok(())
}

#[test]
fn cloudwatch_sample_origin_controls_idle_trust() -> Result<(), Box<dyn Error>> {
    for origin in [SampleOrigin::Derived, SampleOrigin::Unknown] {
        let mut frame = local_period_frame(5_000)?;
        frame.series[0].provenance.source_id = "cloudwatch:GetMetricData".to_owned();
        frame.series[0].provenance.origin = origin;
        let wire = encode_meter(&frame)?;
        let decoded = decode_meter(&wire)?;
        for candidate in [&frame, &decoded] {
            let rows = classify_frame(candidate)?;
            let [row] = rows.as_slice() else {
                return Err(MeterError::Malformed.into());
            };
            assert_eq!(row.evidence.status, SeriesStatus::Unverified);
        }
        let mut publication = IdlePublication::default();
        assert!(publication.replace(&frame)?.is_empty());
        assert!(publication.current_rows().is_empty());
        assert!(publication.replace_bytes(&wire)?.is_empty());
        assert!(publication.current_rows().is_empty());
    }

    let mut observed = local_period_frame(5_000)?;
    observed.series[0].provenance.source_id = "cloudwatch:GetMetricData".to_owned();
    assert!(matches!(
        classify_frame(&observed),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&observed),
        Err(MeterError::InvalidProvenance)
    ));
    let observed_wire = wire_with_source(&observed, "cloudwatch:GetMetricData")?;
    assert!(matches!(
        decode_meter(&observed_wire),
        Err(MeterError::InvalidProvenance)
    ));
    let mut publication = IdlePublication::default();
    assert!(matches!(
        publication.replace(&observed),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    assert!(matches!(
        publication.replace_bytes(&observed_wire),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    Ok(())
}

#[test]
fn cloudwatch_alarm_history_is_rejected_without_losing_publication_history()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::{IdlePublication, PublicationError};

    let mut accepted = local_period_frame(5_000)?;
    accepted.series[0].provenance.source_id = "cloudwatch:GetMetricData".to_owned();
    set_cloudwatch_metric_origin(&mut accepted);
    let accepted_wire = encode_meter(&accepted)?;
    let mut unsupported = accepted.clone();
    unsupported.series[0].provenance.source_id = "cloudwatch:DescribeAlarmHistory".to_owned();
    assert!(matches!(
        classify_frame(&unsupported),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&unsupported),
        Err(MeterError::InvalidProvenance)
    ));

    let unsupported_source = unsupported.series[0].provenance.source_id.as_str();
    let mut wire_frame = unsupported.clone();
    wire_frame.series[0].provenance.source_id = "x".repeat(unsupported_source.len());
    wire_frame.series[0].provenance.origin = SampleOrigin::Unknown;
    let mut unsupported_wire = encode_meter(&wire_frame)?;
    let placeholder = wire_frame.series[0].provenance.source_id.as_bytes();
    let source_start = unsupported_wire
        .windows(placeholder.len())
        .position(|bytes| bytes == placeholder)
        .ok_or(MeterError::Malformed)?;
    unsupported_wire[source_start..source_start + placeholder.len()]
        .copy_from_slice(unsupported_source.as_bytes());
    assert!(matches!(
        decode_meter(&unsupported_wire),
        Err(MeterError::InvalidProvenance)
    ));

    let mut publication = IdlePublication::default();
    let prior = publication.replace_bytes(&accepted_wire)?.to_vec();
    assert_eq!(prior.len(), 1);
    assert!(matches!(
        publication.replace(&unsupported),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace(&accepted)?, prior.as_slice());
    assert!(matches!(
        publication.replace_bytes(&unsupported_wire),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace_bytes(&accepted_wire)?, prior.as_slice());
    Ok(())
}

#[test]
fn sliding_cloudwatch_alarm_publishes_exact_zero_window() -> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::IdlePublication;

    assert!(matches!(
        Window::from_cloudwatch(10_000, 30_000, 20),
        Err(MeterError::UnalignedStart(10_000))
    ));
    for (period_seconds, bucket_ms) in [(1, 1_000), (5, 5_000)] {
        let query = Window::from_cloudwatch(10_000, 30_000, period_seconds)?;
        assert_eq!(query.start_ms(), 10_000);
        assert_eq!(query.bucket_ms(), bucket_ms);
    }
    for period_seconds in [1, 5] {
        assert!(matches!(
            Window::from_cloudwatch(10_001, 30_000, period_seconds),
            Err(MeterError::UnalignedStart(10_001))
        ));
    }

    let frame = MeterFrame {
        window: Window::from_half_open(10_000, 30_000, 20_000)?,
        watermark_ms: 30_000,
        lag_bound_ms: 20_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "arn:aws:cloudwatch:us-east-1:123456789012:alarm:test".to_owned(),
                origin: SampleOrigin::Observed,
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: 10_000,
                value: 0.0,
            }],
        }],
    };
    let wire = encode_meter(&frame)?;
    let decoded = decode_meter(&wire)?;
    let expected = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 1,
        present_buckets: 1,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    for candidate in [&frame, &decoded] {
        assert_eq!(candidate.window.start_ms(), 10_000);
        assert_eq!(candidate.window.end_ms(), 29_999);
        assert_eq!(candidate.window.bucket_ms(), 20_000);
        assert_eq!(candidate.window.bucket_count(), 1);
        let rows = classify_frame(candidate)?;
        let [row] = rows.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(row.evidence, expected);
        assert_eq!(
            row.provenance.source_id,
            frame.series[0].provenance.source_id
        );
    }

    let mut direct = IdlePublication::default();
    let [direct_row] = direct.replace(&frame)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(direct_row.evidence, expected);
    let direct_period = direct.committed_period().ok_or("period missing")?;
    assert_eq!(direct_period.window.start_ms(), 10_000);
    assert_eq!(direct_period.window.end_ms(), 29_999);
    assert_eq!(direct_period.window.bucket_ms(), 20_000);

    let mut reader = IdlePublication::default();
    let [wire_row] = reader.replace_bytes(&wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(wire_row.evidence, expected);
    let wire_period = reader.committed_period().ok_or("period missing")?;
    assert_eq!(wire_period.window.start_ms(), 10_000);
    assert_eq!(wire_period.window.end_ms(), 29_999);
    assert_eq!(wire_period.window.bucket_ms(), 20_000);
    Ok(())
}

#[test]
fn closed_zero_windows_obey_lag_and_publish_only_complete_idle() -> Result<(), Box<dyn Error>> {
    for encoded in [false, true] {
        let mut single_bucket = MeterFrame {
            window: Window::from_half_open(0, 1_000, 1_000)?,
            watermark_ms: 1_000,
            lag_bound_ms: 0,
            series: vec![SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: complete_provenance(),
                samples: vec![Sample {
                    timestamp_ms: 0,
                    value: 0.0,
                }],
            }],
        };
        assert_eq!(
            (
                single_bucket.window.start_ms(),
                single_bucket.window.end_ms(),
                single_bucket.window.bucket_ms(),
                single_bucket.window.bucket_count(),
            ),
            (0, 999, 1_000, 1)
        );
        set_cloudwatch_metric_origin(&mut single_bucket);
        let single_wire = encode_meter(&single_bucket)?;
        let expected_single = SeriesEvidence {
            status: SeriesStatus::IdleZero,
            expected_buckets: 1,
            present_buckets: 1,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        };
        let mut publication = IdlePublication::default();
        let initial_rows = if encoded {
            publication.replace_bytes(&single_wire)?
        } else {
            publication.replace(&single_bucket)?
        };
        let [initial] = initial_rows else {
            return Err(MeterError::Malformed.into());
        };
        let initial_copy = initial.clone();
        assert_eq!(initial_copy.series_index, 0);
        assert_eq!(initial_copy.timestamp_unit, TimestampUnit::Millis);
        assert_eq!(initial_copy.evidence, expected_single);
        assert_eq!(
            initial_copy.provenance.as_ref(),
            &single_bucket.series[0].provenance
        );
        let period = publication.committed_period().ok_or("period missing")?;
        assert_eq!(period.window, single_bucket.window);
        assert_eq!(period.watermark_ms, 1_000);
        assert_eq!(period.lag_bound_ms, 0);
        assert_eq!(
            publication.current_rows(),
            std::slice::from_ref(&initial_copy)
        );

        let replayed_rows = if encoded {
            publication.replace_bytes(&single_wire)?
        } else {
            publication.replace(&single_bucket)?
        };
        let [replayed] = replayed_rows else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(replayed, &initial_copy);
        assert_eq!(
            publication.current_rows(),
            std::slice::from_ref(&initial_copy)
        );

        let delayed = MeterFrame {
            watermark_ms: 1_001,
            ..single_bucket.clone()
        };
        let delayed_rows = classify_frame(&delayed)?;
        let [classified_delayed] = delayed_rows.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(
            classified_delayed.evidence,
            SeriesEvidence {
                status: SeriesStatus::Delayed,
                expected_buckets: 1,
                present_buckets: 1,
                missing_buckets: 0,
                deduped_duplicates: 0,
                conflicting_buckets: 0,
            }
        );
        let delayed_wire = encode_meter(&delayed)?;
        let rows = if encoded {
            publication.replace_bytes(&delayed_wire)?
        } else {
            publication.replace(&delayed)?
        };
        assert!(rows.is_empty());
        assert!(publication.current_rows().is_empty());
        assert!(publication.committed_rows().is_empty());
        let resolved_period = publication.committed_period().ok_or("period missing")?;
        assert_eq!(resolved_period.window, delayed.window);
        assert_eq!(resolved_period.watermark_ms, 1_001);
        assert_eq!(resolved_period.lag_bound_ms, 0);

        let mut multi_bucket = MeterFrame {
            window: Window::from_half_open(0, 2_000, 1_000)?,
            watermark_ms: 2_000,
            lag_bound_ms: 0,
            series: vec![SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: complete_provenance(),
                samples: vec![
                    Sample {
                        timestamp_ms: 0,
                        value: 0.0,
                    },
                    Sample {
                        timestamp_ms: 1_000,
                        value: 0.0,
                    },
                ],
            }],
        };
        set_cloudwatch_metric_origin(&mut multi_bucket);
        let multi_wire = encode_meter(&multi_bucket)?;
        let expected_multi = SeriesEvidence {
            status: SeriesStatus::IdleZero,
            expected_buckets: 2,
            present_buckets: 2,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        };
        let mut multi_publication = IdlePublication::default();
        let multi_rows = if encoded {
            multi_publication.replace_bytes(&multi_wire)?
        } else {
            multi_publication.replace(&multi_bucket)?
        };
        let [multi] = multi_rows else {
            return Err(MeterError::Malformed.into());
        };
        let multi_copy = multi.clone();
        assert_eq!(multi_copy.series_index, 0);
        assert_eq!(multi_copy.timestamp_unit, TimestampUnit::Millis);
        assert_eq!(
            (
                multi_bucket.window.start_ms(),
                multi_bucket.window.end_ms(),
                multi_bucket.window.bucket_ms(),
                multi_bucket.window.bucket_count(),
            ),
            (0, 1_999, 1_000, 2)
        );
        assert_eq!(multi_copy.evidence, expected_multi);
        assert_eq!(
            multi_copy.provenance.as_ref(),
            &multi_bucket.series[0].provenance
        );
        assert_eq!(
            multi_publication
                .committed_period()
                .ok_or("period missing")?
                .window,
            multi_bucket.window
        );
        let multi_replay = if encoded {
            multi_publication.replace_bytes(&multi_wire)?
        } else {
            multi_publication.replace(&multi_bucket)?
        };
        assert_eq!(multi_replay, std::slice::from_ref(&multi_copy));

        let partial = MeterFrame {
            watermark_ms: 2_000,
            lag_bound_ms: 2_000,
            series: vec![SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: multi_bucket.series[0].provenance.clone(),
                samples: vec![Sample {
                    timestamp_ms: 0,
                    value: 0.0,
                }],
            }],
            ..multi_bucket.clone()
        };
        let partial_classification = classify_frame(&partial)?;
        let [classified_partial] = partial_classification.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(
            classified_partial.evidence,
            SeriesEvidence {
                status: SeriesStatus::Partial,
                expected_buckets: 2,
                present_buckets: 1,
                missing_buckets: 1,
                deduped_duplicates: 0,
                conflicting_buckets: 0,
            }
        );
        let partial_wire = encode_meter(&partial)?;
        let mut partial_publication = IdlePublication::default();
        let next_rows = if encoded {
            partial_publication.replace_bytes(&partial_wire)?
        } else {
            partial_publication.replace(&partial)?
        };
        assert!(next_rows.is_empty());
        assert!(partial_publication.current_rows().is_empty());
        assert!(partial_publication.committed_rows().is_empty());
        let next_period = partial_publication
            .committed_period()
            .ok_or("period missing")?;
        assert_eq!(next_period.window, partial.window);
        assert_eq!(next_period.watermark_ms, 2_000);
        assert_eq!(next_period.lag_bound_ms, 2_000);
    }
    Ok(())
}

#[test]
fn cloudwatch_metric_start_uses_age_dependent_provider_rounding() -> Result<(), Box<dyn Error>> {
    const HOUR_MS: i64 = 3_600_000;
    const DAY_MS: i64 = 86_400_000;
    let cases = [
        (2 * HOUR_MS, 1_000, 10_001, 10_000),
        (2 * HOUR_MS, 5_000, 10_001, 10_000),
        (3 * HOUR_MS, 60_000, 120_001, 120_000),
        (4 * HOUR_MS, 60_000, 120_001, 120_000),
        (14 * DAY_MS, 60_000, 120_001, 120_000),
        (15 * DAY_MS, 300_000, 300_001, 300_000),
        (20 * DAY_MS, 300_000, 300_001, 300_000),
        (62 * DAY_MS, 300_000, 300_001, 300_000),
        (63 * DAY_MS, HOUR_MS, 3_600_001, 3_600_000),
    ];

    for (age_ms, bucket_ms, requested_start_ms, effective_start_ms) in cases {
        let requested_at_ms = requested_start_ms + age_ms;
        let frame_for = |start_ms: i64, samples: Vec<Sample>| -> Result<MeterFrame, MeterError> {
            let end_exclusive_ms = start_ms + bucket_ms;
            Ok(MeterFrame {
                window: Window::from_half_open(start_ms, end_exclusive_ms, bucket_ms)?,
                watermark_ms: end_exclusive_ms,
                lag_bound_ms: 0,
                series: vec![SeriesWire {
                    unit: TimestampUnit::Millis,
                    provenance: SeriesProvenance {
                        source_id: "cloudwatch:GetMetricData".to_owned(),
                        origin: SampleOrigin::CloudWatchMetric {
                            requested_start_ms,
                            requested_at_ms,
                        },
                        ..complete_provenance()
                    },
                    samples,
                }],
            })
        };
        let accepted = frame_for(
            effective_start_ms,
            vec![Sample {
                timestamp_ms: effective_start_ms,
                value: 0.0,
            }],
        )?;
        let accepted_wire = encode_meter(&accepted)?;
        let mut publication = IdlePublication::default();
        let prior = publication.replace(&accepted)?.to_vec();
        let [row] = prior.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
        assert_eq!(publication.replace_bytes(&accepted_wire)?, prior.as_slice());

        let rejected_start_ms = effective_start_ms + bucket_ms;
        let rejected = frame_for(rejected_start_ms, Vec::new())?;
        assert!(matches!(
            classify_frame(&rejected),
            Err(MeterError::UnalignedStart(start)) if start == rejected_start_ms
        ));
        assert!(matches!(
            publication.replace(&rejected),
            Err(PublicationError::Meter(MeterError::UnalignedStart(start))) if start == rejected_start_ms
        ));
        assert!(publication.current_rows().is_empty());
        assert_eq!(publication.committed_rows(), prior.as_slice());

        let mut rejected_wire = encode_meter(&frame_for(effective_start_ms, Vec::new())?)?;
        let mut decoder = minicbor::Decoder::new(&rejected_wire);
        if decoder.array()? != Some(5)
            || decoder.u8()? != CBOR_VERSION
            || decoder.array()? != Some(3)
        {
            return Err(MeterError::Malformed.into());
        }
        let start_offset = decoder.position();
        decoder.i64()?;
        let start_end = decoder.position();
        let end_offset = decoder.position();
        decoder.i64()?;
        let end_end = decoder.position();
        minicbor::Encoder::new(&mut rejected_wire[start_offset..start_end])
            .i64(rejected_start_ms)?;
        minicbor::Encoder::new(&mut rejected_wire[end_offset..end_end])
            .i64(rejected_start_ms + bucket_ms - 1)?;
        assert!(matches!(
            decode_meter(&rejected_wire),
            Err(MeterError::UnalignedStart(start)) if start == rejected_start_ms
        ));
        assert!(matches!(
            publication.replace_bytes(&rejected_wire),
            Err(PublicationError::Meter(MeterError::UnalignedStart(start))) if start == rejected_start_ms
        ));
        assert!(publication.current_rows().is_empty());
        assert_eq!(publication.committed_rows(), prior.as_slice());
        assert_eq!(publication.replace(&accepted)?, prior.as_slice());
    }
    Ok(())
}

#[test]
fn monitoring_alarm_cannot_publish_idle_with_an_invalid_period() -> Result<(), Box<dyn Error>> {
    for period in [1_000, 5_000, 7_000] {
        assert_alarm_rejected(period)?;
    }
    for provider in ["monitoring", "cloudwatch"] {
        for period in [10_000, 20_000, 30_000, 60_000, 120_000] {
            let mut alarm = local_period_frame(period)?;
            alarm.series[0].provenance.source_id =
                format!("arn:aws:{provider}:us-east-1:123456789012:alarm:test");
            alarm.series[0].provenance.origin = SampleOrigin::Observed;
            assert_period_published(&alarm, period)?;
        }
        for period in [1_000, 5_000] {
            let mut query = local_period_frame(period)?;
            query.series[0].provenance.source_id =
                format!("arn:aws:{provider}:us-east-1:123456789012:metric:test");
            set_cloudwatch_metric_origin(&mut query);
            assert_period_published(&query, period)?;
        }
    }
    Ok(())
}

fn assert_period_published(frame: &MeterFrame, period: i64) -> Result<(), Box<dyn Error>> {
    let wire = encode_meter(frame)?;
    let mut publication = IdlePublication::default();
    let rows = publication.replace(frame)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(rows[0].provenance.as_ref(), &frame.series[0].provenance);
    let mut reader = IdlePublication::default();
    assert_eq!(reader.replace_bytes(&wire)?, rows);
    for result in [publication.committed_period(), reader.committed_period()] {
        assert_eq!(result.ok_or("period missing")?.window.bucket_ms(), period);
    }
    Ok(())
}

fn set_cloudwatch_metric_origin(frame: &mut MeterFrame) {
    let requested_start_ms = frame.window.start_ms();
    let requested_at_ms = requested_start_ms + 3_600_000;
    for series in &mut frame.series {
        series.provenance.origin = SampleOrigin::CloudWatchMetric {
            requested_start_ms,
            requested_at_ms,
        };
    }
}

fn local_period_frame(period: i64) -> Result<MeterFrame, Box<dyn Error>> {
    Ok(MeterFrame {
        window: Window::from_half_open(0, period, period)?,
        watermark_ms: period,
        lag_bound_ms: period,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "arn:aws:localmeter:us-east-1:123456789012:alarm:test".to_owned(),
                origin: SampleOrigin::Observed,
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: 0,
                value: 0.0,
            }],
        }],
    })
}

fn assert_alarm_rejected(period: i64) -> Result<(), Box<dyn Error>> {
    let mut alarm = local_period_frame(period)?;
    let valid = encode_meter(&alarm)?;
    let mut wire = valid.clone();
    let start = wire
        .windows(10)
        .position(|bytes| bytes == b"localmeter")
        .ok_or("source missing")?;
    wire[start..start + 10].copy_from_slice(b"monitoring");
    alarm.series[0].provenance.source_id =
        "arn:aws:monitoring:us-east-1:123456789012:alarm:test".to_owned();
    let mut publication = IdlePublication::default();
    let prior = publication.replace_bytes(&valid)?.to_vec();
    assert_eq!(prior.len(), 1);
    assert!(matches!(
        publication.replace(&alarm),
        Err(PublicationError::Meter(MeterError::BucketMs(value))) if value == period
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior);
    assert_eq!(publication.replace_bytes(&valid)?, prior);
    assert!(matches!(
        publication.replace_bytes(&wire),
        Err(PublicationError::Meter(MeterError::BucketMs(value))) if value == period
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior);
    assert_eq!(publication.replace_bytes(&valid)?, prior);
    Ok(())
}

fn wire_with_source(frame: &MeterFrame, source: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let placeholder = "x".repeat(source.len());
    let mut wire_frame = frame.clone();
    wire_frame.series[0]
        .provenance
        .source_id
        .clone_from(&placeholder);
    let mut wire = encode_meter(&wire_frame)?;
    let source_start = wire
        .windows(placeholder.len())
        .position(|bytes| bytes == placeholder.as_bytes())
        .ok_or(MeterError::Malformed)?;
    wire[source_start..source_start + placeholder.len()].copy_from_slice(source.as_bytes());
    Ok(wire)
}

fn assert_invalid_source_recovers(source: &str, period: i64) -> Result<(), Box<dyn Error>> {
    use inventory_assessment::evidence::meter::publication::{IdlePublication, PublicationError};

    let accepted = local_period_frame(period)?;
    let accepted_wire = encode_meter(&accepted)?;
    let mut publication = IdlePublication::default();
    let prior = publication.replace(&accepted)?.to_vec();
    assert_eq!(prior.len(), 1);
    assert_eq!(prior[0].evidence.status, SeriesStatus::IdleZero);

    let mut invalid = accepted.clone();
    invalid.series[0].provenance.source_id = source.to_owned();
    assert!(matches!(
        classify_frame(&invalid),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&invalid),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        publication.replace(&invalid),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace(&accepted)?, prior.as_slice());

    let invalid_wire = wire_with_source(&accepted, source)?;
    assert!(matches!(
        decode_meter(&invalid_wire),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        publication.replace_bytes(&invalid_wire),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace_bytes(&accepted_wire)?, prior.as_slice());
    Ok(())
}

#[test]
fn monitoring_endpoint_operations_are_validated_without_restricting_generic_sources()
-> Result<(), Box<dyn Error>> {
    for operation in ["GetMetricData", "GetMetricStatistics"] {
        let mut metric = local_period_frame(5_000)?;
        metric.series[0].provenance.source_id = format!("monitoring:{operation}");
        set_cloudwatch_metric_origin(&mut metric);
        assert_period_published(&metric, 5_000)?;
    }

    assert_invalid_source_recovers("monitoring:DescribeAlarmHistory", 5_000)?;

    let mut twenty_second_statistics = local_period_frame(20_000)?;
    twenty_second_statistics.series[0].provenance.source_id =
        "monitoring:GetMetricStatistics".to_owned();
    twenty_second_statistics.series[0].provenance.origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: 0,
        requested_at_ms: 2 * 3_600_000,
    };
    assert_period_published(&twenty_second_statistics, 20_000)?;

    let mut generic = local_period_frame(5_000)?;
    generic.series[0].provenance.source_id = "custom:DescribeAlarmHistory".to_owned();
    generic.series[0].provenance.origin = SampleOrigin::Observed;
    assert_period_published(&generic, 5_000)?;
    Ok(())
}

#[test]
fn cloudwatch_metric_partial_window_cannot_publish_idle() -> Result<(), Box<dyn Error>> {
    let mut complete = MeterFrame {
        window: Window::from_half_open(FIX_START_MS, FIX_START_MS + 10_000, 10_000)?,
        watermark_ms: FIX_START_MS + 10_000,
        lag_bound_ms: 10_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "monitoring:GetMetricData".to_owned(),
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            }],
        }],
    };
    set_cloudwatch_metric_origin(&mut complete);
    let accepted_wire = encode_meter(&complete)?;
    assert_period_published(&complete, 10_000)?;

    let mut partial = complete.clone();
    partial.window = Window::from_half_open(FIX_START_MS, FIX_START_MS + 7_000, 10_000)?;
    partial.watermark_ms = complete.watermark_ms + 1;
    partial.lag_bound_ms = 10_001;
    set_cloudwatch_metric_origin(&mut partial);
    let partial_rows = classify_frame(&partial)?;
    let [partial_row] = partial_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(
        partial_row.evidence,
        SeriesEvidence {
            status: SeriesStatus::Partial,
            expected_buckets: 1,
            present_buckets: 1,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        }
    );
    let partial_wire = encode_meter(&partial)?;
    assert_eq!(decode_meter(&partial_wire)?, partial);

    let mut direct = IdlePublication::default();
    assert_eq!(direct.replace(&complete)?.len(), 1);
    assert!(direct.replace(&partial)?.is_empty());
    assert!(direct.current_rows().is_empty());
    assert!(direct.committed_rows().is_empty());

    let mut reader = IdlePublication::default();
    assert_eq!(reader.replace_bytes(&accepted_wire)?.len(), 1);
    assert!(reader.replace_bytes(&partial_wire)?.is_empty());
    assert!(reader.current_rows().is_empty());
    assert!(reader.committed_rows().is_empty());
    Ok(())
}

#[test]
fn malformed_cloudwatch_arns_reject_and_publication_recovers() -> Result<(), Box<dyn Error>> {
    for provider in ["cloudwatch", "monitoring"] {
        for (kind, period) in [("alarm", 10_000), ("metric", 5_000)] {
            for source in [
                format!("arn::{provider}:us-east-1:123456789012:{kind}:test"),
                format!("arn:{provider}:us-east-1:123456789012:{kind}:test"),
                format!("arn:aws::{provider}:us-east-1:123456789012:{kind}:test"),
                format!("arn:aws:us-east-1:123456789012:{kind}:test"),
                format!("arn:aws:{provider}::123456789012:{kind}:test"),
                format!("arn:aws:{provider}:123456789012:{kind}:test"),
                format!("arn:aws:{provider}:us-east-1::{kind}:test"),
                format!("arn:aws:{provider}:us-east-1:{kind}:test"),
                format!("arn:aws:{provider}:us-east-1:123456789012::{kind}:test"),
                format!("arn:aws:{provider}:us-east-1:123456789012:{kind}"),
                format!("arn:aws:{provider}:us-east-1:123456789012:{kind}:"),
            ] {
                assert_invalid_source_recovers(&source, period)?;
            }
        }
    }
    Ok(())
}

#[test]
fn cloudwatch_arn_resource_names_may_contain_colons() -> Result<(), Box<dyn Error>> {
    for provider in ["cloudwatch", "monitoring"] {
        let mut alarm = local_period_frame(10_000)?;
        alarm.series[0].provenance.source_id =
            format!("arn:aws:{provider}:us-east-1:123456789012:alarm:prod:critical");
        alarm.series[0].provenance.origin = SampleOrigin::Observed;
        assert_period_published(&alarm, 10_000)?;

        let mut metric = local_period_frame(5_000)?;
        metric.series[0].provenance.source_id =
            format!("arn:aws:{provider}:us-east-1:123456789012:metric:namespace:metric");
        set_cloudwatch_metric_origin(&mut metric);
        assert_period_published(&metric, 5_000)?;
    }
    Ok(())
}

#[test]
fn cloudwatch_arn_wire_admission_rejects_invalid_period_with_empty_samples()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let accepted_wire = encode_meter(&accepted)?;
    let mut publication = IdlePublication::default();
    let prior = publication.replace_bytes(&accepted_wire)?.to_vec();
    assert_eq!(prior.len(), 1);

    let mut invalid_wire_frame = MeterFrame {
        window: Window::from_half_open(0, 7_000, 10_000)?,
        watermark_ms: 7_000,
        lag_bound_ms: 7_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "arn:aws:CloudWatch:us-east-1:123456789012:metric:test".to_owned(),
                ..complete_provenance()
            },
            samples: Vec::new(),
        }],
    };
    set_cloudwatch_metric_origin(&mut invalid_wire_frame);
    let mut invalid_wire = encode_meter(&invalid_wire_frame)?;
    let mut decoder = minicbor::Decoder::new(&invalid_wire);
    if decoder.array()? != Some(5) || decoder.u8()? != CBOR_VERSION || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.i64()?;
    decoder.i64()?;
    let bucket_offset = decoder.position();
    if decoder.i64()? != 10_000 {
        return Err(MeterError::Malformed.into());
    }
    let bucket_end = decoder.position();
    minicbor::Encoder::new(&mut invalid_wire[bucket_offset..bucket_end]).i64(7_000)?;

    assert!(matches!(
        decode_meter(&invalid_wire),
        Err(MeterError::BucketMs(7_000))
    ));
    assert!(matches!(
        publication.replace_bytes(&invalid_wire),
        Err(PublicationError::Meter(MeterError::BucketMs(7_000)))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace_bytes(&accepted_wire)?, prior.as_slice());
    Ok(())
}

#[test]
fn changed_equal_watermark_conflict_clears_current_and_preserves_history()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let mut changed = accepted.clone();
    changed.series[0].provenance.source_evidence_id = "changed-evidence".to_owned();
    let mut publication = IdlePublication::default();
    let prior = publication.replace(&accepted)?.to_vec();
    assert_eq!(prior.len(), 1);
    assert!(matches!(
        publication.replace_bytes(&encode_meter(&changed)?),
        Err(PublicationError::WatermarkConflict {
            watermark_ms: FIX_WATERMARK_MS
        })
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    assert_eq!(publication.replace(&accepted)?, prior.as_slice());

    changed.watermark_ms = FIX_WATERMARK_MS + 1;
    let [recovered] = publication.replace(&changed)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(recovered.provenance.source_evidence_id, "changed-evidence");
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}

#[test]
fn publication_recovers_after_future_sample_rejection_and_window_closure()
-> Result<(), Box<dyn Error>> {
    let closed_watermark = FIX_START_MS + FIX_BUCKET_MS;
    let future_window = Window::new(
        closed_watermark,
        closed_watermark + FIX_BUCKET_MS - 1,
        FIX_BUCKET_MS,
    )?;
    let future_timestamp = closed_watermark + 1;
    let accepted = MeterFrame {
        window: Window::new(FIX_START_MS, closed_watermark - 1, FIX_BUCKET_MS)?,
        watermark_ms: closed_watermark,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            }],
        }],
    };
    let mut future = MeterFrame {
        window: future_window.clone(),
        watermark_ms: closed_watermark,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: future_timestamp,
                value: 0.0,
            }],
        }],
    };
    set_cloudwatch_metric_origin(&mut future);
    let accepted_wire = decode_meter(&encode_meter(&accepted)?)?;
    let mut publication = IdlePublication::default();
    let [success] = publication.replace(&accepted_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(success.evidence.status, SeriesStatus::IdleZero);

    let adverse_wire = encode_meter(&future);
    assert!(matches!(
        adverse_wire,
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == future_timestamp
    ));
    assert!(matches!(
        publication.replace(&future),
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == future_timestamp
    ));
    assert!(publication.current_rows().is_empty());
    let [committed] = publication.committed_rows() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(committed.evidence.status, SeriesStatus::IdleZero);

    let recovered = MeterFrame {
        watermark_ms: future_window.end_ms() + 1,
        ..future.clone()
    };
    let recovered_wire = decode_meter(&encode_meter(&recovered)?)?;
    let classified_rows = classify_frame(&recovered_wire)?;
    let [classified] = classified_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(classified.evidence.status, SeriesStatus::IdleZero);
    let [published] = publication.replace(&recovered_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(published.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(
        published.provenance.as_ref(),
        &recovered_wire.series[0].provenance
    );
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}

#[test]
fn public_frame_sequence_retains_success_missing_and_recovery() -> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let accepted_wire = decode_meter(&encode_meter(&accepted)?)?;
    let first = classify_frame(&accepted_wire)?;
    let [success] = first.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(success.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(success.evidence.present_buckets, 4);
    assert_eq!(success.evidence.missing_buckets, 0);

    let mut publication = IdlePublication::default();
    let [published] = publication.replace(&accepted_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(published.evidence, success.evidence);

    let mut adverse = accepted.clone();
    adverse.series[0].samples.remove(1);
    adverse.series[0].provenance.source_evidence_id = "missing-period".to_owned();
    adverse.watermark_ms = FIX_WATERMARK_MS + 1;
    adverse.lag_bound_ms = FIX_LAG_MS + 1;
    let adverse_wire = decode_meter(&encode_meter(&adverse)?)?;
    let adverse_rows = classify_frame(&adverse_wire)?;
    let [missing] = adverse_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(missing.evidence.status, SeriesStatus::Partial);
    assert_eq!(missing.evidence.missing_buckets, 1);
    assert_ne!(missing.evidence.status, SeriesStatus::IdleZero);

    let mut recovered = accepted;
    recovered.watermark_ms = FIX_WATERMARK_MS + 2;
    recovered.series[0].provenance.source_evidence_id = "recovered-idle".to_owned();
    let recovered_wire = decode_meter(&encode_meter(&recovered)?)?;
    let recovery = classify_frame(&recovered_wire)?;
    let [idle] = recovery.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(idle.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(idle.provenance.source_evidence_id, "recovered-idle");
    Ok(())
}

#[test]
fn series_and_point_count_limits_are_enforced() -> Result<(), Box<dyn Error>> {
    let too_many_series = fixture_frame(
        (0..65)
            .map(|_| SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: complete_provenance(),
                samples: Vec::new(),
            })
            .collect(),
    )?;
    assert!(matches!(
        classify_frame(&too_many_series),
        Err(MeterError::SeriesCount(65))
    ));
    assert!(matches!(
        encode_meter(&too_many_series),
        Err(MeterError::SeriesCount(65))
    ));

    let many_points = (0..513u32)
        .map(|index| Sample {
            timestamp_ms: FIX_START_MS + (i64::from(index) % 4) * FIX_BUCKET_MS,
            value: f64::from(index),
        })
        .collect::<Vec<_>>();
    assert!(matches!(
        classify_samples(&many_points),
        Err(MeterError::PointCount(513))
    ));
    let too_many_points = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: many_points,
    }])?;
    assert!(matches!(
        encode_meter(&too_many_points),
        Err(MeterError::PointCount(513))
    ));
    Ok(())
}

#[test]
fn extreme_timestamp_classification_stays_bounded() -> Result<(), Box<dyn Error>> {
    let start = -TS_ABS_MAX_MS;
    let end = start + 604_800_000;
    let window = Window::new(start, end, 86_400_000)?;
    assert_eq!(window.bucket_count(), 8);
    let samples = [
        Sample {
            timestamp_ms: start,
            value: 1.0,
        },
        Sample {
            timestamp_ms: start + 3 * 86_400_000,
            value: 2.0,
        },
        Sample {
            timestamp_ms: end,
            value: 3.0,
        },
    ];
    let evidence = classify_series(&window, &samples, end, 86_400_000)?;
    assert_eq!((evidence.present_buckets, evidence.missing_buckets), (3, 5));
    assert!(matches!(
        classify_series(
            &window,
            &[Sample {
                timestamp_ms: i64::MAX,
                value: 1.0
            }],
            end,
            86_400_000,
        ),
        Err(MeterError::TimestampRange(i64::MAX))
    ));
    assert!(matches!(
        classify_series(
            &window,
            &[Sample {
                timestamp_ms: i64::MIN,
                value: 1.0
            }],
            end,
            86_400_000,
        ),
        Err(MeterError::TimestampOverflow)
    ));
    assert_eq!(bucket_index(start - 1, start, 86_400_000, 8), -1);
    Ok(())
}

#[test]
fn status_matrix_keeps_missing_and_delayed_distinct() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let status = |next_frame: &MeterFrame| -> Result<SeriesStatus, MeterError> {
        let rows = classify_frame(next_frame)?;
        let [row] = rows.as_slice() else {
            return Err(MeterError::Malformed);
        };
        Ok(row.evidence.status)
    };
    assert_eq!(status(&frame)?, SeriesStatus::IdleZero);
    frame.series[0].samples[1].value = 2.0;
    assert_eq!(status(&frame)?, SeriesStatus::Active);
    frame.series[0].samples.clear();
    assert_eq!(status(&frame)?, SeriesStatus::Missing);
    frame.series[0].samples = zero_samples()[..2].to_vec();
    frame.watermark_ms = FIX_START_MS + 2 * FIX_BUCKET_MS;
    assert_eq!(status(&frame)?, SeriesStatus::Partial);
    frame.series[0].samples = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 0.0,
    }];
    frame.watermark_ms = FIX_WATERMARK_MS;
    assert_eq!(status(&frame)?, SeriesStatus::Delayed);
    Ok(())
}

#[test]
fn missing_period_replaces_publication_and_later_idle_recovers() -> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let mut missing = zero_samples();
    missing.retain(|sample| sample.timestamp_ms != FIX_START_MS + FIX_BUCKET_MS);
    let adverse = MeterFrame {
        watermark_ms: FIX_WATERMARK_MS + 1,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_evidence_id: "missing-period".to_owned(),
                ..complete_provenance()
            },
            samples: missing,
        }],
        ..accepted.clone()
    };
    let recovered = MeterFrame {
        watermark_ms: FIX_WATERMARK_MS + 2,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_evidence_id: "recovered-idle".to_owned(),
                ..complete_provenance()
            },
            samples: zero_samples(),
        }],
        ..accepted.clone()
    };
    let expected = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 4,
        present_buckets: 4,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    let mut publication = IdlePublication::default();
    let [prior] = publication.replace(&accepted)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(prior.evidence, expected);
    let adverse_rows = publication.replace(&adverse)?;
    assert!(adverse_rows.is_empty());
    assert!(publication.current_rows().is_empty());
    assert!(publication.committed_rows().is_empty());
    let [row] = publication.replace(&recovered)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence, expected);
    assert_eq!(row.provenance.source_evidence_id, "recovered-idle");
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}

#[test]
fn future_sample_rejection_recovers_only_after_its_window_closes() -> Result<(), Box<dyn Error>> {
    let accepted = MeterFrame {
        window: Window::new(
            FIX_START_MS,
            FIX_START_MS + FIX_BUCKET_MS - 1,
            FIX_BUCKET_MS,
        )?,
        watermark_ms: FIX_START_MS + FIX_BUCKET_MS,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_evidence_id: "accepted-idle".to_owned(),
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            }],
        }],
    };
    let future_start = accepted.watermark_ms;
    let future_window = Window::new(
        future_start,
        future_start + FIX_BUCKET_MS - 1,
        FIX_BUCKET_MS,
    )?;
    let future_sample = future_start + 1;
    let mut future = MeterFrame {
        window: future_window.clone(),
        watermark_ms: future_start,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: future_sample,
                value: 0.0,
            }],
        }],
    };
    set_cloudwatch_metric_origin(&mut future);
    assert!(matches!(
        classify_frame(&future),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == future_sample
    ));

    let mut publication = IdlePublication::default();
    {
        let [row] = publication.replace(&accepted)? else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    }
    assert!(matches!(
        publication.replace(&future),
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == future_sample
    ));
    assert!(publication.current_rows().is_empty());
    let [committed] = publication.committed_rows() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(committed.provenance.source_evidence_id, "accepted-idle");

    let recovered = MeterFrame {
        watermark_ms: future_window.end_ms() + 1,
        ..future.clone()
    };
    let decoded = decode_meter(&encode_meter(&recovered)?)?;
    let rows = classify_frame(&decoded)?;
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    let [row] = publication.replace(&decoded)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(row.provenance.as_ref(), &decoded.series[0].provenance);
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}

#[test]
fn unknown_scope_and_partial_source_never_become_idle() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    frame.series[0].provenance.completeness = SourceCompleteness::Partial {
        explanation: "provider reported a partial response".to_owned(),
        evidence_id: "response-1".to_owned(),
    };
    let partial_provenance = frame.series[0].provenance.clone();
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    let partial_rows = classify_frame(&decoded)?;
    let [partial] = partial_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(partial.evidence.status, SeriesStatus::Unverified);
    assert_eq!(partial.provenance, &partial_provenance);

    frame.series[0].provenance = complete_provenance();
    frame.series[0].provenance.scope = ResourceScope::Unknown {
        explanation: "resource identity was not returned".to_owned(),
        evidence_id: "inventory-2".to_owned(),
    };
    let unknown_rows = classify_frame(&frame)?;
    let [unknown] = unknown_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(unknown.evidence.status, SeriesStatus::Unverified);
    assert_eq!(unknown.evidence.present_buckets, 4);
    assert_eq!(unknown.provenance, &frame.series[0].provenance);

    frame.series[0].provenance = complete_provenance();
    frame.series[0].provenance.eligibility = ResourceEligibility::Default;
    let default_rows = classify_frame(&frame)?;
    assert_eq!(default_rows[0].evidence.status, SeriesStatus::Unverified);

    frame.series[0].provenance.eligibility = ResourceEligibility::Ineligible {
        explanation: "resource excluded by policy".to_owned(),
        evidence_id: "policy-1".to_owned(),
    };
    let ineligible_rows = classify_frame(&frame)?;
    assert_eq!(ineligible_rows[0].evidence.status, SeriesStatus::Unverified);
    assert_eq!(ineligible_rows[0].provenance, &frame.series[0].provenance);
    Ok(())
}

#[test]
fn maximum_inclusive_window_end_cannot_be_closed_with_bounded_watermark()
-> Result<(), Box<dyn Error>> {
    assert!(matches!(
        Window::new(TS_ABS_MAX_MS, TS_ABS_MAX_MS, 1_000),
        Err(MeterError::TimestampRange(TS_ABS_MAX_MS))
    ));
    let end = TS_ABS_MAX_MS - 1;
    let frame = MeterFrame {
        window: Window::new(end, end, 1_000)?,
        watermark_ms: end,
        lag_bound_ms: 1,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: generic_provenance(),
            samples: vec![Sample {
                timestamp_ms: end,
                value: 0.0,
            }],
        }],
    };
    let rows = classify_frame(&frame)?;
    assert_eq!(rows[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(rows[0].evidence.present_buckets, 1);
    assert_eq!(rows[0].evidence.missing_buckets, 0);
    let mut publication = IdlePublication::default();
    assert!(publication.replace(&frame)?.is_empty());
    assert!(publication.current_rows().is_empty());
    assert!(publication.committed_rows().is_empty());
    let closed = MeterFrame {
        watermark_ms: TS_ABS_MAX_MS,
        ..frame.clone()
    };
    let [idle] = publication.replace(&closed)? else {
        return Err("last representable watermark did not close the window".into());
    };
    assert_eq!(idle.evidence.status, SeriesStatus::IdleZero);
    Ok(())
}

#[test]
fn watermark_future_sample_is_rejected_then_recovers_after_window_closure()
-> Result<(), Box<dyn Error>> {
    let closed_watermark = FIX_START_MS + FIX_BUCKET_MS;
    let future_window = Window::new(
        closed_watermark,
        closed_watermark + FIX_BUCKET_MS - 1,
        FIX_BUCKET_MS,
    )?;
    let future_sample_ms = closed_watermark + 1;
    let accepted = MeterFrame {
        window: Window::new(FIX_START_MS, closed_watermark - 1, FIX_BUCKET_MS)?,
        watermark_ms: closed_watermark,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_evidence_id: "accepted-idle".to_owned(),
                ..complete_provenance()
            },
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            }],
        }],
    };
    let mut future = MeterFrame {
        window: future_window.clone(),
        watermark_ms: closed_watermark,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: future_sample_ms,
                value: 0.0,
            }],
        }],
    };
    set_cloudwatch_metric_origin(&mut future);
    assert!(matches!(
        classify_frame(&future),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == future_sample_ms
    ));
    assert!(matches!(
        encode_meter(&future),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == future_sample_ms
    ));

    let mut publication = IdlePublication::default();
    let [prior] = publication.replace(&accepted)? else {
        return Err(MeterError::Malformed.into());
    };
    let prior_copy = prior.clone();
    assert!(matches!(
        publication.replace(&future),
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == future_sample_ms
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(
        publication.committed_rows(),
        std::slice::from_ref(&prior_copy)
    );

    let recovered = MeterFrame {
        watermark_ms: future_window.end_ms() + 1,
        ..future.clone()
    };
    let recovered_wire = decode_meter(&encode_meter(&recovered)?)?;
    let rows = classify_frame(&recovered_wire)?;
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    let [row] = publication.replace(&recovered_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(
        row.provenance.as_ref(),
        &recovered_wire.series[0].provenance
    );
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}
