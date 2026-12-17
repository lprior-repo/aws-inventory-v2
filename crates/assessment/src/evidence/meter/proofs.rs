use super::decision::bucket_index;
use super::publication::IdlePublication;
use super::{
    CBOR_VERSION, MeterError, MeterFrame, MetricUnit, ResourceEligibility, ResourceScope, Sample,
    SampleOrigin, SeriesEvidence, SeriesProvenance, SeriesStatus, SeriesWire, SourceCompleteness,
    TS_ABS_MAX_MS, TimestampUnit, Window, classify_frame, decode_meter, encode_meter,
};

mod contracts;

const FIX_START_MS: i64 = 1_699_999_980_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 900_000;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + FIX_SPAN_MS + 60_000;

fn complete_provenance() -> SeriesProvenance {
    provenance("custom", SampleOrigin::Observed)
}

fn provenance(source_id: &str, origin: SampleOrigin) -> SeriesProvenance {
    SeriesProvenance {
        source_id: source_id.to_owned(),
        source_evidence_id: "kani-response".to_owned(),
        origin,
        metric_unit: MetricUnit::Count,
        scope: ResourceScope::Known {
            id: "resource-1".to_owned(),
        },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    }
}

fn complete_frame(samples: Vec<Sample>) -> MeterFrame {
    MeterFrame {
        window: Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, FIX_BUCKET_MS)
            .expect("bounded proof fixture"),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples,
        }],
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn invalid_sample_values_are_rejected_without_losing_source_bits() {
    let kind: u8 = kani::any();
    let value = match kind {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => f64::NEG_INFINITY,
        3 => f64::from_bits(super::VALUE_ABS_MAX.to_bits() + 1),
        _ => -f64::from_bits(super::VALUE_ABS_MAX.to_bits() + 1),
    };
    let frame = complete_frame(vec![Sample {
        timestamp_ms: FIX_START_MS,
        value,
    }]);
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::ValueRange(rejected)) if rejected.to_bits() == value.to_bits()
    ));
    kani::cover!(kind == 0);
    kani::cover!(kind == 1);
    kani::cover!(kind == 2);
    kani::cover!(kind == 3);
    kani::cover!(kind > 3);
}

#[kani::proof]
#[kani::unwind(6)]
fn boundary_classification_uses_distinct_buckets() {
    use super::decision::{
        Bucket, CODE_IDLE_ZERO, CODE_PARTIAL, classify_summary, empty_summary, record_sample,
    };

    let before: bool = kani::any();
    let adjacent = if before { 59_999 } else { 60_000 };
    let mut slots = [Bucket::Empty; 3];
    let bounds = (0, 120_000, 60_000, 3);
    let mut summary = empty_summary();
    for timestamp in [adjacent, adjacent + 1, 120_000, 120_000] {
        let next = record_sample(&mut slots, summary, bounds, timestamp, 0);
        assert!(next.is_some());
        let Some(next) = next else { return };
        summary = next;
    }
    let classified = classify_summary(&summary, 3, 120_001, 60_000, 120_000, true);
    if before {
        assert!(summary.present == 3 && summary.duplicates == 1);
        assert!(classified == Some((CODE_IDLE_ZERO, 0)));
        kani::cover!(classified == Some((CODE_IDLE_ZERO, 0)) && summary.duplicates == 1);
    } else {
        assert!(summary.present == 2 && summary.duplicates == 2);
        assert!(classified == Some((CODE_PARTIAL, 1)));
        kani::cover!(classified == Some((CODE_PARTIAL, 1)) && summary.duplicates == 2);
    }
    let prior = slots;
    let outside = if kani::any() { -1 } else { 120_001 };
    let rejected = record_sample(&mut slots, summary, bounds, outside, 0);
    assert!(rejected.is_none() && prior == slots);
    kani::cover!(outside == -1 && rejected.is_none());
    kani::cover!(outside == 120_001 && rejected.is_none());
}

