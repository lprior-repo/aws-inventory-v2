use super::super::{publication::PublicationError, validate_source_window};
use super::*;

const LOCAL_SOURCE: &str = "custom";
const METRIC_SOURCE: &str = "cloudwatch:GetMetricData";
const STATISTICS_SOURCE: &str = "monitoring:GetMetricStatistics";
const ALARM_SOURCE: &str = "arn:aws:cloudwatch:us-east-1:123456789012:alarm:kani";
const MINUTE_MS: i64 = 60_000;
const FIVE_MINUTES_MS: i64 = 5 * MINUTE_MS;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const IDLE: SeriesEvidence = SeriesEvidence {
    status: SeriesStatus::IdleZero,
    expected_buckets: 1,
    present_buckets: 1,
    missing_buckets: 0,
    deduped_duplicates: 0,
    conflicting_buckets: 0,
};

fn one_zero(
    window: Window,
    watermark_ms: i64,
    source: &str,
    origin: SampleOrigin,
    timestamp_ms: i64,
) -> MeterFrame {
    MeterFrame {
        window,
        watermark_ms,
        lag_bound_ms: 1,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: provenance(source, origin),
            samples: vec![Sample {
                timestamp_ms,
                value: 0.0,
            }],
        }],
    }
}

fn period_window(start_ms: i64, bucket_ms: i64) -> Window {
    Window::from_half_open(start_ms, start_ms + bucket_ms, bucket_ms).expect("one bounded period")
}

fn metric_origin(requested_start_ms: i64, requested_at_ms: i64) -> SampleOrigin {
    SampleOrigin::CloudWatchMetric {
        requested_start_ms,
        requested_at_ms,
    }
}

fn publish<'frame>(
    publication: &mut IdlePublication<'frame>,
    frame: &'frame MeterFrame,
    via_wire: bool,
) {
    let result = if via_wire {
        let bytes = encode_meter(frame).expect("valid frame encodes");
        publication.replace_bytes(&bytes)
    } else {
        publication.replace(frame)
    };
    assert!(result.is_ok());
}

fn assert_committed_idle(publication: &IdlePublication<'_>, frame: &MeterFrame) {
    let [series] = frame.series.as_slice() else {
        panic!("expected one fixture series");
    };
    assert!(matches!(publication.committed_rows(), [row]
        if row.evidence == IDLE
            && row.series_index == 0
            && row.timestamp_unit == series.unit
            && row.provenance.as_ref() == &series.provenance));
    assert!(matches!(publication.committed_period(), Some(period)
        if period.window == frame.window
            && period.watermark_ms == frame.watermark_ms
            && period.lag_bound_ms == frame.lag_bound_ms));
}

#[kani::proof]
#[kani::unwind(66)]
fn observed_and_synthetic_zeros_publish_differently() {
    let cloudwatch_metric: bool = kani::any();
    let alarm: bool = kani::any();
    let derived: bool = kani::any();
    let via_wire: bool = kani::any();
    let request = metric_origin(0, MINUTE_MS);
    let (source, observed) = match (cloudwatch_metric, alarm) {
        (true, _) => (METRIC_SOURCE, request),
        (false, true) => (ALARM_SOURCE, SampleOrigin::Observed),
        (false, false) => (LOCAL_SOURCE, SampleOrigin::Observed),
    };
    let synthetic = if derived {
        SampleOrigin::Derived
    } else {
        SampleOrigin::Unknown
    };
    let accepted = one_zero(period_window(0, MINUTE_MS), MINUTE_MS, source, observed, 0);
    if !cloudwatch_metric {
        assert!(matches!(
            validate_source_window(&accepted.window, source, request),
            Err(MeterError::InvalidProvenance)
        ));
    }
    let unverified = one_zero(
        period_window(0, MINUTE_MS),
        MINUTE_MS + 1,
        source,
        synthetic,
        0,
    );
    let expected = SeriesEvidence {
        status: SeriesStatus::Unverified,
        ..IDLE
    };
    let classified = classify_frame(&unverified);
    assert!(matches!(classified.as_deref(), Ok([row]) if row.evidence == expected));

    let mut publication = IdlePublication::default();
    publish(&mut publication, &accepted, via_wire);
    assert_committed_idle(&publication, &accepted);
    assert_eq!(publication.current_rows(), publication.committed_rows());
    publish(&mut publication, &unverified, via_wire);
    let empty = publication.current_rows().is_empty() && publication.committed_rows().is_empty();
    assert!(empty);
    assert!(matches!(publication.committed_period(), Some(period)
        if period.watermark_ms == MINUTE_MS + 1));
    kani::cover!(cloudwatch_metric && derived && empty);
    kani::cover!(cloudwatch_metric && !derived && empty);
    kani::cover!(!cloudwatch_metric && alarm && empty);
    kani::cover!(!cloudwatch_metric && !alarm && empty);
    kani::cover!(via_wire && empty);
    kani::cover!(!via_wire && empty);
}

