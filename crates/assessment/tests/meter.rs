use inventory_assessment::evidence::meter::{
    MeterError, MeterFrame, MetricUnit, ResourceEligibility, ResourceScope, Sample,
    SeriesEvidence, SeriesProvenance, SeriesStatus, SeriesWire, SourceCompleteness,
    TS_ABS_MAX_MS, TimestampUnit, Window, align_timestamp, bucket_index, classify_frame,
    decode_meter, encode_meter,
};
use proptest::prelude::*;
use std::error::Error;

const UNIT_MILLIS_BYTE: u8 = 1;

macro_rules! check {
    ($cond:expr, $msg:literal) => {
        if !$cond {
            return Err(format!("{} (got {:?})", $msg, $cond).into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr, $msg:literal) => {
        match (&$left, &$right) {
            (l, r) if l == r => {}
            (l, r) => {
                return Err(format!("{}: left={:?} right={:?}", $msg, l, r).into());
            }
        }
    };
}

macro_rules! check_ne {
    ($left:expr, $right:expr, $msg:literal) => {
        match (&$left, &$right) {
            (l, r) if l != r => {}
            (l, _) => {
                return Err(format!("{}: values equal {:?}", $msg, l).into());
            }
        }
    };
}

const FIX_START_MS: i64 = 1_735_689_600_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 900_000;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + FIX_SPAN_MS + 60_000;
const FIX_LAG_MS: i64 = 300_000;

fn fix_window() -> Result<Window, MeterError> {
    Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, FIX_BUCKET_MS)
}

fn zero_samples() -> Vec<Sample> {
    (0..4)
        .map(|k| Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS * k as i64,
            value: 0.0,
        })
        .collect()
}

fn complete_provenance() -> SeriesProvenance {
    SeriesProvenance {
        source_id: "cloudwatch:GetMetricData".to_owned(),
        source_evidence_id: "response-1".to_owned(),
        metric_unit: MetricUnit::Count,
        scope: ResourceScope::Known {
            id: "resource-1".to_owned(),
        },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    }
}

fn classify_series(
    window: &Window,
    samples: &[Sample],
    watermark_ms: i64,
    lag_bound_ms: i64,
) -> Result<SeriesEvidence, MeterError> {
    let frame = MeterFrame {
        window: window.clone(),
        watermark_ms,
        lag_bound_ms,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: samples.to_vec(),
        }],
    };
    let rows = classify_frame(&frame)?;
    let [row] = rows.as_slice() else {
        return Err(MeterError::Malformed);
    };
    Ok(row.evidence)
}

fn classify_samples(samples: &[Sample]) -> Result<SeriesEvidence, MeterError> {
    classify_series(&fix_window()?, samples, FIX_WATERMARK_MS, FIX_LAG_MS)
}

fn fixture_frame(series: Vec<SeriesWire>) -> Result<MeterFrame, MeterError> {
    Ok(MeterFrame {
        window: fix_window()?,
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series,
    })
}

#[test]
fn series_reuse_does_not_inherit_presence_or_latest() -> Result<(), MeterError> {
    let series = |samples| SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples,
    };
    let frame = fixture_frame(vec![
        series(zero_samples()),
        series(vec![Sample {
            timestamp_ms: FIX_START_MS,
            value: 1.0,
        }]),
        series(Vec::new()),
    ])?;
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    let rows = classify_frame(&decoded)?;
    let [complete, late, empty] = rows.as_slice() else {
        return Err(MeterError::Malformed);
    };
    assert_eq!(complete.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(complete.timestamp_unit, TimestampUnit::Millis);
    assert_eq!(complete.provenance, &frame.series[0].provenance);
    assert_eq!(
        (late.evidence.status, late.evidence.present_buckets, late.evidence.deduped_duplicates),
        (SeriesStatus::Delayed, 1, 0)
    );
    assert_eq!(
        (empty.evidence.status, empty.evidence.missing_buckets),
        (SeriesStatus::Missing, 4)
    );
    assert_eq!(
        classify_series(&frame.window, &[], TS_ABS_MAX_MS, 0)?.status,
        SeriesStatus::Missing
    );
    Ok(())
}

#[test]
fn decode_rejects_excessive_counts_before_reading_payload() {
    let prefix = b"\x85\x02\x83\x00\x00\x19\xea\x60\x00\x00";
    let series = [prefix.as_slice(), b"\x98\x41"].concat();
    let points = [prefix.as_slice(), b"\x81\x83\x01\x99\x02\x01"].concat();
    assert!(matches!(
        decode_meter(&series),
        Err(MeterError::SeriesCount(65))
    ));
    assert!(matches!(
        decode_meter(&points),
        Err(MeterError::PointCount(513))
    ));
}

