#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::meter::publication::{
    IdlePublication, PublicationError, PublishedIdleRow,
};
use inventory_assessment::evidence::meter::{
    CBOR_VERSION, MeterError, MeterFrame, MetricUnit, ResourceEligibility, ResourceScope, Sample,
    SampleOrigin, SeriesEvidence, SeriesProvenance, SeriesStatus, SeriesWire, SourceCompleteness,
    TS_ABS_MAX_MS, TimestampUnit, Window, align_timestamp, bucket_index, classify_frame,
    decode_meter, encode_meter,
};

use std::borrow::Cow;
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

#[path = "meter/publication.rs"]
mod publication;

const FIX_START_MS: i64 = 1_735_689_600_000;
const FIX_BUCKET_MS: i64 = 300_000;
const FIX_SPAN_MS: i64 = 1_199_999;
const FIX_WATERMARK_MS: i64 = FIX_START_MS + 1_200_000;
const FIX_LAG_MS: i64 = 300_000;
const FIX_METRIC_ORIGIN: SampleOrigin = SampleOrigin::CloudWatchMetric {
    requested_start_ms: FIX_START_MS,
    requested_at_ms: FIX_WATERMARK_MS,
};
const FIX_METRIC_WIRE_ORIGIN: &[i64] = &[3, FIX_START_MS, FIX_WATERMARK_MS];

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
    fixture_provenance("cloudwatch:GetMetricData", FIX_METRIC_ORIGIN)
}

fn generic_provenance() -> SeriesProvenance {
    fixture_provenance("local:measurement", SampleOrigin::Observed)
}