#[kani::proof]
#[kani::unwind(32)]
fn cloudwatch_metric_zero_requires_a_full_final_bucket_for_idle() {
    let clipped: bool = kani::any();
    let end_exclusive_ms = if clipped { 7_000 } else { 10_000 };
    let mut frame = one_zero(
        Window::from_half_open(0, end_exclusive_ms, 10_000).expect("one bounded bucket"),
        10_000,
        METRIC_SOURCE,
        metric_origin(0, 10_000),
        0,
    );
    frame.lag_bound_ms = 10_000;
    let expected = SeriesEvidence {
        status: if clipped {
            SeriesStatus::Partial
        } else {
            SeriesStatus::IdleZero
        },
        ..IDLE
    };
    let classified = classify_frame(&frame);
    let matches_expected = matches!(classified.as_deref(), Ok([row]) if row.evidence == expected);
    assert!(matches_expected);
    kani::cover!(clipped && matches_expected);
    kani::cover!(!clipped && matches_expected);
}

#[kani::proof]
#[kani::unwind(16)]
fn retention_cutovers_change_the_required_start_and_minimum_period() {
    let (age, previous_ms, current_ms) = match (kani::any::<bool>(), kani::any::<bool>()) {
        (false, _) => (3 * HOUR_MS, 5_000, MINUTE_MS),
        (true, false) => (15 * DAY_MS, MINUTE_MS, FIVE_MINUTES_MS),
        (true, true) => (63 * DAY_MS, FIVE_MINUTES_MS, HOUR_MS),
    };
    let requested = HOUR_MS + current_ms - 1;
    let previous = period_window(HOUR_MS + current_ms - previous_ms, previous_ms);
    let current = period_window(HOUR_MS, current_ms);
    let just_before = metric_origin(requested, requested + age - 1);
    let at_cutover = metric_origin(requested, requested + age);
    assert!(validate_source_window(&previous, METRIC_SOURCE, just_before).is_ok());
    assert!(validate_source_window(&current, METRIC_SOURCE, at_cutover).is_ok());
    assert!(matches!(
        validate_source_window(&previous, METRIC_SOURCE, at_cutover),
        Err(MeterError::BucketMs(rejected)) if rejected == previous_ms
    ));
    let multiple = period_window(HOUR_MS, 2 * current_ms);
    assert!(validate_source_window(&multiple, METRIC_SOURCE, at_cutover).is_ok());
    if current_ms > MINUTE_MS {
        let not_multiple_ms = current_ms + MINUTE_MS;
        let not_multiple = period_window(HOUR_MS, not_multiple_ms);
        assert!(matches!(
            validate_source_window(&not_multiple, METRIC_SOURCE, at_cutover),
            Err(MeterError::BucketMs(rejected)) if rejected == not_multiple_ms
        ));
    }
    kani::cover!(age == 3 * HOUR_MS);
    kani::cover!(age == 15 * DAY_MS);
    kani::cover!(age == 63 * DAY_MS);
}

#[kani::proof]
#[kani::unwind(24)]
fn recent_high_resolution_periods_respect_the_query_operation() {
    let choice: u8 = kani::any();
    let bucket_ms = match choice {
        0 => 1_000,
        1 => 5_000,
        2 => 10_000,
        3 => 20_000,
        4 => 30_000,
        _ => 7_000,
    };
    let window = period_window(MINUTE_MS, bucket_ms);
    let requested = MINUTE_MS + bucket_ms - 1;
    let cutover = requested + 3 * HOUR_MS;
    let origin = metric_origin(requested, cutover - 1);
    let data = validate_source_window(&window, METRIC_SOURCE, origin);
    let statistics = validate_source_window(&window, STATISTICS_SOURCE, origin);
    match choice {
        0..=4 => assert!(data.is_ok() && statistics.is_ok()),
        _ => {
            assert!(matches!(data, Err(MeterError::BucketMs(7_000))));
            assert!(matches!(statistics, Err(MeterError::BucketMs(7_000))));
        }
    }
    if choice == 3 {
        let at_cutover = metric_origin(requested, cutover);
        let rejected = matches!(
            validate_source_window(&window, STATISTICS_SOURCE, at_cutover),
            Err(MeterError::BucketMs(20_000))
        );
        assert!(rejected);
        kani::cover!(statistics.is_ok() && rejected);
    }
    kani::cover!(choice == 0);
    kani::cover!(choice == 1);
    kani::cover!(choice == 2);
    kani::cover!(choice == 4);
    kani::cover!(choice > 4);
}

