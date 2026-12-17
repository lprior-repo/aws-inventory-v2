use super::decision::bucket_index;
use super::{
    MeterError, MeterFrame, MetricUnit, ResourceEligibility, ResourceScope, Sample,
    SeriesProvenance, SeriesStatus, SeriesWire, SourceCompleteness, TS_ABS_MAX_MS, TimestampUnit,
    Window, classify_frame, decode_meter, encode_meter,
};

const FIX_START_MS: i64 = 1_700_000_000_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 900_000;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + FIX_SPAN_MS + 60_000;

fn complete_provenance() -> SeriesProvenance {
    SeriesProvenance {
        source_id: "cloudwatch:GetMetricData".to_owned(),
        source_evidence_id: "kani-response".to_owned(),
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
fn repeated_boundary_bucket_is_deduplicated_and_outside_timestamp_rejected() {
    let adjacent_before: bool = kani::any();
    kani::cover!(adjacent_before);
    kani::cover!(!adjacent_before);
    let adjacent_timestamp = if adjacent_before { 59_999 } else { 60_000 };
    let frame = MeterFrame {
        window: Window::new(0, 120_000, 60_000).expect("bounded proof fixture"),
        watermark_ms: 120_000,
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
    assert!(matches!(
        classify_frame(&invalid),
        Err(MeterError::SampleOutsideWindow)
    ));
}

#[kani::proof]
#[kani::unwind(6)]
fn trailing_byte_rejects_an_encoded_frame() {
    let frame = complete_frame(vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 0.0,
    }]);
    let Ok(mut encoded) = encode_meter(&frame) else {
        assert!(false);
        return;
    };
    encoded.push(0xff);
    assert!(matches!(
        decode_meter(&encoded),
        Err(MeterError::TrailingData(_))
    ));
}