fn fixture_provenance(source_id: &str, origin: SampleOrigin) -> SeriesProvenance {
    SeriesProvenance {
        source_id: source_id.to_owned(),
        source_evidence_id: "response-1".to_owned(),
        origin,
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
            provenance: generic_provenance(),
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
        (
            late.evidence.status,
            late.evidence.present_buckets,
            late.evidence.deduped_duplicates
        ),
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
    let prefix = [0x85, CBOR_VERSION, 0x83, 0, 0, 0x19, 0xea, 0x60, 0, 0];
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
    check_eq!(ev.status, SeriesStatus::Active, "active status");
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
    let success_frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: all_zero.clone(),
    }])?;
    let success_rows = classify_frame(&success_frame)?;
    let [success_row] = success_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    let success = success_row.evidence;
    check_eq!(
        success.status,
        SeriesStatus::IdleZero,
        "baseline success idle"
    );

    let partial_samples = all_zero[..2].to_vec();
    let mut partial_frame = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: partial_samples,
    }])?;
    partial_frame.watermark_ms = FIX_START_MS + 2 * FIX_BUCKET_MS;
    assert_eq!(
        partial_frame.series[0].provenance,
        success_frame.series[0].provenance
    );
    let partial_rows = classify_frame(&partial_frame)?;
    let [partial_row] = partial_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    let partial = partial_row.evidence;
    check_eq!(partial.status, SeriesStatus::Partial, "partial not idle");
    check_eq!(partial.missing_buckets, 2, "partial missing count");
    check_eq!(partial.present_buckets, 2, "partial present count");

    let encoded_partial = encode_meter(&partial_frame)?;
    let decoded_partial = decode_meter(&encoded_partial)?;
    let encoded_rows = classify_frame(&decoded_partial)?;
    let [encoded_row] = encoded_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    check_eq!(
        encoded_row.evidence.status,
        SeriesStatus::Partial,
        "encoded partial"
    );
    check_eq!(
        encoded_row.evidence.missing_buckets,
        2,
        "encoded missing count"
    );
    check_eq!(
        encoded_row.evidence.present_buckets,
        2,
        "encoded present count"
    );
    check_eq!(
        encoded_row.provenance,
        &success_frame.series[0].provenance,
        "encoded provenance preserved"
    );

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
fn idle_publication_rejects_missing_points_and_recovers_with_exact_oracle()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    }])?;
    let mut adverse_series = SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: zero_samples(),
    };
    adverse_series
        .samples
        .retain(|sample| sample.timestamp_ms != FIX_START_MS + FIX_BUCKET_MS);
    let adverse = fixture_frame(vec![adverse_series])?;
    assert_eq!(adverse.series[0].provenance, accepted.series[0].provenance);
    let partial_rows = classify_frame(&adverse)?;
    let [partial_row] = partial_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(partial_row.evidence.status, SeriesStatus::Partial);
    assert_eq!(partial_row.evidence.missing_buckets, 1);
    assert_eq!(partial_row.evidence.present_buckets, 3);
    assert_eq!(partial_row.provenance, &accepted.series[0].provenance);

    let adverse_bytes = encode_meter(&adverse)?;
    let decoded_adverse = decode_meter(&adverse_bytes)?;
    let encoded_partial_rows = classify_frame(&decoded_adverse)?;
    let [encoded_partial_row] = encoded_partial_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(encoded_partial_row.evidence.status, SeriesStatus::Partial);
    assert_eq!(encoded_partial_row.evidence.missing_buckets, 1);
    assert_eq!(encoded_partial_row.evidence.present_buckets, 3);
    assert_eq!(
        encoded_partial_row.provenance,
        &accepted.series[0].provenance
    );

    let recovered = fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: SeriesProvenance {
            source_evidence_id: "recovered-idle".to_owned(),
            ..complete_provenance()
        },
        samples: zero_samples(),
    }])?;
    let expected = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 4,
        present_buckets: 4,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    let mut publication = IdlePublication::default();
    let [accepted_row] = publication.replace(&accepted)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(accepted_row.evidence, expected);
    assert_eq!(
        accepted_row.provenance.as_ref(),
        &accepted.series[0].provenance
    );

    assert!(matches!(
        publication.replace(&adverse),
        Err(PublicationError::WatermarkConflict {
            watermark_ms: FIX_WATERMARK_MS
        })
    ));
    assert!(publication.current_rows().is_empty());
    let [committed_row] = publication.committed_rows() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(committed_row.evidence, expected);
    assert_eq!(committed_row.provenance.source_evidence_id, "response-1");

    assert_eq!(publication.replace(&accepted)?.len(), 1);
    let [replayed_row] = publication.current_rows() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(replayed_row.evidence, expected);
    assert!(matches!(
        publication.replace_bytes(&adverse_bytes),
        Err(PublicationError::WatermarkConflict {
            watermark_ms: FIX_WATERMARK_MS
        })
    ));
    assert!(publication.current_rows().is_empty());
    let [next_committed_row] = publication.committed_rows() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(next_committed_row.evidence, expected);
    assert_eq!(
        next_committed_row.provenance.source_evidence_id,
        "response-1"
    );

    let mut inner_recovered = recovered;
    inner_recovered.watermark_ms = FIX_WATERMARK_MS + 1;
    let [recovered_row] = publication.replace(&inner_recovered)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(recovered_row.evidence, expected);
    assert_eq!(
        recovered_row.provenance.as_ref(),
        &inner_recovered.series[0].provenance
    );
    assert_eq!(publication.current_rows(), publication.committed_rows());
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
fn meter_dedup_order_independent_and_complete_lag_uses_window_close() -> Result<(), Box<dyn Error>>
{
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

    let fresh_watermark = FIX_START_MS + FIX_BUCKET_MS + FIX_LAG_MS;
    let stale_watermark = fresh_watermark + 1;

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
        "fresh idle through the closing lag allowance"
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
    let close = FIX_START_MS + FIX_SPAN_MS + 1;
    let fresh = classify_series(&window, &samples, close + FIX_LAG_MS, FIX_LAG_MS)?;
    check_eq!(
        fresh.status,
        SeriesStatus::IdleZero,
        "boundary equality not delayed"
    );
    let over = classify_series(&window, &samples, close + FIX_LAG_MS + 1, FIX_LAG_MS)?;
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
fn meter_window_and_value_bounds_reject() -> Result<(), Box<dyn Error>> {
    match Window::new(FIX_START_MS + FIX_SPAN_MS, FIX_START_MS, FIX_BUCKET_MS) {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, -FIX_SPAN_MS, "reversed span exact"),
        other => return Err(format!("reversed expected WindowSpan, got {:?}", other).into()),
    }

    match Window::new(0, 700_000_000_000, FIX_BUCKET_MS) {
        Err(MeterError::WindowSpan(span)) => check_eq!(span, 700_000_000_000, "span bound exact"),
        other => return Err(format!("huge span expected WindowSpan, got {:?}", other).into()),
    }

    let last_closable = TS_ABS_MAX_MS - 1;
    let upper = Window::new(last_closable - 604_800_000, last_closable, 86_400_000)?;
    check_eq!(
        upper.bucket_of(last_closable),
        Some(7),
        "inclusive upper endpoint"
    );
    check_eq!(
        upper.bucket_of(TS_ABS_MAX_MS),
        None,
        "past inclusive endpoint"
    );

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
fn idle_zero_requires_a_closed_window() -> Result<(), Box<dyn Error>> {
    let closure_ms = FIX_START_MS + 1_000;
    let window = Window::from_half_open(FIX_START_MS, closure_ms, 1_000)?;
    let frame_at = |watermark_ms| MeterFrame {
        window: window.clone(),
        watermark_ms,
        lag_bound_ms: 1_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: generic_provenance(),
            samples: vec![Sample {
                timestamp_ms: FIX_START_MS,
                value: 0.0,
            }],
        }],
    };
    let before = decode_meter(&encode_meter(&frame_at(closure_ms - 1))?)?;
    let open_rows = classify_frame(&before)?;
    let [open_row] = open_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(open_row.evidence.status, SeriesStatus::Partial);
    assert_eq!(
        (
            open_row.evidence.expected_buckets,
            open_row.evidence.present_buckets,
            open_row.evidence.missing_buckets,
        ),
        (1, 1, 0)
    );
    let mut publication = IdlePublication::default();
    assert!(publication.replace(&before)?.is_empty());
    assert!(publication.current_rows().is_empty());
    assert!(publication.committed_rows().is_empty());

    let closed = frame_at(closure_ms);
    let decoded = decode_meter(&encode_meter(&closed)?)?;
    let closed_rows = classify_frame(&decoded)?;
    let [closed_row] = closed_rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(
        closed_row.evidence,
        SeriesEvidence {
            status: SeriesStatus::IdleZero,
            expected_buckets: 1,
            present_buckets: 1,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        }
    );
    assert_eq!(closed_row.provenance, &closed.series[0].provenance);
    let [published] = publication.replace(&decoded)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(published.evidence, closed_row.evidence);
    assert_eq!(published.provenance.as_ref(), closed_row.provenance);
    assert_eq!(publication.current_rows(), publication.committed_rows());
    Ok(())
}