#[kani::proof]
#[kani::unwind(66)]
fn rounded_away_cloudwatch_bucket_cannot_be_hidden_by_shifting_the_window() {
    let via_wire: bool = kani::any();
    let effective = FIVE_MINUTES_MS;
    let requested = effective + 2 * MINUTE_MS;
    let last_zero = effective + FIVE_MINUTES_MS;
    let rounded_end = last_zero + FIVE_MINUTES_MS;
    let origin = metric_origin(requested, requested + 20 * DAY_MS);
    let mut rounded = one_zero(
        Window::from_half_open(effective, rounded_end, FIVE_MINUTES_MS).expect("two full periods"),
        rounded_end,
        METRIC_SOURCE,
        origin,
        last_zero,
    );
    let mut shifted = one_zero(
        period_window(requested, FIVE_MINUTES_MS),
        rounded_end + 1,
        METRIC_SOURCE,
        origin,
        last_zero,
    );
    rounded.lag_bound_ms = FIVE_MINUTES_MS;
    shifted.lag_bound_ms = FIVE_MINUTES_MS;
    let classified = classify_frame(&rounded);
    let expected = SeriesEvidence {
        status: SeriesStatus::Partial,
        expected_buckets: 2,
        missing_buckets: 1,
        ..IDLE
    };
    assert!(matches!(classified.as_deref(), Ok([row]) if row.evidence == expected));
    assert!(matches!(classify_frame(&shifted),
        Err(MeterError::UnalignedStart(start)) if start == requested));
    assert!(matches!(encode_meter(&shifted),
        Err(MeterError::UnalignedStart(start)) if start == requested));

    let mut publication = IdlePublication::default();
    publish(&mut publication, &rounded, via_wire);
    assert!(publication.current_rows().is_empty());
    let result = if via_wire {
        let wire = one_sample_wire(&shifted, false).expect("shifted wire fixture");
        publication.replace_bytes(&wire)
    } else {
        publication.replace(&shifted)
    };
    let rejected = matches!(result, Err(PublicationError::Meter(MeterError::UnalignedStart(start)))
        if start == requested);
    assert!(rejected);
    assert!(publication.current_rows().is_empty());
    assert!(publication.committed_rows().is_empty());
    assert!(matches!(publication.committed_period(), Some(period)
        if period.window == rounded.window && period.watermark_ms == rounded_end));
    kani::cover!(via_wire && rejected);
    kani::cover!(!via_wire && rejected);
}

#[kani::proof]
#[kani::unwind(128)]
fn explicit_origins_match_the_independent_wire_layout() {
    let origin = match (kani::any::<bool>(), kani::any::<bool>()) {
        (false, false) => SampleOrigin::Observed,
        (false, true) => SampleOrigin::Derived,
        (true, false) => SampleOrigin::Unknown,
        (true, true) => metric_origin(1, MINUTE_MS),
    };
    let source = if matches!(origin, SampleOrigin::CloudWatchMetric { .. }) {
        METRIC_SOURCE
    } else {
        LOCAL_SOURCE
    };
    let frame = one_zero(period_window(0, MINUTE_MS), MINUTE_MS, source, origin, 0);
    let wire = one_sample_wire(&frame, false).expect("independent wire fixture");
    assert!(matches!(encode_meter(&frame), Ok(encoded) if encoded == wire));
    assert!(matches!(decode_meter(&wire), Ok(decoded) if decoded == frame));
    kani::cover!(origin == SampleOrigin::Observed);
    kani::cover!(origin == SampleOrigin::Derived);
    kani::cover!(origin == SampleOrigin::Unknown);
    kani::cover!(matches!(origin, SampleOrigin::CloudWatchMetric { .. }));
}