#[test]
fn three_distinct_values_conflict_once_regardless_of_order() -> Result<(), MeterError> {
    let mut samples = zero_samples();
    samples.extend([1.0, 2.0].map(|value| Sample {
        timestamp_ms: FIX_START_MS,
        value,
    }));
    let row = classify_samples(&samples)?;
    assert_eq!(row.status, SeriesStatus::Active);
    assert_eq!((row.conflicting_buckets, row.deduped_duplicates), (1, 2));
    samples.reverse();
    assert_eq!(classify_samples(&samples)?, row);
    Ok(())
}

#[test]
fn meter_active_classification_exact() -> Result<(), Box<dyn Error>> {
    let samples = vec![
        Sample {
            timestamp_ms: FIX_START_MS,
            value: 0.25,
        },
        Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
            value: 3.5,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 2 * FIX_BUCKET_MS,
            value: 1.25,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS,
            value: 0.75,
        },
    ];
    let ev = classify_samples(&samples)?;
    check_eq!(
        ev.status, SeriesStatus::Active, "active status");
    check_eq!(ev.expected_buckets, 4, "expected buckets");
    check_eq!(ev.present_buckets, 4, "present buckets");
    check_eq!(ev.missing_buckets, 0, "missing buckets");
    check_eq!(ev.deduped_duplicates, 0, "duplicates");
    check_eq!(ev.conflicting_buckets, 0, "conflicts");
    let again = classify_samples(&samples)?;
    check_eq!(again.status, SeriesStatus::Active, "deterministic");
    Ok(())
}

#[test]
fn meter_idle_zero_classification_exact() -> Result<(), Box<dyn Error>> {
    let ev = classify_samples(&zero_samples())?;
    check_eq!(ev.status, SeriesStatus::IdleZero, "idle status");
    check_eq!(ev.expected_buckets, 4, "expected");
    check_eq!(ev.present_buckets, 4, "present");
    check_eq!(ev.missing_buckets, 0, "missing");
    check_eq!(ev.deduped_duplicates, 0, "duplicates");
    check_eq!(ev.conflicting_buckets, 0, "conflicts");
    Ok(())
}

#[test]
fn meter_missing_points_never_idle_immediately_after_success() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
    let all_zero = zero_samples();
    let success = classify_series(&window, &all_zero, FIX_WATERMARK_MS, FIX_LAG_MS)?;
    check_eq!(
        success.status,
        SeriesStatus::IdleZero,
        "baseline success idle"
    );

    let partial_samples = all_zero[..2].to_vec();
    let partial = classify_series(
        &window,
        &partial_samples,
        FIX_START_MS + 2 * FIX_BUCKET_MS,
        FIX_LAG_MS,
    )?;
    check_eq!(partial.status, SeriesStatus::Partial, "partial not idle");
    check_eq!(partial.missing_buckets, 2, "partial missing count");
    check_eq!(partial.present_buckets, 2, "partial present count");

    let empty = classify_series(&window, &[], FIX_WATERMARK_MS, FIX_LAG_MS)?;
    check_eq!(empty.status, SeriesStatus::Missing, "empty missing");
    check_eq!(empty.missing_buckets, 4, "empty missing count");
    check_eq!(empty.present_buckets, 0, "empty present count");

    let nonzero_missing = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 7.5,
    }];
    let nm = classify_series(
        &window,
        &nonzero_missing,
        FIX_START_MS + FIX_BUCKET_MS,
        FIX_LAG_MS,
    )?;
    check_eq!(nm.status, SeriesStatus::Partial, "nonzero missing partial");
    check_eq!(nm.missing_buckets, 3, "nm missing count");
    check_eq!(nm.present_buckets, 1, "nm present count");

    check_ne!(success.status, empty.status, "success differs from empty");
    Ok(())
}