#[kani::proof]
#[kani::unwind(16)]
fn bucket_index_boundary_kernel() {
    let start: i64 = kani::any();
    kani::assume(start >= -TS_ABS_MAX_MS && start <= TS_ABS_MAX_MS - FIX_SPAN_MS);
    let end = start + FIX_SPAN_MS;
    let count: u32 = 4;
    let range_end = start + i64::from(count) * FIX_BUCKET_MS;
    for k in 0..4i64 {
        let ts = start + k * FIX_BUCKET_MS;
        assert_eq!(bucket_index(ts, start, FIX_BUCKET_MS, count), k);
    }
    assert_eq!(bucket_index(start - 1, start, FIX_BUCKET_MS, count), -1);
    assert_eq!(bucket_index(end - 1, start, FIX_BUCKET_MS, count), 2);
    assert_eq!(bucket_index(end, start, FIX_BUCKET_MS, count), 3);
    assert_eq!(bucket_index(end + 1, start, FIX_BUCKET_MS, count), 3);
    assert_eq!(bucket_index(range_end - 1, start, FIX_BUCKET_MS, count), 3);
    assert_eq!(bucket_index(range_end, start, FIX_BUCKET_MS, count), -1);
    assert_eq!(bucket_index(start, start, 0, count), -1);
    assert_eq!(bucket_index(start, start, FIX_BUCKET_MS, 0), -1);
    assert_eq!(bucket_index(start, start, -FIX_BUCKET_MS, count), -1);
    assert_eq!(bucket_index(i64::MAX, i64::MIN, FIX_BUCKET_MS, count), -1);
    kani::cover!(bucket_index(start, start, FIX_BUCKET_MS, count) == 0);
    kani::cover!(bucket_index(start + FIX_BUCKET_MS, start, FIX_BUCKET_MS, count) == 1);
    kani::cover!(bucket_index(end, start, FIX_BUCKET_MS, count) == 3);
    kani::cover!(bucket_index(start - 1, start, FIX_BUCKET_MS, count) == -1);
    kani::cover!(bucket_index(range_end - 1, start, FIX_BUCKET_MS, count) == 3);
    kani::cover!(bucket_index(range_end, start, FIX_BUCKET_MS, count) == -1);
}

#[kani::proof]
#[kani::unwind(16)]
fn half_open_window_deduplicates_last_sample_and_rejects_exclusive_end() {
    let window = Window::from_half_open(0, 120_000, 60_000).expect("bounded proof fixture");
    assert_eq!(bucket_index(59_999, 0, 60_000, 2), 0);
    assert_eq!(bucket_index(60_000, 0, 60_000, 2), 1);
    assert_eq!(bucket_index(119_999, 0, 60_000, 2), 1);
    assert_eq!(bucket_index(120_000, 0, 60_000, 2), -1);
    kani::cover!(bucket_index(59_999, 0, 60_000, 2) == 0);
    kani::cover!(bucket_index(60_000, 0, 60_000, 2) == 1);
    kani::cover!(bucket_index(120_000, 0, 60_000, 2) == -1);

    let frame = MeterFrame {
        window,
        watermark_ms: 120_000,
        lag_bound_ms: 60_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![
                Sample {
                    timestamp_ms: 0,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: 119_999,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: 119_999,
                    value: 0.0,
                },
            ],
        }],
    };
    let rows = classify_frame(&frame);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.expected_buckets, 2);
    assert_eq!(rows[0].evidence.present_buckets, 2);
    assert_eq!(rows[0].evidence.missing_buckets, 0);
    assert_eq!(rows[0].evidence.deduped_duplicates, 1);
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    kani::cover!(rows[0].evidence.deduped_duplicates == 1);

    let invalid = MeterFrame {
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: 120_000,
                value: 0.0,
            }],
        }],
        ..frame
    };
    assert!(matches!(
        classify_frame(&invalid),
        Err(MeterError::SampleOutsideWindow)
    ));
}

