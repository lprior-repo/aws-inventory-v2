use inventory_assessment::evidence::meter::{
    align_timestamp, classify_frame, classify_series, decode_meter, encode_meter, Sample, SeriesStatus,
    SeriesWire, TimestampUnit, Window, MeterError, MeterFrame, CODE_ACTIVE, CODE_DELAYED,
    CODE_IDLE_ZERO, CODE_MISSING, CODE_PARTIAL, MAX_BUCKETS, TS_ABS_MAX_MS,
};
use proptest::prelude::*;
use std::error::Error;

macro_rules! check {
    ($cond:expr, $($msg:tt)*) => {
        if !$cond {
            return Err(format!(concat!($($msg)*, " (got {:?})"), ($cond)).into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr, $($msg:tt)*) => {
        match (&$left, &$right) {
            (l, r) if l == r => {}
            (l, r) => return Err(format!(concat!($($msg)*, ": left={:?} right={:?}"), l, r).into()),
        }
    };
}

macro_rules! check_ne {
    ($left:expr, $right:expr, $($msg:tt)*) => {
        if $left == $right {
            return Err(format!(concat!($($msg)*, ": values equal {:?}", $left)).into());
        }
    };
}

const FIX_START_MS: i64 = 1_735_689_600_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 900_000;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + FIX_SPAN_MS + 60_000;
const FIX_LAG_MS: i64 = 300_000;

fn fix_window() -> Window {
    Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, FIX_BUCKET_MS).unwrap()
}

fn zero_samples() -> Vec<Sample> {
    (0..4)
        .map(|k| Sample {
            timestamp_ms: FIX_START_MS + FIX_BUCKET_MS * k as i64,
            value: 0.0,
        })
        .collect()
}

fn classify_samples(samples: &[Sample]) -> Result<inventory_assessment::evidence::meter::SeriesEvidence, MeterError> {
    classify_series(&fix_window(), samples, FIX_WATERMARK_MS, FIX_LAG_MS)
}

#[test]
fn meter_active_classification_exact() -> Result<(), Box<dyn Error>> {
    let samples = vec![
        Sample { timestamp_ms: FIX_START_MS, value: 0.25 },
        Sample { timestamp_ms: FIX_START_MS + FIX_BUCKET_MS, value: 3.5 },
        Sample { timestamp_ms: FIX_START_MS + 2 * FIX_BUCKET_MS, value: 1.25 },
        Sample { timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS, value: 0.75 },
    ];
    let ev = classify_samples(&samples)?;
    check_eq!(ev.status, SeriesStatus::Active, "active status");
    check_eq!(ev.expected_buckets, 4, "expected buckets");
    check_eq!(ev.present_buckets, 4, "present buckets");
    check_eq!(ev.missing_buckets, 0, "missing buckets");
    check_eq!(ev.deduped_duplicates, 0, "duplicates");
    check_eq!(ev.conflicting_buckets, 0, "conflicts");
    check_eq!(classify_series(&fix_window(), &samples, FIX_WATERMARK_MS, FIX_LAG_MS).unwrap().status, SeriesStatus::Active, "deterministic");
    Ok(())
}

#[test]
fn meter_idle_zero_classification_exact() -> Result<(), Box<dyn Error>> {
    let samples = zero_samples();
    let ev = classify_samples(&samples)?;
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
    let all_zero = zero_samples();
    let success = classify_series(&fix_window(), &all_zero, FIX_WATERMARK_MS, FIX_LAG_MS)?;
    check_eq!(success.status, SeriesStatus::IdleZero, "baseline success idle");

    let partial_samples = all_zero[..2].to_vec();
    let partial = classify_series(&fix_window(), &partial_samples, FIX_START_MS + 2 * FIX_BUCKET_MS, FIX_LAG_MS)?;
    check_eq!(partial.status, SeriesStatus::Partial, "partial not idle");
    check_eq!(partial.missing_buckets, 2, "partial missing count");
    check_eq!(partial.present_buckets, 2, "partial present count");

    let empty = classify_series(&fix_window(), &[], FIX_WATERMARK_MS, FIX_LAG_MS)?;
    check_eq!(empty.status, SeriesStatus::Missing, "empty missing");
    check_eq!(empty.missing_buckets, 4, "empty missing count");
    check_eq!(empty.present_buckets, 0, "empty present count");

    let nonzero_missing = vec![Sample { timestamp_ms: FIX_START_MS, value: 7.5 }];
    let nm = classify_series(&fix_window(), &nonzero_missing, FIX_START_MS + FIX_BUCKET_MS, FIX_LAG_MS)?;
    check_eq!(nm.status, SeriesStatus::Partial, "nonzero missing partial");
    check_eq!(nm.missing_buckets, 3, "nm missing count");
    check_eq!(nm.present_buckets, 1, "nm present count");

    check_ne!(success.status, SeriesStatus::Missing, "success differs from empty");
    Ok(())
}

#[test]
fn meter_dedup_and_conflict_are_distinct_observable_signals() -> Result<(), Box<dyn Error>> {
    let same_ts_exact = vec![
        Sample { timestamp_ms: FIX_START_MS + 100, value: 0.25 },
        Sample { timestamp_ms: FIX_START_MS + 100, value: 0.25 },
    ];
    let exact = classify_samples(&same_ts_exact)?;
    check_eq!(exact.deduped_duplicates, 1, "exact dup count");
    check_eq!(exact.conflicting_buckets, 0, "exact no conflict");

    let same_bucket_conflict = vec![
        Sample { timestamp_ms: FIX_START_MS + 100, value: 0.25 },
        Sample { timestamp_ms: FIX_START_MS + 200, value: 0.75 },
    ];
    let conflict = classify_samples(&same_bucket_conflict)?;
    check_eq!(conflict.deduped_duplicates, 1, "conflict dup count");
    check_eq!(conflict.conflicting_buckets, 1, "conflict flagged");
    check_eq!(conflict.status, SeriesStatus::Partial, "conflict partial (present<expected)");

    let distinct = zero_samples();
    let clean = classify_samples(&distinct)?;
    check_eq!(clean.deduped_duplicates, 0, "no dup");
    check_eq!(clean.conflicting_buckets, 0, "no conflict");

    check_ne!(exact.deduped_duplicates, clean.deduped_duplicates, "dup observable");
    check_ne!(conflict.conflicting_buckets, exact.conflicting_buckets, "conflict observable");
    Ok(())
}

#[test]
fn meter_dedup_tiebreak_earliest_timestamp_wins() -> Result<(), Box<dyn Error>> {
    let single_bucket_window = Window::new(FIX_START_MS, FIX_START_MS + 299_999, FIX_BUCKET_MS)?;
    check_eq!(single_bucket_window.bucket_count(), 1, "single bucket window");
    let early = Sample { timestamp_ms: FIX_START_MS + 100, value: 0.0 };
    let late = Sample { timestamp_ms: FIX_START_MS + 299_999, value: 0.0 };

    let fresh_watermark = FIX_START_MS + 100 + FIX_LAG_MS;
    let stale_watermark = FIX_START_MS + 299_999 + FIX_LAG_MS + 1;

    let original = vec![early, late];
    let ev_orig = classify_series(&single_bucket_window, &original, fresh_watermark, FIX_LAG_MS)?;
    check_eq!(ev_orig.deduped_duplicates, 1, "tiebreak dup");
    check_eq!(ev_orig.conflicting_buckets, 0, "tiebreak no conflict");
    check_eq!(ev_orig.status, SeriesStatus::IdleZero, "tiebreak fresh idle");
    let ev_orig_stale = classify_series(&single_bucket_window, &original, stale_watermark, FIX_LAG_MS)?;
    check_eq!(ev_orig_stale.status, SeriesStatus::Delayed, "tiebreak stale delayed");

    let permuted = vec![late, early];
    let ev_perm = classify_series(&single_bucket_window, &permuted, fresh_watermark, FIX_LAG_MS)?;
    check_eq!(ev_perm.deduped_duplicates, 1, "permuted dup");
    check_eq!(ev_perm.status, SeriesStatus::IdleZero, "permuted fresh idle");
    let ev_perm_stale = classify_series(&single_bucket_window, &permuted, stale_watermark, FIX_LAG_MS)?;
    check_eq!(ev_perm_stale.status, SeriesStatus::Delayed, "permuted stale delayed");

    check_eq!(ev_orig.deduped_duplicates, ev_perm.deduped_duplicates, "order independent dup");
    check_eq!(ev_orig.status, ev_perm.status, "order independent status fresh");
    check_eq!(ev_orig_stale.status, ev_perm_stale.status, "order independent status stale");
    Ok(())
}

#[test]
fn meter_nonzero_duplicate_flips_idle_to_active() -> Result<(), Box<dyn Error>> {
    let samples = vec![
        Sample { timestamp_ms: FIX_START_MS, value: 0.0 },
        Sample { timestamp_ms: FIX_START_MS + FIX_BUCKET_MS, value: 3.0 },
        Sample { timestamp_ms: FIX_START_MS + FIX_BUCKET_MS, value: 3.0 },
        Sample { timestamp_ms: FIX_START_MS + 2 * FIX_BUCKET_MS, value: 0.0 },
        Sample { timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS, value: 0.0 },
    ];
    let ev = classify_samples(&samples)?;
    check_eq!(ev.status, SeriesStatus::Active, "nonzero duplicate active not idle");
    check_eq!(ev.deduped_duplicates, 1, "genuine duplicate counted");
    check_eq!(ev.conflicting_buckets, 0, "same value no conflict");
    check_eq!(ev.present_buckets, 4, "all buckets present");
    check_eq!(ev.missing_buckets, 0, "no missing");
    Ok(())
}

#[test]
fn meter_lag_boundary_uses_inequality_exactly() -> Result<(), Box<dyn Error>> {
    let samples = zero_samples();
    let latest = FIX_START_MS + 3 * FIX_BUCKET_MS;
    let fresh = classify_series(&fix_window(), &samples, latest + FIX_LAG_MS, FIX_LAG_MS)?;
    check_eq!(fresh.status, SeriesStatus::IdleZero, "boundary equality not delayed");
    let over = classify_series(&fix_window(), &samples, latest + FIX_LAG_MS + 1, FIX_LAG_MS)?;
    check_eq!(over.status, SeriesStatus::Delayed, "one past boundary delayed");
    check_ne!(fresh.status, over.status, "boundary observable");
    Ok(())
}

#[test]
fn meter_window_and_value_bounds_reject() -> Result<(), Box<dyn Error>> {
    let rev = Window::new(FIX_START_MS + FIX_SPAN_MS, FIX_START_MS, FIX_BUCKET_MS);
    match rev {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, -FIX_SPAN_MS, "reversed span exact"),
        other => return Err(format!("reversed expected WindowSpan, got {:?}", other).into()),
    }

    let huge_span = Window::new(0, 700_000_000_000, FIX_BUCKET_MS);
    match huge_span {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, 700_000_000_000, "span bound exact"),
        other => return Err(format!("huge span expected WindowSpan, got {:?}", other).into()),
    }

    let too_many = Window::new(0, 604_800_000, 60_000);
    match too_many {
        Err(MeterError::BucketCount(n)) => check_eq!(n, 10_081, "bucket count exact"),
        other => return Err(format!("bucket count expected, got {:?}", other).into()),
    }

    let bad_bucket = Window::new(FIX_START_MS, FIX_START_MS + FIX_SPAN_MS, 0);
    match bad_bucket {
        Err(MeterError::BucketMs(0)) => {}
        other => return Err(format!("bucket ms expected 0, got {:?}", other).into()),
    }

    let big_value = vec![Sample { timestamp_ms: FIX_START_MS, value: 1.0e15 + 1.0 }];
    match classify_samples(&big_value) {
        Err(MeterError::ValueRange(v)) => check_eq!(v, 1.0e15 + 1.0, "value range exact"),
        other => return Err(format!("value range expected, got {:?}", other).into()),
    }

    let nan_value = vec![Sample { timestamp_ms: FIX_START_MS, value: f64::NAN }];
    match classify_samples(&nan_value) {
        Err(MeterError::ValueRange(v)) => check!(!v.is_finite(), "nan flagged"),
        other => return Err(format!("nan expected ValueRange, got {:?}", other).into()),
    }

    let after_end = vec![Sample { timestamp_ms: FIX_START_MS + FIX_SPAN_MS + 1, value: 1.0 }];
    match classify_samples(&after_end) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => return Err(format!("after end expected SampleOutsideWindow, got {:?}", other).into()),
    }

    let before_start = vec![Sample { timestamp_ms: FIX_START_MS - 1, value: 1.0 }];
    match classify_samples(&before_start) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => return Err(format!("before start expected SampleOutsideWindow, got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_seconds_roundtrip_is_exact_and_misaligned_rejects() -> Result<(), Box<dyn Error>> {
    let start_seconds: i64 = 1_735_689_600;
    let bucket_seconds: i64 = 300;
    let frame = MeterFrame {
        window: Window::new(start_seconds * 1_000, start_seconds * 1_000 + 900_000, 300_000)?,
        watermark_ms: start_seconds * 1_000 + 960_000,
        lag_bound_ms: 300_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Seconds,
            samples: vec![
                Sample { timestamp_ms: start_seconds * 1_000, value: 1.5 },
                Sample { timestamp_ms: start_seconds * 1_000 + 300_000, value: 2.5 },
                Sample { timestamp_ms: start_seconds * 1_000 + 600_000, value: 3.5 },
                Sample { timestamp_ms: start_seconds * 1_000 + 900_000, value: 4.5 },
            ],
        }],
    };
    let bytes = encode_meter(&frame)?;
    check_eq!(bytes[0], 0x85, "frame array tag");
    let decoded = decode_meter(&bytes)?;
    check_eq!(decoded, frame, "seconds roundtrip exact");
    for (orig, dec) in frame.series[0].samples.iter().zip(decoded.series[0].samples.iter()) {
        check_eq!(dec.timestamp_ms, orig.timestamp_ms, "sample ms exact");
        check_eq!(dec.timestamp_ms % 1_000, 0, "aligned millis");
    }

    let misaligned = MeterFrame {
        window: frame.window.clone(),
        watermark_ms: frame.watermark_ms,
        lag_bound_ms: frame.lag_bound_ms,
        series: vec![SeriesWire {
            unit: TimestampUnit::Seconds,
            samples: vec![Sample { timestamp_ms: FIX_START_MS + 1_500, value: 9.0 }],
        }],
    };
    match encode_meter(&misaligned) {
        Err(MeterError::SecondsNotAligned(ts)) => check_eq!(ts, FIX_START_MS + 1_500, "misaligned exact"),
        other => return Err(format!("expected SecondsNotAligned, got {:?}", other).into()),
    }

    let millis_frame = MeterFrame {
        window: fix_window(),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: vec![SeriesWire { unit: TimestampUnit::Millis, samples: zero_samples() }],
    };
    let m_bytes = encode_meter(&millis_frame)?;
    let m_decoded = decode_meter(&m_bytes)?;
    check_eq!(m_decoded, millis_frame, "millis identity roundtrip");
    Ok(())
}