#[test]
fn meter_dedup_and_conflict_are_distinct_observable_signals() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
    let fresh = FIX_START_MS + 200 + FIX_LAG_MS;

    let same_ts_exact = vec![
        Sample {
            timestamp_ms: FIX_START_MS + 100,
            value: 0.25,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 100,
            value: 0.25,
        },
    ];
    let exact = classify_series(&window, &same_ts_exact, fresh, FIX_LAG_MS)?;
    check_eq!(exact.deduped_duplicates, 1, "exact dup count");
    check_eq!(exact.conflicting_buckets, 0, "exact no conflict");

    let same_bucket_conflict = vec![
        Sample {
            timestamp_ms: FIX_START_MS + 100,
            value: 0.25,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 200,
            value: 0.75,
        },
    ];
    let conflict = classify_series(&window, &same_bucket_conflict, fresh, FIX_LAG_MS)?;
    check_eq!(conflict.deduped_duplicates, 1, "conflict dup count");
    check_eq!(conflict.conflicting_buckets, 1, "conflict flagged");
    check_eq!(
        conflict.status,
        SeriesStatus::Partial,
        "conflict partial (present<expected)"
    );

    let clean = classify_samples(&zero_samples())?;
    check_eq!(clean.deduped_duplicates, 0, "no dup");
    check_eq!(clean.conflicting_buckets, 0, "no conflict");

    check_ne!(
        exact.deduped_duplicates,
        clean.deduped_duplicates,
        "dup observable"
    );
    check_ne!(
        conflict.conflicting_buckets,
        exact.conflicting_buckets,
        "conflict observable"
    );
    Ok(())
}

#[test]
fn meter_dedup_order_independent_and_lag_uses_latest_timestamp() -> Result<(), Box<dyn Error>> {
    let single_bucket_window = Window::new(FIX_START_MS, FIX_START_MS + 299_999, FIX_BUCKET_MS)?;
    check_eq!(
        single_bucket_window.bucket_count(),
        1,
        "single bucket window"
    );
    let early = Sample {
        timestamp_ms: FIX_START_MS + 100,
        value: 0.0,
    };
    let late = Sample {
        timestamp_ms: FIX_START_MS + 299_999,
        value: 0.0,
    };

    // Lag is measured from the latest sample (299_999), not the kept earliest (100).
    // Watermark = latest + lag is fresh only under latest-based lag.
    let fresh_watermark = late.timestamp_ms + FIX_LAG_MS;
    let stale_watermark = late.timestamp_ms + FIX_LAG_MS + 1;

    let original = vec![early, late];
    let ev_orig = classify_series(
        &single_bucket_window,
        &original,
        fresh_watermark,
        FIX_LAG_MS,
    )?;
    check_eq!(ev_orig.deduped_duplicates, 1, "dedup count");
    check_eq!(ev_orig.conflicting_buckets, 0, "no conflict");
    check_eq!(
        ev_orig.status,
        SeriesStatus::IdleZero,
        "fresh idle when latest within lag"
    );
    let ev_orig_stale = classify_series(
        &single_bucket_window,
        &original,
        stale_watermark,
        FIX_LAG_MS,
    )?;
    check_eq!(ev_orig_stale.status, SeriesStatus::Delayed, "stale delayed");

    let permuted = vec![late, early];
    let ev_perm = classify_series(
        &single_bucket_window,
        &permuted,
        fresh_watermark,
        FIX_LAG_MS,
    )?;
    check_eq!(ev_perm.deduped_duplicates, 1, "permuted dup");
    check_eq!(
        ev_perm.status,
        SeriesStatus::IdleZero,
        "permuted fresh idle"
    );
    let ev_perm_stale = classify_series(
        &single_bucket_window,
        &permuted,
        stale_watermark,
        FIX_LAG_MS,
    )?;
    check_eq!(
        ev_perm_stale.status,
        SeriesStatus::Delayed,
        "permuted stale delayed"
    );

    check_eq!(
        ev_orig.deduped_duplicates,
        ev_perm.deduped_duplicates,
        "order independent dup"
    );
    check_eq!(
        ev_orig.status,
        ev_perm.status,
        "order independent status fresh"
    );
    check_eq!(
        ev_orig_stale.status,
        ev_perm_stale.status,
        "order independent status stale"
    );
    Ok(())
}

#[test]
fn meter_negative_zero_duplicate_is_same_zero() -> Result<(), Box<dyn Error>> {
    let samples = vec![
        Sample {
            timestamp_ms: FIX_START_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 100,
            value: -0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 2 * FIX_BUCKET_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS,
            value: 0.0,
        },
    ];
    let ev = classify_samples(&samples)?;
    check_eq!(ev.deduped_duplicates, 1, "+0.0/-0.0 is a duplicate");
    check_eq!(
        ev.conflicting_buckets,
        0,
        "+0.0/-0.0 are the same zero, not a conflict"
    );
    check_eq!(ev.status, SeriesStatus::IdleZero, "+0.0/-0.0 stay idle");
    Ok(())
}