fn round_trip_single_series(frame: &MeterFrame) -> Option<SeriesEvidence> {
    let encoded = encode_meter(frame).ok()?;
    let decoded = decode_meter(&encoded).ok()?;
    assert_eq!(decoded.window, frame.window);
    assert_eq!(decoded.watermark_ms, frame.watermark_ms);
    let rows = classify_frame(&decoded).ok()?;
    let [row] = rows.as_slice() else {
        return None;
    };
    Some(row.evidence)
}

#[kani::proof]
#[kani::unwind(16)]
fn watermark_cutoff_rejects_future_sample_after_complete_idle() {
    let last_included_ms = FIX_START_MS + FIX_BUCKET_MS - 1;
    let window =
        Window::new(FIX_START_MS, last_included_ms, FIX_BUCKET_MS).expect("bounded proof fixture");
    let mut frame = MeterFrame {
        window,
        watermark_ms: last_included_ms + 1,
        lag_bound_ms: 1,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: last_included_ms,
                value: 0.0,
            }],
        }],
    };
    let idle = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 1,
        present_buckets: 1,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    let closed = round_trip_single_series(&frame);
    assert_eq!(closed, Some(idle));
    kani::cover!(closed == Some(idle));

    frame.watermark_ms = last_included_ms;
    let partial = SeriesEvidence {
        status: SeriesStatus::Partial,
        ..idle
    };
    let open = round_trip_single_series(&frame);
    assert_eq!(open, Some(partial));
    kani::cover!(open == Some(partial));

    frame.watermark_ms = last_included_ms - 1;
    let rejected = matches!(
        classify_frame(&frame),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == last_included_ms
    );
    assert!(rejected);
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == last_included_ms
    ));
    kani::cover!(rejected);
}

#[kani::proof]
#[kani::unwind(16)]
fn complete_zero_frame_classifies_idle_and_missing_frame_is_not_idle() {
    let samples = (0..4)
        .map(|index| Sample {
            timestamp_ms: FIX_START_MS + i64::from(index) * FIX_BUCKET_MS,
            value: 0.0,
        })
        .collect();
    let frame = complete_frame(samples);
    let encoded = encode_meter(&frame);
    assert!(encoded.is_ok());
    let Ok(encoded) = encoded else {
        return;
    };
    let decoded = decode_meter(&encoded);
    assert!(decoded.is_ok());
    let Ok(decoded) = decoded else {
        return;
    };
    let rows = classify_frame(&decoded);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(rows[0].evidence.present_buckets, 4);
    assert_eq!(rows[0].evidence.missing_buckets, 0);

    let incomplete = complete_frame(vec![
        Sample {
            timestamp_ms: FIX_START_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + FIX_SPAN_MS - 1,
            value: 0.0,
        },
    ]);
    let rows = classify_frame(&incomplete);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(rows[0].evidence.missing_buckets, 2);
    assert_ne!(rows[0].evidence.status, SeriesStatus::IdleZero);
    kani::cover!(rows[0].evidence.status == SeriesStatus::Partial);
}

#[kani::proof]
#[kani::unwind(16)]
fn missing_and_incomplete_sources_never_classify_as_idle() {
    let absent = complete_frame(Vec::new());
    let rows = classify_frame(&absent);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.status, SeriesStatus::Missing);
    assert_eq!(rows[0].evidence.present_buckets, 0);
    assert_eq!(rows[0].evidence.missing_buckets, 4);
    kani::cover!(rows[0].evidence.status == SeriesStatus::Missing);

    let mut unverified = complete_frame(
        (0..4)
            .map(|index| Sample {
                timestamp_ms: FIX_START_MS + i64::from(index) * FIX_BUCKET_MS,
                value: 0.0,
            })
            .collect(),
    );
    unverified.series[0].provenance.completeness = SourceCompleteness::Partial {
        explanation: "source stream is partial".to_owned(),
        evidence_id: "partial-response".to_owned(),
    };
    let rows = classify_frame(&unverified);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.status, SeriesStatus::Unverified);
    assert_eq!(rows[0].evidence.present_buckets, 4);
    assert_eq!(rows[0].evidence.missing_buckets, 0);
    assert_ne!(rows[0].evidence.status, SeriesStatus::IdleZero);
    kani::cover!(rows[0].evidence.status == SeriesStatus::Unverified);
}