#[test]
fn meter_clock_bounds_accept_limits_and_reject_out_of_range_values() -> Result<(), Box<dyn Error>> {
    let valid_lower = MeterFrame {
        watermark_ms: -TS_ABS_MAX_MS,
        lag_bound_ms: 0,
        ..fixture_frame(vec![])?
    };
    let valid_upper = MeterFrame {
        watermark_ms: TS_ABS_MAX_MS,
        lag_bound_ms: inventory_assessment::evidence::meter::LAG_BOUND_MS_MAX,
        ..fixture_frame(vec![])?
    };
    for frame in [valid_lower, valid_upper] {
        assert!(classify_frame(&frame)?.is_empty());
        assert_eq!(decode_meter(&encode_meter(&frame)?)?, frame);
    }

    for watermark_ms in [-TS_ABS_MAX_MS - 1, TS_ABS_MAX_MS + 1] {
        let frame = MeterFrame {
            watermark_ms,
            series: Vec::new(),
            ..fixture_frame(vec![])?
        };
        assert!(matches!(
            classify_frame(&frame),
            Err(MeterError::WatermarkRange(value)) if value == watermark_ms
        ));
        assert!(matches!(
            encode_meter(&frame),
            Err(MeterError::WatermarkRange(value)) if value == watermark_ms
        ));
    }
    let encoded = encode_meter(&fixture_frame(vec![])?)?;
    let mut out_of_range_watermark = encoded.clone();
    let watermark_offset = out_of_range_watermark
        .windows(9)
        .position(|bytes| bytes[0] == 0x1b && bytes[1..] == FIX_WATERMARK_MS.to_be_bytes())
        .ok_or("encoded watermark not found")?;
    out_of_range_watermark[watermark_offset + 1..watermark_offset + 9]
        .copy_from_slice(&(TS_ABS_MAX_MS + 1).to_be_bytes());
    assert!(matches!(
        decode_meter(&out_of_range_watermark),
        Err(MeterError::WatermarkRange(value)) if value == TS_ABS_MAX_MS + 1
    ));

    let lower_watermark = MeterFrame {
        watermark_ms: -TS_ABS_MAX_MS,
        ..fixture_frame(vec![])?
    };
    let mut below_range_watermark = encode_meter(&lower_watermark)?;
    let lower_offset = below_range_watermark
        .windows(9)
        .position(|bytes| bytes[0] == 0x3b && bytes[1..] == (TS_ABS_MAX_MS - 1).to_be_bytes())
        .ok_or("encoded lower watermark not found")?;
    below_range_watermark[lower_offset + 1..lower_offset + 9]
        .copy_from_slice(&TS_ABS_MAX_MS.to_be_bytes());
    assert!(matches!(
        decode_meter(&below_range_watermark),
        Err(MeterError::WatermarkRange(value)) if value == -TS_ABS_MAX_MS - 1
    ));

    let mut out_of_range_lag = encoded.clone();
    let lag_bytes = u32::try_from(FIX_LAG_MS)?.to_be_bytes();
    let lag_offset = out_of_range_lag
        .windows(5)
        .enumerate()
        .filter(|(_, bytes)| bytes[0] == 0x1a && bytes[1..] == lag_bytes)
        .nth(1)
        .map(|(offset, _)| offset)
        .ok_or("encoded lag bound not found")?;
    let invalid_lag_bytes =
        u32::try_from(inventory_assessment::evidence::meter::LAG_BOUND_MS_MAX + 1)?.to_be_bytes();
    out_of_range_lag[lag_offset + 1..lag_offset + 5].copy_from_slice(&invalid_lag_bytes);
    assert!(matches!(
        decode_meter(&out_of_range_lag),
        Err(MeterError::LagBound(value))
            if value == inventory_assessment::evidence::meter::LAG_BOUND_MS_MAX + 1
    ));

    for lag_bound_ms in [
        -1,
        inventory_assessment::evidence::meter::LAG_BOUND_MS_MAX + 1,
    ] {
        let frame = MeterFrame {
            lag_bound_ms,
            series: Vec::new(),
            ..fixture_frame(vec![])?
        };
        assert!(matches!(
            classify_frame(&frame),
            Err(MeterError::LagBound(value)) if value == lag_bound_ms
        ));
        assert!(matches!(
            encode_meter(&frame),
            Err(MeterError::LagBound(value)) if value == lag_bound_ms
        ));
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

    let mut old_version = base.clone();
    old_version[1] = 0x02;
    match decode_meter(&old_version) {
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

fn zero_series_wire(frame: &MeterFrame, origin_fields: &[i64]) -> Result<Vec<u8>, Box<dyn Error>> {
    let [series] = frame.series.as_slice() else {
        return Err("expected one millis series".into());
    };
    assert_eq!(series.unit, TimestampUnit::Millis);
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
        .u8(1)?
        .array(u64::try_from(series.samples.len())?)?;
    for sample in &series.samples {
        encoder
            .array(2)?
            .i64(sample.timestamp_ms)?
            .f64(sample.value)?;
    }
    encoder
        .array(if origin_fields.is_empty() { 6 } else { 7 })?
        .str(&series.provenance.source_id)?
        .str(&series.provenance.source_evidence_id)?;
    if !origin_fields.is_empty() {
        encoder.array(u64::try_from(origin_fields.len())?)?;
        for &field in origin_fields {
            encoder.i64(field)?;
        }
    }
    encoder
        .u8(0)?
        .array(2)?
        .u8(0)?
        .str("resource-1")?
        .array(1)?
        .u8(0)?
        .array(1)?
        .u8(0)?;
    Ok(encoder.into_writer())
}

fn fixed_zero_metric(origin: SampleOrigin) -> Result<MeterFrame, MeterError> {
    fixture_frame(vec![SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: fixture_provenance("cloudwatch:GetMetricData", origin),
        samples: zero_samples(),
    }])
}

#[test]
fn cloudwatch_fill_and_unknown_zeros_do_not_publish_as_metric_observations()
-> Result<(), Box<dyn Error>> {
    let trusted = fixed_zero_metric(FIX_METRIC_ORIGIN)?;
    let trusted_wire = zero_series_wire(&trusted, FIX_METRIC_WIRE_ORIGIN)?;
    assert_eq!(encode_meter(&trusted)?, trusted_wire);
    assert_eq!(decode_meter(&trusted_wire)?, trusted);
    let [trusted_series] = trusted.series.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    let trusted_evidence = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 4,
        present_buckets: 4,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    let trusted_row = [PublishedIdleRow {
        series_index: 0,
        timestamp_unit: TimestampUnit::Millis,
        provenance: Cow::Borrowed(&trusted_series.provenance),
        evidence: trusted_evidence,
    }];

    for (origin, tag, case) in [
        (SampleOrigin::Derived, 1, "FILL(m, 0)"),
        (SampleOrigin::Unknown, 2, "unknown origin"),
    ] {
        let unverified = fixed_zero_metric(origin)?;
        let unverified_wire = zero_series_wire(&unverified, &[tag])?;
        assert_eq!(encode_meter(&unverified)?, unverified_wire);
        let decoded = decode_meter(&unverified_wire)?;
        assert_eq!(decoded, unverified);
        let [series] = unverified.series.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        let expected = SeriesEvidence {
            status: SeriesStatus::Unverified,
            ..trusted_evidence
        };
        for candidate in [&unverified, &decoded] {
            let rows = classify_frame(candidate)?;
            let [row] = rows.as_slice() else {
                return Err(MeterError::Malformed.into());
            };
            assert_eq!(row.evidence, expected, "{case}");
            assert_eq!(row.provenance, &series.provenance);
        }
        assert_unverified_replay(
            &trusted,
            &trusted_wire,
            &unverified,
            &unverified_wire,
            &trusted_row,
        )?;
    }
    Ok(())
}

fn assert_unverified_replay<'frame>(
    trusted: &'frame MeterFrame,
    trusted_wire: &[u8],
    unverified: &'frame MeterFrame,
    unverified_wire: &[u8],
    trusted_row: &[PublishedIdleRow<'frame>],
) -> Result<(), Box<dyn Error>> {
    let mut publication = IdlePublication::default();
    assert_eq!(publication.replace_bytes(trusted_wire)?, trusted_row);
    for encoded in [false, true] {
        let result = if encoded {
            publication.replace_bytes(unverified_wire)
        } else {
            publication.replace(unverified)
        };
        assert!(matches!(
            result,
            Err(PublicationError::WatermarkConflict { watermark_ms }) if watermark_ms == trusted.watermark_ms
        ));
        assert_idle_history(&publication, trusted, trusted_row)?;
        let replayed = if encoded {
            publication.replace(trusted)?
        } else {
            publication.replace_bytes(trusted_wire)?
        };
        assert_eq!(replayed, trusted_row);
        assert_eq!(publication.current_rows(), trusted_row);

        let mut fresh = IdlePublication::default();
        let rows = if encoded {
            fresh.replace_bytes(unverified_wire)?
        } else {
            fresh.replace(unverified)?
        };
        assert!(rows.is_empty());
        assert!(fresh.current_rows().is_empty());
        assert!(fresh.committed_rows().is_empty());
    }
    Ok(())
}

fn assert_rejection_preserves_idle(
    accepted: &MeterFrame,
    rejected: &MeterFrame,
    rejected_wire: &[u8],
    direct_error: impl Fn(&MeterError) -> bool,
    wire_error: impl Fn(&MeterError) -> bool,
) -> Result<(), Box<dyn Error>> {
    assert!(matches!(classify_frame(rejected), Err(error) if direct_error(&error)));
    assert!(matches!(encode_meter(rejected), Err(error) if direct_error(&error)));
    assert!(matches!(decode_meter(rejected_wire), Err(error) if wire_error(&error)));

    let accepted_wire = encode_meter(accepted)?;
    let mut publication = IdlePublication::default();
    let [series] = accepted.series.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    let [row] = publication.replace(accepted)? else {
        return Err("expected one prior idle row".into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(row.provenance.as_ref(), &series.provenance);
    let prior = [row.clone()];

    assert!(matches!(
        publication.replace(rejected),
        Err(PublicationError::Meter(error)) if direct_error(&error)
    ));
    assert_idle_history(&publication, accepted, &prior)?;
    assert_eq!(publication.replace_bytes(&accepted_wire)?, prior.as_slice());

    assert!(matches!(
        publication.replace_bytes(rejected_wire),
        Err(PublicationError::Meter(error)) if wire_error(&error)
    ));
    assert_idle_history(&publication, accepted, &prior)?;
    assert_eq!(publication.replace(accepted)?, prior.as_slice());
    assert_eq!(publication.current_rows(), prior.as_slice());
    Ok(())
}

fn assert_idle_history(
    publication: &IdlePublication<'_>,
    accepted: &MeterFrame,
    prior: &[PublishedIdleRow<'_>],
) -> Result<(), Box<dyn Error>> {
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior);
    let period = publication
        .committed_period()
        .ok_or("lost committed period")?;
    assert_eq!(period.window, accepted.window);
    assert_eq!(period.watermark_ms, accepted.watermark_ms);
    assert_eq!(period.lag_bound_ms, accepted.lag_bound_ms);
    Ok(())
}

#[test]
fn cloudwatch_raw_observed_and_absent_origin_are_not_inferred_as_metric_observations()
-> Result<(), Box<dyn Error>> {
    let accepted = fixed_zero_metric(FIX_METRIC_ORIGIN)?;
    let mut rejected = fixed_zero_metric(SampleOrigin::Observed)?;
    let raw_wire = zero_series_wire(&rejected, &[0])?;
    let invalid = |error: &MeterError| matches!(error, MeterError::InvalidProvenance);
    assert_rejection_preserves_idle(&accepted, &rejected, &raw_wire, invalid, invalid)?;

    let originless = zero_series_wire(&rejected, &[])?;
    assert!(matches!(
        decode_meter(&originless),
        Err(MeterError::Malformed)
    ));

    let [series] = rejected.series.as_mut_slice() else {
        return Err(MeterError::Malformed.into());
    };
    series.provenance = generic_provenance();
    let local_wire = zero_series_wire(&rejected, &[0])?;
    assert_eq!(encode_meter(&rejected)?, local_wire);
    let mut publication = IdlePublication::default();
    let [row] = publication.replace_bytes(&local_wire)? else {
        return Err("expected observed non-CloudWatch zeros to publish".into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(row.provenance.origin, SampleOrigin::Observed);
    assert_eq!(row.provenance.source_id, "local:measurement");
    Ok(())
}

#[test]
fn malformed_source_and_future_point_in_one_series_preserve_publication_history()
-> Result<(), Box<dyn Error>> {
    const FUTURE_MS: i64 = FIX_START_MS + 2 * FIX_BUCKET_MS;
    let accepted = fixed_zero_metric(FIX_METRIC_ORIGIN)?;
    let rejected = MeterFrame {
        watermark_ms: FIX_START_MS + FIX_BUCKET_MS,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: fixture_provenance("cloudwatch:DescribeAlarmHistory", FIX_METRIC_ORIGIN),
            samples: vec![Sample {
                timestamp_ms: FUTURE_MS,
                value: 0.0,
            }],
        }],
        ..fixture_frame(Vec::new())?
    };
    let wire = zero_series_wire(&rejected, FIX_METRIC_WIRE_ORIGIN)?;
    assert_rejection_preserves_idle(
        &accepted,
        &rejected,
        &wire,
        |error| matches!(error, MeterError::InvalidProvenance),
        |error| matches!(error, MeterError::SampleAfterWatermark(FUTURE_MS)),
    )
}

fn single_zero_metric(
    start_ms: i64,
    end_exclusive_ms: i64,
    period_ms: i64,
    sample_ms: i64,
    origin: SampleOrigin,
) -> Result<MeterFrame, MeterError> {
    Ok(MeterFrame {
        window: Window::from_half_open(start_ms, end_exclusive_ms, period_ms)?,
        watermark_ms: end_exclusive_ms,
        lag_bound_ms: period_ms,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: fixture_provenance("cloudwatch:GetMetricData", origin),
            samples: vec![Sample {
                timestamp_ms: sample_ms,
                value: 0.0,
            }],
        }],
    })
}

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

#[test]
fn five_minute_retention_rejects_unrounded_start_even_with_a_zero_in_the_later_bucket()
-> Result<(), Box<dyn Error>> {
    const REQUESTED_MS: i64 = FIX_START_MS + 120_000;
    const REQUESTED_AT_MS: i64 = REQUESTED_MS + 20 * DAY_MS;
    const LATER_BUCKET_MS: i64 = FIX_START_MS + FIX_BUCKET_MS;
    const EFFECTIVE_END_MS: i64 = FIX_START_MS + 2 * FIX_BUCKET_MS;
    const REQUESTED_END_MS: i64 = REQUESTED_MS + FIX_BUCKET_MS;
    let origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: REQUESTED_MS,
        requested_at_ms: REQUESTED_AT_MS,
    };
    let mut rounded = single_zero_metric(
        FIX_START_MS,
        EFFECTIVE_END_MS,
        FIX_BUCKET_MS,
        LATER_BUCKET_MS,
        origin,
    )?;
    let rows = classify_frame(&rounded)?;
    let [row] = rows.as_slice() else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(row.evidence.status, SeriesStatus::Partial);
    assert_eq!(row.evidence.expected_buckets, 2);
    assert_eq!(row.evidence.missing_buckets, 1);
    let [series] = rounded.series.as_mut_slice() else {
        return Err(MeterError::Malformed.into());
    };
    series.samples.push(Sample {
        timestamp_ms: FIX_START_MS,
        value: 0.0,
    });

    let rejected = single_zero_metric(
        REQUESTED_MS,
        REQUESTED_END_MS,
        FIX_BUCKET_MS,
        LATER_BUCKET_MS,
        origin,
    )?;
    let wire = zero_series_wire(&rejected, &[3, REQUESTED_MS, REQUESTED_AT_MS])?;
    let unrounded = |error: &MeterError| matches!(error, MeterError::UnalignedStart(REQUESTED_MS));
    assert_rejection_preserves_idle(&rounded, &rejected, &wire, unrounded, unrounded)
}

#[test]
fn cloudwatch_metric_request_rounds_at_exact_retention_boundaries() -> Result<(), Box<dyn Error>> {
    const REQUESTED_MS: i64 = FIX_START_MS + 727_345;
    for (age, offset, period, invalid_period) in [
        (3 * HOUR_MS - 1, 725_000, 5_000, None),
        (3 * HOUR_MS, 720_000, 60_000, Some(5_000)),
        (15 * DAY_MS - 1, 720_000, 60_000, None),
        (15 * DAY_MS, 600_000, 300_000, Some(60_000)),
        (20 * DAY_MS, 600_000, 900_000, Some(360_000)),
        (63 * DAY_MS - 1, 600_000, 300_000, None),
        (63 * DAY_MS, 0, HOUR_MS, Some(4_200_000)),
    ] {
        let requested_at_ms = REQUESTED_MS
            .checked_add(age)
            .ok_or(MeterError::TimestampOverflow)?;
        let origin = SampleOrigin::CloudWatchMetric {
            requested_start_ms: REQUESTED_MS,
            requested_at_ms,
        };
        let start = FIX_START_MS
            .checked_add(offset)
            .ok_or(MeterError::TimestampOverflow)?;
        let end = start
            .checked_add(period)
            .ok_or(MeterError::TimestampOverflow)?;
        let accepted = single_zero_metric(start, end, period, start, origin)?;
        let decoded = decode_meter(&encode_meter(&accepted)?)?;
        assert_eq!(decoded, accepted);
        let rows = classify_frame(&decoded)?;
        let [row] = rows.as_slice() else {
            return Err(MeterError::Malformed.into());
        };
        assert_eq!(row.evidence.status, SeriesStatus::IdleZero, "age {age}");
        if let Some(present_invalid_period) = invalid_period {
            let rejected = single_zero_metric(start, end, present_invalid_period, start, origin)?;
            let wire = zero_series_wire(&rejected, &[3, REQUESTED_MS, requested_at_ms])?;
            assert!(matches!(
                classify_frame(&rejected),
                Err(MeterError::BucketMs(value)) if value == present_invalid_period
            ));
            assert!(matches!(
                decode_meter(&wire),
                Err(MeterError::BucketMs(value)) if value == present_invalid_period
            ));
        }
    }
    Ok(())
}

#[path = "meter/regressions.rs"]
mod regressions;

#[path = "meter/boundaries.rs"]
mod boundaries;
