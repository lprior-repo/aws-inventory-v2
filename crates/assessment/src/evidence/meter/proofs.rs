use super::decision::{bucket_index, classify_code, CODE_ACTIVE, CODE_DELAYED, CODE_IDLE_ZERO, CODE_MISSING, CODE_PARTIAL};
use super::{
    classify_series, decode_meter, MeterError, Sample, SeriesStatus, TimestampUnit, Window,
    TS_ABS_MAX_MS,
};

const FIX_START_MS: i64 = 1_700_000_000_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 900_000;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + FIX_SPAN_MS + 60_000;

const FIXTURE: [u8; 120] = [
    0x85, 0x01, 0x83, 0x1b, 0x00, 0x00, 0x01, 0x8b, 0xcf, 0xe5, 0x68, 0x00, 0x1b, 0x00, 0x00,
    0x01, 0x8b, 0xcf, 0xf3, 0x23, 0xa0, 0x1a, 0x00, 0x04, 0x93, 0xe0, 0x1b, 0x00, 0x00, 0x01,
    0x8b, 0xcf, 0xf4, 0x0e, 0x00, 0x1a, 0x00, 0x04, 0x93, 0xe0, 0x81, 0x82, 0x01, 0x84, 0x82,
    0x1b, 0x00, 0x00, 0x01, 0x8b, 0xcf, 0xe5, 0x68, 0x00, 0xfb, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x82, 0x1b, 0x00, 0x00, 0x01, 0x8b, 0xcf, 0xe9, 0xfb, 0xe0, 0xfb, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x82, 0x1b, 0x00, 0x00, 0x01, 0x8b, 0xcf, 0xee,
    0x8f, 0xc0, 0xfb, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x82, 0x1b, 0x00, 0x00,
    0x01, 0x8b, 0xcf, 0xf3, 0x23, 0xa0, 0xfb, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[kani::proof]
#[kani::unwind(16)]
fn bucket_index_boundary_kernel() {
    let start: i64 = kani::any();
    kani::assume(start >= -TS_ABS_MAX_MS && start <= TS_ABS_MAX_MS - FIX_SPAN_MS);
    let end = start + FIX_SPAN_MS;
    let count: u32 = 4;
    for k in 0..4i64 {
        let ts = start + k * FIX_BUCKET_MS;
        assert_eq!(bucket_index(ts, start, FIX_BUCKET_MS, count), k);
    }
    assert_eq!(bucket_index(start - 1, start, FIX_BUCKET_MS, count), -1);
    assert_eq!(bucket_index(end + FIX_BUCKET_MS, start, FIX_BUCKET_MS, count), -1);
    assert_eq!(bucket_index(start + FIX_BUCKET_MS - 1, start, FIX_BUCKET_MS, count), 0);
    assert_eq!(bucket_index(start + 2 * FIX_BUCKET_MS + 1, start, FIX_BUCKET_MS, count), 2);
    assert_eq!(bucket_index(end, start, FIX_BUCKET_MS, count), 3);
    kani::cover!(bucket_index(start, start, FIX_BUCKET_MS, count) == 0, "start lands bucket zero");
    kani::cover!(bucket_index(end, start, FIX_BUCKET_MS, count) == 3, "end lands bucket three");
    kani::cover!(bucket_index(start - 1, start, FIX_BUCKET_MS, count) == -1, "pre-window rejected");
    kani::cover!(bucket_index(start + 4 * FIX_BUCKET_MS, start, FIX_BUCKET_MS, count) == -1, "post-window rejected");
}

#[kani::proof]
#[kani::unwind(8)]
fn classify_code_kernel_excludes_missing_from_idle() {
    let lagging: bool = kani::any();
    let missing: u32 = kani::any();
    kani::assume(missing <= 4096);
    let present: u32 = kani::any();
    kani::assume(present <= 4096);
    let all_zero: bool = kani::any();
    let code = classify_code(lagging, missing, present, all_zero);
    if lagging {
        assert_eq!(code, CODE_DELAYED);
    }
    if missing > 0 {
        assert_ne!(code, CODE_IDLE_ZERO);
    }
    if !lagging && missing == 0 && all_zero {
        assert_eq!(code, CODE_IDLE_ZERO);
    }
    if !lagging && missing == 0 && present == 0 && !all_zero {
        assert_eq!(code, CODE_ACTIVE);
    }
    kani::cover!(code == CODE_DELAYED, "delayed code reachable");
    kani::cover!(code == CODE_MISSING, "missing code reachable");
    kani::cover!(code == CODE_PARTIAL, "partial code reachable");
    kani::cover!(code == CODE_IDLE_ZERO, "idle code reachable");
    kani::cover!(code == CODE_ACTIVE, "active code reachable");
}

#[kani::proof]
#[kani::unwind(16)]
fn decode_fixture_classifies_complete_zeros_idle() {
    let decoded = decode_meter(&FIXTURE).unwrap();
    assert_eq!(decoded.window.start_ms, FIX_START_MS);
    assert_eq!(decoded.window.end_ms, FIX_START_MS + FIX_SPAN_MS);
    assert_eq!(decoded.window.bucket_ms, FIX_BUCKET_MS);
    assert_eq!(decoded.watermark_ms, FIX_WATERMARK_MS);
    assert_eq!(decoded.lag_bound_ms, 300_000);
    assert_eq!(decoded.series.len(), 1);
    assert_eq!(decoded.series[0].unit, TimestampUnit::Millis);
    assert_eq!(decoded.series[0].samples.len(), 4);
    for (idx, sample) in decoded.series[0].samples.iter().enumerate() {
        assert_eq!(sample.timestamp_ms, FIX_START_MS + idx as i64 * FIX_BUCKET_MS);
        assert_eq!(sample.value, 0.0);
    }
    let evidence = classify_series(
        &decoded.window,
        &decoded.series[0].samples,
        decoded.watermark_ms,
        decoded.lag_bound_ms,
    )
    .unwrap();
    assert_eq!(evidence.status, SeriesStatus::IdleZero);
    assert_eq!(evidence.missing_buckets, 0);
    assert_eq!(evidence.present_buckets, 4);
    assert_eq!(evidence.deduped_duplicates, 0);
    assert_eq!(evidence.conflicting_buckets, 0);

    let mut trailing = FIXTURE;
    trailing.push(0xff);
    assert!(matches!(decode_meter(&trailing), Err(MeterError::TrailingData(_))));

    let mut bad_version = FIXTURE;
    bad_version[1] = 2;
    assert!(matches!(decode_meter(&bad_version), Err(MeterError::Version(2))));

    let mut zero_bucket = FIXTURE;
    zero_bucket[22..26].copy_from_slice(&[0, 0, 0, 0]);
    assert!(matches!(decode_meter(&zero_bucket), Err(MeterError::BucketMs(0))));

    kani::cover!(decoded.series[0].samples[0].value == 0.0, "first fixture sample zero");
    kani::cover!(evidence.status == SeriesStatus::IdleZero, "fixture idle evidence");
}

#[kani::proof]
#[kani::unwind(16)]
fn conflicting_bucket_forces_active_not_idle() {
    let window = Window::new(0, 120_000, 60_000).unwrap();
    let conflict_value: f64 = kani::any();
    kani::assume(conflict_value.is_finite() && conflict_value.abs() <= 1.0e15 && conflict_value != 0.0);
    let samples = [
        Sample { timestamp_ms: 0, value: 0.0 },
        Sample { timestamp_ms: 1_000, value: conflict_value },
        Sample { timestamp_ms: 60_000, value: 0.0 },
        Sample { timestamp_ms: 120_000, value: 0.0 },
    ];
    let evidence = classify_series(&window, &samples, 120_000, 60_000).unwrap();
    assert_eq!(evidence.conflicting_buckets, 1);
    assert_eq!(evidence.status, SeriesStatus::Active);
    assert_ne!(evidence.status, SeriesStatus::IdleZero);
    kani::cover!(evidence.status == SeriesStatus::Active, "conflict forces active");
    kani::cover!(evidence.conflicting_buckets == 1, "exactly one conflict bucket");
}