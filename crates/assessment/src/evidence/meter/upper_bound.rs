use super::*;

#[kani::proof]
#[kani::unwind(16)]
fn maximum_window_end_reserves_a_closing_watermark() {
    const LAST: i64 = TS_ABS_MAX_MS - 1;
    const ABOVE_MAX: i64 = TS_ABS_MAX_MS + 1;

    assert!(matches!(
        Window::new(LAST, TS_ABS_MAX_MS, BUCKET_MS_MIN),
        Err(MeterError::TimestampRange(TS_ABS_MAX_MS))
    ));
    assert!(matches!(
        Window::from_half_open(LAST, ABOVE_MAX, BUCKET_MS_MIN),
        Err(MeterError::TimestampRange(TS_ABS_MAX_MS))
    ));

    let window = Window::from_half_open(LAST, TS_ABS_MAX_MS, BUCKET_MS_MIN);
    assert!(matches!(&window, Ok(window) if window.end_ms() == LAST));
    let Ok(window) = window else {
        return;
    };
    let watermark_ms = match (kani::any::<bool>(), kani::any::<bool>()) {
        (false, _) => LAST,
        (true, false) => TS_ABS_MAX_MS,
        (true, true) => ABOVE_MAX,
    };
    let frame = MeterFrame {
        window,
        watermark_ms,
        lag_bound_ms: 1,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: String::from("s"),
                source_evidence_id: String::from("e"),
                origin: SampleOrigin::Observed,
                metric_unit: MetricUnit::Count,
                scope: ResourceScope::Known {
                    id: String::from("r"),
                },
                eligibility: ResourceEligibility::Eligible,
                completeness: SourceCompleteness::Complete,
            },
            samples: vec![Sample {
                timestamp_ms: LAST,
                value: 0.0,
            }],
        }],
    };
    let result = classify_frame(&frame);
    let matches_expected = match result.as_deref() {
        Ok([row]) if watermark_ms <= TS_ABS_MAX_MS => {
            let status = if watermark_ms == LAST {
                SeriesStatus::Partial
            } else {
                SeriesStatus::IdleZero
            };
            row.evidence.status == status
                && row.evidence.expected_buckets == 1
                && row.evidence.present_buckets == 1
                && row.evidence.missing_buckets == 0
        }
        Err(MeterError::WatermarkRange(ABOVE_MAX)) => watermark_ms == ABOVE_MAX,
        _ => false,
    };
    assert!(matches_expected);
    kani::cover!(watermark_ms == LAST && matches_expected);
    kani::cover!(watermark_ms == TS_ABS_MAX_MS && matches_expected);
    kani::cover!(watermark_ms == ABOVE_MAX && matches_expected);
}