#[test]
fn meter_cbor_rejects_malformed_frames_and_trailing_data() -> Result<(), Box<dyn Error>> {
    let frame = MeterFrame {
        window: fix_window(),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: vec![SeriesWire { unit: TimestampUnit::Millis, samples: zero_samples() }],
    };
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
    bad_version[1] = 0x02;
    match decode_meter(&bad_version) {
        Err(MeterError::Version(2)) => {}
        other => return Err(format!("version expected 2, got {:?}", other).into()),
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
        Err(MeterError::TrailingData(pos)) => check!(pos <= trailing.len(), "trailing pos sane"),
        other => return Err(format!("trailing expected TrailingData, got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_unknown_unit_byte_rejected() -> Result<(), Box<dyn Error>> {
    let frame = MeterFrame {
        window: fix_window(),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: vec![SeriesWire { unit: TimestampUnit::Millis, samples: zero_samples() }],
    };
    let mut bytes = encode_meter(&frame)?;
    let unit_pos = bytes
        .windows(2)
        .position(|w| w == [0x82, UNIT_MILLIS_BYTE])
        .ok_or("unit byte not found")?;
    bytes[unit_pos + 1] = 7;
    match decode_meter(&bytes) {
        Err(MeterError::UnknownUnit(7)) => {}
        other => return Err(format!("expected UnknownUnit(7), got {:?}", other).into()),
    }
    Ok(())
}

const UNIT_MILLIS_BYTE: u8 = 1;

#[test]
fn meter_series_and_point_count_bounds_reject() -> Result<(), Box<dyn Error>> {
    let mut many_series = Vec::with_capacity(65);
    for _ in 0..65 {
        many_series.push(SeriesWire { unit: TimestampUnit::Millis, samples: vec![] });
    }
    let frame = MeterFrame {
        window: fix_window(),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: many_series,
    };
    match classify_frame(&frame) {
        Err(MeterError::SeriesCount(65)) => {}
        other => return Err(format!("series count expected 65, got {:?}", other).into()),
    }
    let decoded_series = decode_meter(&encode_meter(&frame)?);
    match decoded_series {
        Err(MeterError::SeriesCount(65)) => {}
        other => return Err(format!("decode series count expected 65, got {:?}", other).into()),
    }

    let mut many_points = Vec::with_capacity(513);
    for k in 0..513usize {
        many_points.push(Sample { timestamp_ms: FIX_START_MS + (k as i64 % 4) * FIX_BUCKET_MS, value: k as f64 });
    }
    match classify_samples(&many_points) {
        Err(MeterError::PointCount(513)) => {}
        other => return Err(format!("point count expected 513, got {:?}", other).into()),
    }

    let point_frame = MeterFrame {
        window: fix_window(),
        watermark_ms: FIX_WATERMARK_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: vec![SeriesWire { unit: TimestampUnit::Millis, samples: many_points }],
    };
    match decode_meter(&encode_meter(&point_frame)?) {
        Err(MeterError::PointCount(513)) => {}
        other => return Err(format!("decode point count expected 513, got {:?}", other).into()),
    }
    Ok(())
}

#[test]
fn meter_extreme_timestamp_no_panic() -> Result<(), Box<dyn Error>> {
    let extreme_start: i64 = -TS_ABS_MAX_MS;
    let extreme_end = extreme_start + 604_800_000;
    let w = Window::new(extreme_start, extreme_end, 86_400_000)?;
    check_eq!(w.bucket_count(), 8, "extreme bucket count");

    let in_range = vec![
        Sample { timestamp_ms: extreme_start, value: 1.0 },
        Sample { timestamp_ms: extreme_start + 86_400_000 * 3, value: 2.0 },
        Sample { timestamp_ms: extreme_end, value: 3.0 },
    ];
    let ev = classify_series(&w, &in_range, extreme_end, 86_400_000)?;
    check!(ev.present_buckets <= 8, "present bounded");

    let max_ts = vec![Sample { timestamp_ms: i64::MAX, value: 1.0 }];
    match classify_series(&w, &max_ts, extreme_end, 86_400_000) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => return Err(format!("i64::MAX expected SampleOutsideWindow, got {:?}", other).into()),
    }

    let min_ts = vec![Sample { timestamp_ms: i64::MIN, value: 1.0 }];
    match classify_series(&w, &min_ts, extreme_end, 86_400_000) {
        Err(MeterError::SampleOutsideWindow) => {}
        other => return Err(format!("i64::MIN expected SampleOutsideWindow, got {:?}", other).into()),
    }

    let neg_offset = inventory_assessment::evidence::meter::decision::bucket_index(extreme_start - 1, extreme_start, 86_400_000, 8);
    check_eq!(neg_offset, -1, "negative offset yields -1");
    Ok(())
}

#[test]
fn meter_classification_code_matrix_exact() -> Result<(), Box<dyn Error>> {
    check_eq!(classify_code(true, 0, 4, false), CODE_DELAYED, "lagging code");
    check_eq!(classify_code(false, 4, 0, true), CODE_MISSING, "missing code");
    check_eq!(classify_code(false, 2, 2, false), CODE_PARTIAL, "partial code");
    check_eq!(classify_code(false, 0, 4, true), CODE_IDLE_ZERO, "idle code");
    check_eq!(classify_code(false, 0, 4, false), CODE_ACTIVE, "active code");
    check_ne!(CODE_IDLE_ZERO, CODE_ACTIVE, "idle differs active");
    check_eq!(classify_code(true, 3, 1, false), CODE_DELAYED, "lagging overrides missing");
    check_eq!(classify_code(false, 1, 0, true), CODE_MISSING, "present==0 missing");
    Ok(())
}

proptest! {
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
        prop_assert_eq!(base.status, rev.status);
        prop_assert_eq!(base.expected_buckets, rev.expected_buckets);
        prop_assert_eq!(base.present_buckets, rev.present_buckets);
        prop_assert_eq!(base.missing_buckets, rev.missing_buckets);
        prop_assert_eq!(base.deduped_duplicates, rev.deduped_duplicates);
        prop_assert_eq!(base.conflicting_buckets, rev.conflicting_buckets);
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
            series: vec![SeriesWire { unit, samples: vec![Sample { timestamp_ms: ts, value: finite_value }] }],
        };
        let bytes = encode_meter(&frame)?;
        let decoded = decode_meter(&bytes)?;
        prop_assert_eq!(decoded.window.start_ms(), frame.window.start_ms());
        prop_assert_eq!(decoded.window.end_ms(), frame.window.end_ms());
        prop_assert_eq!(decoded.window.bucket_ms(), frame.window.bucket_ms());
        prop_assert_eq!(decoded.series[0].samples[0].timestamp_ms, frame.series[0].samples[0].timestamp_ms);
        prop_assert_eq!(decoded.series[0].samples[0].value.to_bits(), frame.series[0].samples[0].value.to_bits());
        let ev = classify_frame(&decoded)?;
        prop_assert_eq!(ev[0].present_buckets, 1);
        prop_assert!(ts >= start && ts <= start + count as i64 * bucket_ms);
    }
}