#[kani::proof]
#[kani::unwind(16)]
fn production_series_classification_counts_symbolic_boundary_buckets_once() {
    let offset: i64 = kani::any();
    kani::assume(offset >= 0 && offset < FIX_BUCKET_MS);
    kani::cover!(offset == 0);
    kani::cover!(offset == FIX_BUCKET_MS - 1);

    let window = Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, FIX_BUCKET_MS)
        .expect("bounded proof fixture");
    let timestamp = FIX_START_MS + offset;
    let same_bucket_timestamp = if timestamp < FIX_START_MS + FIX_BUCKET_MS - 1 {
        timestamp + 1
    } else {
        timestamp - 1
    };
    let boundary_timestamp = FIX_START_MS + FIX_BUCKET_MS;
    let frame = MeterFrame {
        window,
        watermark_ms: FIX_START_MS + 2 * FIX_BUCKET_MS,
        lag_bound_ms: FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![
                Sample {
                    timestamp_ms: timestamp,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: same_bucket_timestamp,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: boundary_timestamp,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: boundary_timestamp,
                    value: 0.0,
                },
            ],
        }],
    };
    let rows = classify_frame(&frame);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.expected_buckets, 4);
    assert_eq!(rows[0].evidence.present_buckets, 2);
    assert_eq!(rows[0].evidence.missing_buckets, 2);
    assert_eq!(rows[0].evidence.deduped_duplicates, 2);
    assert_eq!(rows[0].evidence.conflicting_buckets, 0);
    assert_eq!(rows[0].evidence.status, SeriesStatus::Partial);
    kani::cover!(rows[0].evidence.present_buckets == 2 && rows[0].evidence.deduped_duplicates == 2);
}

#[kani::proof]
#[kani::unwind(16)]
fn repeated_boundary_bucket_is_deduplicated_and_outside_timestamp_rejected() {
    let adjacent_before: bool = kani::any();
    kani::cover!(adjacent_before);
    kani::cover!(!adjacent_before);
    let adjacent_timestamp = if adjacent_before { 59_999 } else { 60_000 };
    let frame = MeterFrame {
        window: Window::new(0, 120_000, 60_000).expect("bounded proof fixture"),
        watermark_ms: 120_001,
        lag_bound_ms: 60_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![
                Sample {
                    timestamp_ms: adjacent_timestamp,
                    value: 0.0,
                },
                Sample {
                    timestamp_ms: adjacent_timestamp + 1,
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
            ],
        }],
    };
    let rows = classify_frame(&frame);
    assert!(rows.is_ok());
    let Ok(rows) = rows else {
        return;
    };
    assert_eq!(rows[0].evidence.expected_buckets, 3);
    assert_eq!(
        rows[0].evidence.present_buckets,
        if adjacent_before { 3 } else { 2 }
    );
    assert_eq!(
        rows[0].evidence.missing_buckets,
        if adjacent_before { 0 } else { 1 }
    );
    assert_eq!(
        rows[0].evidence.deduped_duplicates,
        if adjacent_before { 1 } else { 2 }
    );
    assert_eq!(
        rows[0].evidence.status,
        if adjacent_before {
            SeriesStatus::IdleZero
        } else {
            SeriesStatus::Partial
        }
    );
    kani::cover!(adjacent_before && rows[0].evidence.present_buckets == 3);
    kani::cover!(!adjacent_before && rows[0].evidence.present_buckets == 2);
    kani::cover!(adjacent_before && rows[0].evidence.deduped_duplicates == 1);
    kani::cover!(!adjacent_before && rows[0].evidence.deduped_duplicates == 2);

    let invalid = MeterFrame {
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: 120_001,
                value: 0.0,
            }],
        }],
        ..frame
    };
    let rejected = matches!(
        classify_frame(&invalid),
        Err(MeterError::SampleOutsideWindow)
    );
    assert!(rejected);
    kani::cover!(rejected);
}