#[test]
fn meter_nonzero_duplicate_flips_idle_to_active() -> Result<(), Box<dyn Error>> {
    let samples = vec![
        Sample {
            timestamp_ms: FIX_START_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
            value: 3.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS,
            value: 3.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 2 * FIX_BUCKET_MS,
            value: 0.0,
        },
        Sample {
            timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS,
            value: 0.0,
        },
    ];
    let ev = classify_samples(&samples)?;
    check_eq!(
        ev.status,
        SeriesStatus::Active,
        "nonzero duplicate active not idle"
    );
    check_eq!(ev.deduped_duplicates, 1, "genuine duplicate counted");
    check_eq!(ev.conflicting_buckets, 0, "same value no conflict");
    check_eq!(ev.present_buckets, 4, "all buckets present");
    check_eq!(ev.missing_buckets, 0, "no missing");
    Ok(())
}

#[test]
fn meter_lag_boundary_uses_inequality_exactly() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
    let samples = zero_samples();
    let latest = FIX_START_MS + 3 * FIX_BUCKET_MS;
    let fresh = classify_series(&window, &samples, latest + FIX_LAG_MS, FIX_LAG_MS)?;
    check_eq!(
        fresh.status,
        SeriesStatus::IdleZero,
        "boundary equality not delayed"
    );
    let over = classify_series(&window, &samples, latest + FIX_LAG_MS + 1, FIX_LAG_MS)?;
    check_eq!(
        over.status,
        SeriesStatus::Delayed,
        "one past boundary delayed"
    );
    check_ne!(fresh.status, over.status, "boundary observable");
    Ok(())
}

#[test]
fn meter_delayed_takes_precedence_over_missing() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
    let partial = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 0.0,
    }];
    let ev = classify_series(&window, &partial, FIX_START_MS + FIX_LAG_MS + 1, FIX_LAG_MS)?;
    check_eq!(ev.missing_buckets, 3, "three buckets missing");
    check_eq!(
        ev.status,
        SeriesStatus::Delayed,
        "lagging overrides missing"
    );
    Ok(())
}

#[test]
fn meter_window_endpoint_counts_once_in_last_bucket() -> Result<(), Box<dyn Error>> {
    let window = fix_window()?;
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
fn meter_window_and_value_bounds_reject() -> Result<(), Box<dyn Error>> {
    match Window::new(FIX_START_MS + FIX_SPAN_MS, FIX_START_MS, FIX_BUCKET_MS) {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, -FIX_SPAN_MS, "reversed span exact"),
        other => return Err(format!("reversed expected WindowSpan, got {:?}", other).into()),
    }

    match Window::new(0, 700_000_000_000, FIX_BUCKET_MS) {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, 700_000_000_000, "span bound exact"),
        other => return Err(format!("huge span expected WindowSpan, got {:?}", other).into()),
    }

    match Window::new(0, 604_800_000, 60_000) {
        Err(MeterError::BucketCount(n)) => check_eq!(n, 10_081, "bucket count exact"),
        other => return Err(format!("bucket count expected, got {:?}", other).into()),
    }

    match Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, 0) {
        Err(MeterError::BucketMs(0)) => {}
        other => return Err(format!("bucket ms expected 0, got {:?}", other).into()),
    }

    let big_value = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 1.0e15 + 1.0,
    }];
    match classify_samples(&big_value) {
        Err(MeterError::ValueRange(v)) => check_eq!(v, 1.0e15 + 1.0, "value range exact"),
        other => return Err(format!("value range expected, got {:?}", other).into()),
    }

    let nan_value = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: f64::NAN,
    }];
    match classify_samples(&nan_value) {
        Err(MeterError::ValueRange(v)) => check!(!v.is_finite(), "nan flagged"),
        other => return Err(format!("nan expected ValueRange, got {:?}", other).into()),
    }

    let after_end = vec![Sample {
        timestamp_ms: FIX_START_MS + FIX_SPAN_MS + 1,
        value: 1.0,
    }];
    match classify_samples(&after_end) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => {
            return Err(format!("after end expected SampleOutsideWindow, got {:?}", other).into());
        }
    }

    let before_start = vec![Sample {
        timestamp_ms: FIX_START_MS - 1,
        value: 1.0,
    }];
    match classify_samples(&before_start) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => {
            return Err(
                format!("before start expected SampleOutsideWindow, got {:?}", other).into(),
            );
        }
    }
    Ok(())
}