#[kani::proof]
#[kani::unwind(128)]
fn missing_origin_or_plain_observed_metric_origin_cannot_enter_on_wire() {
    let omit_origin: bool = kani::any();
    let frame = one_zero(
        period_window(0, MINUTE_MS),
        MINUTE_MS,
        METRIC_SOURCE,
        SampleOrigin::Observed,
        0,
    );
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::InvalidProvenance)
    ));
    let wire = one_sample_wire(&frame, omit_origin).expect("invalid origin wire fixture");
    let rejected = match decode_meter(&wire) {
        Err(MeterError::Malformed) => omit_origin,
        Err(MeterError::InvalidProvenance) => !omit_origin,
        _ => false,
    };
    assert!(rejected);
    kani::cover!(omit_origin && rejected);
    kani::cover!(!omit_origin && rejected);
}

#[kani::proof]
#[kani::unwind(66)]
fn same_series_provenance_and_future_sample_reject_without_replacing_history() {
    let via_wire: bool = kani::any();
    let accepted = one_zero(
        period_window(0, MINUTE_MS),
        MINUTE_MS,
        LOCAL_SOURCE,
        SampleOrigin::Observed,
        0,
    );
    let future_ms = 2 * MINUTE_MS - 1;
    let mut adverse = one_zero(
        period_window(MINUTE_MS, MINUTE_MS),
        MINUTE_MS + 1,
        LOCAL_SOURCE,
        SampleOrigin::Observed,
        future_ms,
    );
    let [series] = adverse.series.as_mut_slice() else {
        panic!("expected one fixture series");
    };
    series.provenance.source_evidence_id.clear();

    let mut publication = IdlePublication::default();
    publish(&mut publication, &accepted, via_wire);
    assert_committed_idle(&publication, &accepted);
    assert_eq!(publication.current_rows(), publication.committed_rows());
    let result = if via_wire {
        let wire = one_sample_wire(&adverse, false).expect("adverse wire fixture");
        publication.replace_bytes(&wire)
    } else {
        publication.replace(&adverse)
    };
    let rejected = match result {
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(rejected))) => {
            via_wire && rejected == future_ms
        }
        Err(PublicationError::Meter(MeterError::InvalidProvenance)) => !via_wire,
        _ => false,
    };
    assert!(rejected);
    assert!(publication.current_rows().is_empty());
    assert_committed_idle(&publication, &accepted);
    kani::cover!(via_wire && rejected);
    kani::cover!(!via_wire && rejected);
}

type WireError = minicbor::encode::Error<<Vec<u8> as minicbor::encode::Write>::Error>;

fn one_sample_wire(frame: &MeterFrame, omit_origin: bool) -> Result<Vec<u8>, WireError> {
    let [series] = frame.series.as_slice() else {
        panic!("expected one fixture series");
    };
    let [sample] = series.samples.as_slice() else {
        panic!("expected one fixture sample");
    };
    let mut wire = minicbor::Encoder::new(Vec::new());
    wire.array(5)?
        .u8(CBOR_VERSION)?
        .array(3)?
        .i64(frame.window.start_ms())?
        .i64(frame.window.end_ms())?
        .i64(frame.window.bucket_ms())?
        .i64(frame.watermark_ms)?
        .i64(frame.lag_bound_ms)?
        .array(1)?
        .array(3)?
        .u8(1)?
        .array(1)?
        .array(2)?
        .i64(sample.timestamp_ms)?
        .f64(sample.value)?
        .array(if omit_origin { 6 } else { 7 })?
        .str(&series.provenance.source_id)?
        .str(&series.provenance.source_evidence_id)?;
    if !omit_origin {
        match series.provenance.origin {
            SampleOrigin::Observed => {
                wire.array(1)?.u8(0)?;
            }
            SampleOrigin::Derived => {
                wire.array(1)?.u8(1)?;
            }
            SampleOrigin::Unknown => {
                wire.array(1)?.u8(2)?;
            }
            SampleOrigin::CloudWatchMetric {
                requested_start_ms,
                requested_at_ms,
            } => {
                wire.array(3)?
                    .u8(3)?
                    .i64(requested_start_ms)?
                    .i64(requested_at_ms)?;
            }
        }
    }
    wire.u8(0)?
        .array(2)?
        .u8(0)?
        .str("resource-1")?
        .array(1)?
        .u8(0)?
        .array(1)?
        .u8(0)?;
    Ok(wire.into_writer())
}