#[kani::proof]
#[kani::unwind(6)]
fn trailing_byte_rejects_an_encoded_frame() {
    let tail: u8 = kani::any();
    let bytes = [
        0x85,
        CBOR_VERSION,
        0x83,
        0,
        0,
        0x19,
        0xea,
        0x60,
        0,
        0,
        0x80,
        tail,
    ];
    assert!(matches!(
        decode_meter(&bytes),
        Err(MeterError::TrailingData(11))
    ));
    kani::cover!(tail == 0xff);
    kani::cover!(tail == 0);
}

#[kani::proof]
#[kani::unwind(8)]
fn half_open_partial_bucket_has_an_exclusive_endpoint() {
    let extra: u16 = kani::any();
    kani::assume(extra > 0 && extra < 60_000);
    let end = 120_000 + i64::from(extra);
    let window = Window::from_half_open(0, end, 60_000).expect("bounded window");
    assert_eq!(window.bucket_count(), 3);
    assert_eq!(window.bucket_of(119_999), Some(1));
    assert_eq!(window.bucket_of(120_000), Some(2));
    assert_eq!(window.bucket_of(end - 1), Some(2));
    assert_eq!(window.bucket_of(end), None);
    kani::cover!(extra == 1);
    kani::cover!(extra == 59_999);
}

fn zero_lag_full_frame(watermark_ms: i64) -> MeterFrame {
    MeterFrame {
        window: Window::from_half_open(0, 2_000, 1_000).expect("bounded proof fixture"),
        watermark_ms,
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
    }
}

#[kani::proof]
#[kani::unwind(66)]
fn zero_lag_full_window_publishes_at_closure_then_clears_when_delayed() {
    let closed = zero_lag_full_frame(2_000);
    let delayed = zero_lag_full_frame(2_001);
    let via_wire: bool = kani::any();
    let mut publication = IdlePublication::default();
    for (frame, status) in [
        (&closed, SeriesStatus::IdleZero),
        (&delayed, SeriesStatus::Delayed),
    ] {
        let expected = SeriesEvidence {
            status,
            expected_buckets: 2,
            present_buckets: 2,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        };
        let classified = classify_frame(frame);
        assert!(matches!(classified.as_deref(), Ok([row]) if row.evidence == expected));

        let result = if via_wire {
            let Ok(encoded) = encode_meter(frame) else {
                panic!("expected encodable frame");
            };
            publication.replace_bytes(&encoded)
        } else {
            publication.replace(frame)
        };
        let Ok(published) = result else {
            panic!("expected successful replacement");
        };
        let expected_rows = match (status, published) {
            (SeriesStatus::IdleZero, [row]) => {
                assert_eq!(row.evidence, expected);
                assert_eq!(row.series_index, 0);
                assert_eq!(row.timestamp_unit, TimestampUnit::Millis);
                assert_eq!(row.provenance.as_ref(), &frame.series[0].provenance);
                1
            }
            (SeriesStatus::Delayed, []) => 0,
            _ => panic!("expected only the closing frame to publish idle evidence"),
        };
        assert_eq!(publication.current_rows().len(), expected_rows);
        assert_eq!(publication.committed_rows().len(), expected_rows);
        let Some(period) = publication.committed_period() else {
            panic!("expected committed period");
        };
        assert_eq!(period.window, frame.window);
        assert_eq!(period.watermark_ms, frame.watermark_ms);
        assert_eq!(period.lag_bound_ms, 0);
    }
    kani::cover!(via_wire);
    kani::cover!(!via_wire);
}