#[test]
fn meter_seconds_roundtrip_is_exact_and_misaligned_rejects() -> Result<(), Box<dyn Error>> {
    let start_seconds: i64 = 1_735_689_600;
    check_eq!(
        align_timestamp(TimestampUnit::Seconds, start_seconds)?,
        start_seconds * 1_000,
        "seconds align to millis"
    );
    match align_timestamp(TimestampUnit::Seconds, i64::MAX) {
        Err(MeterError::TimestampOverflow) => {}
        other => return Err(format!("seconds overflow expected, got {:?}", other).into()),
    }

    let frame = MeterFrame {
        window: Window::new(
            start_seconds * 1_000,
            start_seconds * 1_000 + 900_000,
            300_000,
        )?,
        watermark_ms: start_seconds * 1_000 + 960_000,
        lag_bound_ms: 300_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Seconds,
            provenance: complete_provenance(),
            samples: vec![
                Sample {
                    timestamp_ms: start_seconds * 1_000,
                    value: 1.5,
                },
                Sample {
                    timestamp_ms: start_seconds * 1_000 + 300_000,
                    value: 2.5,
                },
                Sample {
                    timestamp_ms: start_seconds * 1_000 + 600_000,
                    value: 3.5,
                },
                Sample {
                    timestamp_ms: start_seconds * 1_000 + 900_000,
                    value: 4.5,
                },
            ],
        }],
    };
    let bytes = encode_meter(&frame)?;
    check_eq!(bytes.first().copied(), Some(0x85), "frame array tag");
    let decoded = decode_meter(&bytes)?;
    check_eq!(decoded, frame, "seconds roundtrip exact");

    let misaligned = MeterFrame {
        series: vec![SeriesWire {
            unit: TimestampUnit::Seconds,
            provenance: complete_provenance(),
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS + 1_500,
                value: 9.0,
            }],
        }],
        ..fixture_frame(vec![])?
    };
    assert!(matches!(
        classify_frame(&misaligned),
        Err(MeterError::SecondsNotAligned(ts)) if ts == FIX_START_MS + 1_500
    ));

    match encode_meter(&misaligned) {
        Err(MeterError::SecondsNotAligned(ts)) => {
            check_eq!(ts, FIX_START_MS + 1_500, "misaligned exact")
        }
        other => return Err(format!("expected SecondsNotAligned, got {:?}", other).into()),
    }

    let millis_frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let m_decoded = decode_meter(&encode_meter(&millis_frame)?)?;
    check_eq!(m_decoded, millis_frame, "millis identity roundtrip");
    Ok(())
}

#[test]
fn meter_cbor_rejects_malformed_frames_and_trailing_data() -> Result<(), Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let base = encode_meter(&frame)?;

    let mut short_window = base.clone();
    short_window[2] = 0x82;
    match decode_meter(&short_window) {
        Err(MeterError::Malformed) => {}
        other => return Err(format!("short window expected Malformed, got {:?}", other).into()),
    }

    let mut long_frame = base.clone();
    long_frame[0] = 0x86;
    match decode_meter(&long_frame) {
        Err(MeterError::Malformed) => {}
        other => return Err(format!("long frame expected Malformed, got {:?}", other).into()),
    }

    let mut bad_version = base.clone();
    bad_version[1] = 0x03;
    match decode_meter(&bad_version) {
        Err(MeterError::Version(3)) => {}
        other => return Err(format!("version expected 3, got {:?}", other).into()),
    }

    let mut truncated = base.clone();
    truncated.truncate(20);
    match decode_meter(&truncated) {
        Err(MeterError::Decode) => {}
        other => return Err(format!("truncated expected Decode, got {:?}", other).into()),
    }

    let mut trailing = base.clone();
    trailing.push(0x00);
    match decode_meter(&trailing) {
        Err(MeterError::TrailingData(pos)) => check_eq!(pos, base.len(), "trailing offset exact"),
        other => return Err(format!("trailing expected TrailingData, got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_unknown_unit_byte_rejected() -> Result<(), Box<dyn Error>> {
    let frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let mut bytes = encode_meter(&frame)?;
    let unit_pos = bytes
        .windows(2)
        .position(|w| w == [0x83, UNIT_MILLIS_BYTE])
        .ok_or("unit byte not found")?;
    bytes[unit_pos + 1] = 7;
    match decode_meter(&bytes) {
        Err(MeterError::UnknownUnit(7)) => {}
        other => return Err(format!("expected UnknownUnit(7), got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_series_and_point_count_bounds_reject() -> Result<(), Box<dyn Error>> {
    let many_series = (0..65)
        .map(|_| SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: vec![],
        })
        .collect::<Vec<_>>();
    let frame = fixture_frame(many_series)?;
    match classify_frame(&frame) {
        Err(MeterError::SeriesCount(65)) => {}
        other => return Err(format!("series count expected 65, got {:?}", other).into()),
    }
    match encode_meter(&frame) {
        Err(MeterError::SeriesCount(65)) => {}
        other => return Err(format!("encode series count expected 65, got {:?}", other).into()),
    }

    let many_points: Vec<Sample> = (0..513usize)
        .map(|k| Sample {
            timestamp_ms: FIX_START_MS + (k as i64 % 4) * FIX_BUCKET_MS,
            value: k as f64,
        })
        .collect();
    match classify_samples(&many_points) {
        Err(MeterError::PointCount(513)) => {}
        other => return Err(format!("point count expected 513, got {:?}", other).into()),
    }

    let point_frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: many_points,
    }])?;
    match encode_meter(&point_frame) {
        Err(MeterError::PointCount(513)) => {}
        other => return Err(format!("encode point count expected 513, got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_extreme_timestamp_no_panic() -> Result<(), Box<dyn Error>> {
    let extreme_start: i64 = -TS_ABS_MAX_MS;
    let extreme_end = extreme_start + 604_800_000;
    let day = 86_400_000;
    let w = Window::new(extreme_start, extreme_end, day)?;
    check_eq!(w.bucket_count(), 8, "extreme bucket count");

    let in_range = vec![
        Sample {
            timestamp_ms: extreme_start,
            value: 1.0,
        },
        Sample {
            timestamp_ms: extreme_start + day * 3,
            value: 2.0,
        },
        Sample {
            timestamp_ms: extreme_end,
            value: 3.0,
        },
    ];
    let ev = classify_series(&w, &in_range, extreme_end, day)?;
    check_eq!(ev.present_buckets, 3, "extreme present exact");
    check_eq!(ev.missing_buckets, 5, "extreme missing exact");

    let max_ts = vec![Sample {
        timestamp_ms: i64::MAX,
        value: 1.0,
    }];
    assert!(matches!(classify_series(&w, &max_ts, extreme_end, day),
        Err(MeterError::TimestampRange(i64::MAX))));

    let min_ts = vec![Sample {
        timestamp_ms: i64::MIN,
        value: 1.0,
    }];
    assert!(matches!(classify_series(&w, &min_ts, extreme_end, day),
        Err(MeterError::TimestampOverflow)));

    check_eq!(
        bucket_index(extreme_start - 1, extreme_start, day, 8),
        -1,
        "negative offset yields -1"
    );
    Ok(())
}

#[test]
fn meter_classification_status_matrix_exact() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let classify = |frame: &MeterFrame| -> Result<SeriesStatus, MeterError> {
        let rows = classify_frame(frame)?;
        let [row] = rows.as_slice() else {
            return Err(MeterError::Malformed);
        };
        Ok(row.evidence.status)
    };
    assert_eq!(classify(&frame)?, SeriesStatus::IdleZero);
    frame.series[0].samples[1].value = 2.0;
    assert_eq!(classify(&frame)?, SeriesStatus::Active);
    frame.series[0].samples.clear();
    assert_eq!(classify(&frame)?, SeriesStatus::Missing);
    frame.series[0].samples = zero_samples()[..2].to_vec();
    frame.watermark_ms = FIX_START_MS + 2 * FIX_BUCKET_MS;
    assert_eq!(classify(&frame)?, SeriesStatus::Partial);
    frame.series[0].samples = vec![Sample {
        timestamp_ms: FIX_START_MS,
        value: 0.0,
    }];
    frame.watermark_ms = FIX_WATERMARK_MS;
    assert_eq!(classify(&frame)?, SeriesStatus::Delayed);
    Ok(())
}

#[test]
fn incomplete_or_unscoped_zero_sources_remain_unverified_with_provenance() -> Result<(), Box<dyn Error>> {
    let complete = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let trusted = classify_frame(&complete)?;
    assert_eq!(trusted[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(trusted[0].timestamp_unit, TimestampUnit::Millis);

    let mut partial = complete.clone();
    partial.series[0].provenance.completeness = SourceCompleteness::Partial {
        explanation: "provider reported a partial response".to_owned(),
        evidence_id: "response-1".to_owned(),
    };
    let partial = decode_meter(&encode_meter(&partial)?)?;
    let partial_rows = classify_frame(&partial)?;
    assert_eq!(partial_rows[0].evidence.status, SeriesStatus::Unverified);
    assert_eq!(partial_rows[0].evidence.present_buckets, 4);
    assert_ne!(partial_rows[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(partial_rows[0].provenance, &partial.series[0].provenance);

    let mut unknown_scope = complete.clone();
    unknown_scope.series[0].provenance.scope = ResourceScope::Unknown {
        explanation: "resource identity was not returned".to_owned(),
        evidence_id: "inventory-2".to_owned(),
    };
    assert_eq!(classify_frame(&unknown_scope)?[0].evidence.status, SeriesStatus::Unverified);
    let mut default_resource = complete.clone();
    default_resource.series[0].provenance.eligibility = ResourceEligibility::Default;
    assert_eq!(classify_frame(&default_resource)?[0].evidence.status, SeriesStatus::Unverified);
    Ok(())
}

#[test]
fn public_frame_sequence_preserves_acceptance_and_rejects_adverse_input() -> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![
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
    let first = classify_frame(&accepted)?;
    assert_eq!(first[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(first[1].timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(classify_frame(&accepted)?, first);

    let mut adverse = accepted.clone();
    adverse.series[0].samples.remove(1);
    let adverse_result = classify_frame(&adverse)?;
    assert_eq!(adverse_result[0].evidence.status, SeriesStatus::Partial);
    assert_eq!(adverse_result[0].evidence.missing_buckets, 1);
    assert_ne!(adverse_result[0].evidence.status, SeriesStatus::IdleZero);

    let mut invalid_second_series = accepted.clone();
    invalid_second_series.series[1].samples.push(Sample {
        timestamp_ms: FIX_START_MS + FIX_SPAN_MS + 1_000,
        value: 0.0,
    });
    assert!(matches!(
        classify_frame(&invalid_second_series),
        Err(MeterError::SampleOutsideWindow)
    ));

    adverse.series[0].samples.push(Sample {
        timestamp_ms: FIX_START_MS + FIX_SPAN_MS + 1,
        value: 0.0,
    });
    assert!(matches!(classify_frame(&adverse), Err(MeterError::SampleOutsideWindow)));
    assert_eq!(first[0].evidence.status, SeriesStatus::IdleZero);
    Ok(())
}

#[test]
fn metric_unit_and_timestamp_unit_provenance_survive_the_public_boundary() -> Result<(), Box<dyn Error>> {
    let mut frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    frame.series[0].provenance.metric_unit = MetricUnit::Bytes;
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    assert_eq!(decoded, frame);
    let rows = classify_frame(&decoded)?;
    assert_eq!(rows[0].timestamp_unit, TimestampUnit::Millis);
    assert_eq!(rows[0].provenance.metric_unit, MetricUnit::Bytes);
    assert_eq!(rows[0].evidence.status, SeriesStatus::IdleZero);
    Ok(())
}

#[test]
fn meter_adjacent_and_repeated_boundary_buckets_count_once() -> Result<(), Box<dyn Error>> {
    let window = Window::new(0, 120_000, 60_000)?;
    let samples = vec![
        Sample { timestamp_ms: 59_999, value: 0.0 },
        Sample { timestamp_ms: 59_999, value: 0.0 },
        Sample { timestamp_ms: 60_000, value: 0.0 },
        Sample { timestamp_ms: 60_001, value: 0.0 },
        Sample { timestamp_ms: 120_000, value: 0.0 },
        Sample { timestamp_ms: 120_000, value: 0.0 },
    ];
    let row = classify_series(&window, &samples, 120_000, 60_000)?;
    assert_eq!(row.status, SeriesStatus::IdleZero);
    assert_eq!((row.expected_buckets, row.present_buckets, row.missing_buckets), (3, 3, 0));
    assert_eq!(row.deduped_duplicates, 3);
    assert_eq!(bucket_index(59_999, 0, 60_000, 3), 0);
    assert_eq!(bucket_index(60_000, 0, 60_000, 3), 1);
    assert_eq!(bucket_index(120_000, 0, 60_000, 3), 2);
    assert_eq!(bucket_index(120_001, 0, 60_000, 3), 2);
    assert_eq!(bucket_index(180_000, 0, 60_000, 3), -1);
    assert_eq!(window.bucket_of(120_001), None);
    assert!(matches!(
        classify_series(&window, &[Sample { timestamp_ms: 120_001, value: 0.0 }], 120_000, 60_000),
        Err(MeterError::SampleOutsideWindow)
    ));
    Ok(())
}

#[test]
fn half_open_window_excludes_request_end() -> Result<(), Box<dyn Error>> {
    let window = Window::from_half_open(0, 120_000, 60_000)?;
    let complete = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: vec![
            Sample { timestamp_ms: 0, value: 0.0 },
            Sample { timestamp_ms: 60_000, value: 0.0 },
        ],
    }])?;
    let mut frame = MeterFrame { window: window.clone(), watermark_ms: 120_000, ..complete };
    let row = classify_frame(&frame)?;
    assert_eq!(row[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!((row[0].evidence.expected_buckets, row[0].evidence.present_buckets), (2, 2));
    assert_eq!(decode_meter(&encode_meter(&frame)?)?, frame);
    frame.series[0].samples.truncate(1);
    let missing = classify_frame(&frame)?;
    assert_eq!(missing[0].evidence.status, SeriesStatus::Partial);
    assert_eq!((missing[0].evidence.present_buckets, missing[0].evidence.missing_buckets), (1, 1));
    frame.series[0].samples.push(Sample { timestamp_ms: 120_000, value: 0.0 });
    assert!(matches!(classify_frame(&frame), Err(MeterError::SampleOutsideWindow)));
    assert!(matches!(encode_meter(&frame), Err(MeterError::SampleOutsideWindow)));
    let largest = Window::new(0, 30_660_000, 60_000)?;
    assert_eq!(largest.bucket_count(), 512);
    assert!(matches!(
        Window::new(0, 30_720_000, 60_000),
        Err(MeterError::BucketCount(513))
    ));
    assert_eq!((window.start_ms(), window.end_ms(), window.bucket_count()), (0, 119_999, 2));
    assert_eq!(window.bucket_of(60_000), Some(1));
    assert_eq!(window.bucket_of(120_000), None);
    assert!(matches!(Window::from_half_open(0, 0, 60_000), Err(MeterError::EmptyWindow)));
    assert!(matches!(Window::from_half_open(0, 120_001, 60_000), Err(MeterError::WindowSpan(120_001))));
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
        if reverse { samples.reverse(); }
        let rotated: Vec<Sample> = samples[rotate..].iter().chain(&samples[..rotate]).cloned().collect();
        let base = classify_samples(&samples)?;
        let rev = classify_samples(&rotated)?;
        prop_assert_eq!(base, rev);
    }

    #[test]
    fn meter_proptest_cbor_roundtrip_both_units(
        bucket_choice in 0u8..3,
        bucket_idx in 0u32..4,
        offset_steps in 0u32..600,
        value in any::<f64>(),
    ) {
        let bucket_ms = match bucket_choice { 0 => 60_000i64, 1 => 300_000, _ => 1_800_000 };
        let start = 1_735_689_600_000i64;
        let count = 4u32;
        let offset_ms = (offset_steps % (bucket_ms / 1000) as u32) * 1000;
        let ts = start + bucket_idx as i64 * bucket_ms + offset_ms as i64;
        let finite_value = if value.is_finite() && value.abs() <= 1.0e15 { value } else { 1.25 };
        let unit = if bucket_choice == 0 { TimestampUnit::Seconds } else { TimestampUnit::Millis };
        let window = Window::new(start, start + count as i64 * bucket_ms, bucket_ms)?;
        let frame = MeterFrame {
            window,
            watermark_ms: start + count as i64 * bucket_ms + 300_000,
            lag_bound_ms: 300_000,
            series: vec![SeriesWire { unit, provenance: complete_provenance(), samples: vec![Sample { timestamp_ms: ts, value: finite_value }] }],
        };
        let decoded = decode_meter(&encode_meter(&frame)?)?;
        prop_assert_eq!(decoded.window.start_ms(), frame.window.start_ms());
        prop_assert_eq!(decoded.window.end_ms(), frame.window.end_ms());
        prop_assert_eq!(decoded.window.bucket_ms(), frame.window.bucket_ms());
        prop_assert_eq!(decoded.series[0].samples[0].timestamp_ms, frame.series[0].samples[0].timestamp_ms);
        prop_assert_eq!(decoded.series[0].samples[0].value.to_bits(), frame.series[0].samples[0].value.to_bits());
        let ev = classify_frame(&decoded)?;
        prop_assert_eq!(ev[0].evidence.present_buckets, 1);
        prop_assert!(ts >= start && ts <= start + count as i64 * bucket_ms);
    }
}
