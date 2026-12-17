#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::meter::{
    MeterError, MeterFrame, MetricUnit, ResourceEligibility, ResourceScope, Sample, SampleOrigin,
    SeriesEvidence, SeriesProvenance, SeriesStatus, SeriesWire, SourceCompleteness, TimestampUnit,
    Window, classify_frame, decode_meter, encode_meter,
};
use libfuzzer_sys::fuzz_target;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const MAX_INPUT_BYTES: usize = 4096;
static INDEPENDENT_CASES: OnceLock<()> = OnceLock::new();

fn trusted_provenance() -> SeriesProvenance {
    SeriesProvenance {
        source_id: String::from("cloudwatch"),
        source_evidence_id: String::from("evidence-1"),
        origin: SampleOrigin::CloudWatchMetric {
            requested_start_ms: 1,
            requested_at_ms: 180_000,
        },
        metric_unit: MetricUnit::Count,
        scope: ResourceScope::Known {
            id: String::from("resource-1"),
        },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    }
}

fn replace_cloudwatch_request_start(encoded: &mut Vec<u8>) -> bool {
    let origin = [0x83, 0x03, 0x01, 0x1a, 0x00, 0x02, 0xbf, 0x20];
    let Some(offset) = encoded
        .windows(origin.len())
        .position(|candidate| candidate == origin)
    else {
        return false;
    };
    if encoded
        .windows(origin.len())
        .skip(offset + 1)
        .any(|candidate| candidate == origin)
    {
        return false;
    }
    encoded.splice(offset + 2..offset + 3, [0x19, 0xea, 0x60]);
    true
}

fn constructed_frame(provenance: SeriesProvenance, samples: Vec<Sample>) -> MeterFrame {
    MeterFrame {
        window: Window::new(0, 179_999, 60_000).expect("fixed window is valid"),
        watermark_ms: 180_000,
        lag_bound_ms: 60_000,
        series: vec![SeriesWire {
            unit: TimestampUnit::Millis,
            provenance,
            samples,
        }],
    }
}

fn replace_sample_timestamp(
    bytes: &mut [u8],
    encoded_timestamp: &[u8],
    invalid_timestamp: &[u8],
) -> bool {
    if encoded_timestamp.len() != invalid_timestamp.len() {
        return false;
    }
    let Some(timestamp_end) = encoded_timestamp.len().checked_add(1) else {
        return false;
    };
    let Some(pattern_len) = timestamp_end.checked_add(1) else {
        return false;
    };
    let Some(last_offset) = bytes.len().checked_sub(pattern_len) else {
        return false;
    };
    for offset in 0..=last_offset {
        let Some(candidate) = bytes.get(offset..offset + pattern_len) else {
            continue;
        };
        if candidate.first() == Some(&0x82)
            && candidate.get(1..timestamp_end) == Some(encoded_timestamp)
            && candidate.get(timestamp_end) == Some(&0xfb)
        {
            if let Some(timestamp) = bytes.get_mut(offset + 1..offset + timestamp_end) {
                timestamp.copy_from_slice(invalid_timestamp);
                return true;
            }
        }
    }
    false
}

fn assert_decoded_evidence(encoded: &[u8], frame: &MeterFrame, expected: SeriesEvidence) {
    let direct = classify_frame(frame).expect("constructed frame must classify");
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].timestamp_unit, frame.series[0].unit);
    assert_eq!(direct[0].provenance, &frame.series[0].provenance);
    assert_eq!(direct[0].evidence, expected);
    let decoded = decode_meter(encoded).expect("constructed frame must decode");
    assert_eq!(&decoded, frame);
    let rows = classify_frame(&decoded).expect("constructed frame must classify");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].timestamp_unit, frame.series[0].unit);
    assert_eq!(rows[0].provenance, &frame.series[0].provenance);
    assert_eq!(rows[0].evidence, expected);
}

fn assert_round_trip_evidence(frame: &MeterFrame, expected: SeriesEvidence) {
    let encoded = encode_meter(frame).expect("constructed frame must encode");
    assert_decoded_evidence(&encoded, frame, expected);
}

fn assert_outside_window_rejected(frame: &mut MeterFrame, encoded: &mut [u8]) {
    for (index, timestamp_ms, encoded_timestamp, invalid_timestamp) in [
        (0, frame.window.start_ms() - 1, &[0x00][..], &[0x20][..]),
        (
            2,
            frame.window.end_ms() + 1,
            &[0x1a, 0x00, 0x01, 0xd4, 0xc0][..],
            &[0x1a, 0x00, 0x02, 0xbf, 0x20][..],
        ),
    ] {
        let original = std::mem::replace(
            &mut frame.series[0].samples[index].timestamp_ms,
            timestamp_ms,
        );
        assert!(matches!(
            classify_frame(frame),
            Err(MeterError::SampleOutsideWindow)
        ));
        assert!(matches!(
            encode_meter(frame),
            Err(MeterError::SampleOutsideWindow)
        ));
        frame.series[0].samples[index].timestamp_ms = original;

        assert!(replace_sample_timestamp(
            encoded,
            encoded_timestamp,
            invalid_timestamp,
        ));
        assert!(matches!(
            decode_meter(encoded),
            Err(MeterError::SampleOutsideWindow)
        ));
        assert!(replace_sample_timestamp(
            encoded,
            invalid_timestamp,
            encoded_timestamp,
        ));
    }
}

fn assert_untrusted_cases(frame: &mut MeterFrame, expected: SeriesEvidence) {
    let known_scope = std::mem::replace(
        &mut frame.series[0].provenance.scope,
        ResourceScope::Unknown {
            explanation: String::from("scope unavailable"),
            evidence_id: String::from("scope-evidence"),
        },
    );
    assert_round_trip_evidence(frame, expected);
    frame.series[0].provenance.scope = known_scope;

    for eligibility in [
        ResourceEligibility::Default,
        ResourceEligibility::Ineligible {
            explanation: String::from("resource excluded"),
            evidence_id: String::from("eligibility-evidence"),
        },
        ResourceEligibility::Unknown {
            explanation: String::from("eligibility unavailable"),
            evidence_id: String::from("eligibility-evidence"),
        },
    ] {
        frame.series[0].provenance.eligibility = eligibility;
        assert_round_trip_evidence(frame, expected);
    }
    frame.series[0].provenance.eligibility = ResourceEligibility::Eligible;

    for completeness in [
        SourceCompleteness::Partial {
            explanation: String::from("periods missing"),
            evidence_id: String::from("partial-evidence"),
        },
        SourceCompleteness::Unknown {
            explanation: String::from("completeness unavailable"),
            evidence_id: String::from("completeness-evidence"),
        },
    ] {
        frame.series[0].provenance.completeness = completeness;
        assert_round_trip_evidence(frame, expected);
    }
    frame.series[0].provenance.completeness = SourceCompleteness::Complete;
    for origin in [SampleOrigin::Derived, SampleOrigin::Unknown] {
        frame.series[0].provenance.origin = origin;
        assert_round_trip_evidence(frame, expected);
    }
    frame.series[0].provenance.origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: 0,
        requested_at_ms: 120_001,
    };
}

fn assert_independent_cases() {
    let samples = [0, 60_000, 120_000]
        .into_iter()
        .map(|timestamp_ms| Sample {
            timestamp_ms,
            value: 0.0,
        })
        .collect::<Vec<_>>();
    let mut frame = constructed_frame(trusted_provenance(), samples.clone());
    let mut encoded = encode_meter(&frame).expect("closed frame must encode");
    let idle = SeriesEvidence {
        status: SeriesStatus::IdleZero,
        expected_buckets: 3,
        present_buckets: 3,
        missing_buckets: 0,
        deduped_duplicates: 0,
        conflicting_buckets: 0,
    };
    assert_decoded_evidence(&encoded, &frame, idle);

    let mut unaligned_wire = encoded.clone();
    assert!(replace_cloudwatch_request_start(&mut unaligned_wire));
    assert!(matches!(
        decode_meter(&unaligned_wire),
        Err(MeterError::UnalignedStart(0))
    ));

    let original_origin = std::mem::replace(
        &mut frame.series[0].provenance.origin,
        SampleOrigin::CloudWatchMetric {
            requested_start_ms: 60_000,
            requested_at_ms: 180_000,
        },
    );
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::UnalignedStart(0))
    ));
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::UnalignedStart(0))
    ));
    frame.series[0].provenance.origin = SampleOrigin::Observed;
    assert!(matches!(
        classify_frame(&frame),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        encode_meter(&frame),
        Err(MeterError::InvalidProvenance)
    ));
    frame.series[0].provenance.origin = original_origin;

    let mut observed_frame = constructed_frame(trusted_provenance(), samples.clone());
    observed_frame.series[0].provenance.source_id = String::from("inventory:ListResources");
    observed_frame.series[0].provenance.origin = SampleOrigin::Observed;
    assert_round_trip_evidence(&observed_frame, idle);

    let mut alarm_frame = constructed_frame(trusted_provenance(), samples.clone());
    alarm_frame.series[0].provenance.source_id =
        String::from("arn:aws:cloudwatch:us-east-1:123456789012:alarm:alarm-name");
    alarm_frame.series[0].provenance.origin = SampleOrigin::Observed;
    assert_round_trip_evidence(&alarm_frame, idle);

    let mut incomplete_frame = constructed_frame(trusted_provenance(), samples.clone());
    incomplete_frame.window = Window::new(0, 120_000, 60_000).expect("fixed window is valid");
    incomplete_frame.series[0].provenance.origin = SampleOrigin::CloudWatchMetric {
        requested_start_ms: 1,
        requested_at_ms: 180_000,
    };
    assert_round_trip_evidence(
        &incomplete_frame,
        SeriesEvidence {
            status: SeriesStatus::Partial,
            ..idle
        },
    );

    assert_outside_window_rejected(&mut frame, &mut encoded);

    frame.watermark_ms = 179_999;
    assert_round_trip_evidence(
        &frame,
        SeriesEvidence {
            status: SeriesStatus::Partial,
            ..idle
        },
    );

    frame.watermark_ms = 180_000;
    assert_untrusted_cases(
        &mut frame,
        SeriesEvidence {
            status: SeriesStatus::Unverified,
            ..idle
        },
    );
}

fuzz_target!(|bytes: &[u8]| {
    INDEPENDENT_CASES.get_or_init(assert_independent_cases);
    let bytes = &bytes[..bytes.len().min(MAX_INPUT_BYTES)];
    let Ok(frame) = decode_meter(bytes) else {
        return;
    };
    let Ok(mut encoded) = encode_meter(&frame) else {
        assert!(false, "decoded frames must encode");
        return;
    };
    assert_eq!(decode_meter(&encoded).as_ref().ok(), Some(&frame));
    if let Some(truncated_len) = encoded.len().checked_sub(1) {
        assert!(decode_meter(&encoded[..truncated_len]).is_err());
    }
    if encoded.len() <= MAX_INPUT_BYTES {
        for offset in [0, encoded.len() / 2, encoded.len().saturating_sub(1)] {
            let Some(byte) = encoded.get_mut(offset) else {
                continue;
            };
            *byte ^= 0x80;
            let mutated = decode_meter(&encoded);
            encoded[offset] ^= 0x80;
            let Ok(mutated_frame) = mutated else {
                continue;
            };
            let Ok(mutated_encoded) = encode_meter(&mutated_frame) else {
                assert!(false, "mutated decoded frames must encode");
                continue;
            };
            let Ok(round_tripped) = decode_meter(&mutated_encoded) else {
                assert!(false, "mutated encoded frames must decode");
                continue;
            };
            assert_eq!(round_tripped, mutated_frame);
            let before =
                classify_frame(&mutated_frame).expect("mutated decoded frames must classify");
            let after = classify_frame(&round_tripped).expect("round-tripped frames must classify");
            assert_eq!(before, after);
        }
    }
    let window = &frame.window;
    let range = window.start_ms()..=window.end_ms().min(frame.watermark_ms);
    let window_closed = frame.watermark_ms > window.end_ms();
    let rows = classify_frame(&frame).expect("decoded frames must classify");
    assert_eq!(rows.len(), frame.series.len());
    for (row, series) in rows.iter().zip(&frame.series) {
        assert_eq!(row.timestamp_unit, series.unit);
        assert_eq!(row.provenance, &series.provenance);
        let mut buckets = BTreeMap::new();
        let mut latest: Option<i64> = None;
        let mut nonzero = false;
        for sample in &series.samples {
            assert!(range.contains(&sample.timestamp_ms));
            let index = (sample.timestamp_ms - window.start_ms()) / window.bucket_ms();
            let (first, conflict) = buckets.entry(index).or_insert((sample.value, false));
            *conflict |= *first != sample.value;
            latest = latest.max(Some(sample.timestamp_ms));
            nonzero |= sample.value != 0.0;
        }
        let expected_buckets =
            ((window.end_ms() - window.start_ms()) / window.bucket_ms() + 1) as u32;
        let present_buckets = buckets.len() as u32;
        let missing_buckets = expected_buckets - present_buckets;
        let deduped_duplicates = (series.samples.len() - buckets.len()) as u32;
        let conflicting_buckets = buckets.values().filter(|(_, conflict)| *conflict).count() as u32;
        let freshness = if missing_buckets == 0 {
            Some(window.end_ms() + 1)
        } else {
            latest
        };
        let cloudwatch_window_complete =
            !matches!(
                series.provenance.origin,
                SampleOrigin::CloudWatchMetric { .. }
            ) || (window.end_ms() - window.start_ms() + 1) % window.bucket_ms() == 0;
        let classified_status = if latest.is_none() {
            SeriesStatus::Missing
        } else if freshness.is_some_and(|last| frame.watermark_ms - last > frame.lag_bound_ms) {
            SeriesStatus::Delayed
        } else if missing_buckets != 0 || !cloudwatch_window_complete {
            SeriesStatus::Partial
        } else if nonzero {
            SeriesStatus::Active
        } else if window_closed {
            SeriesStatus::IdleZero
        } else {
            SeriesStatus::Partial
        };
        let status = if matches!(&series.provenance.scope, ResourceScope::Known { .. })
            && matches!(
                &series.provenance.eligibility,
                ResourceEligibility::Eligible
            )
            && matches!(
                &series.provenance.completeness,
                SourceCompleteness::Complete
            )
            && matches!(
                &series.provenance.origin,
                SampleOrigin::Observed | SampleOrigin::CloudWatchMetric { .. }
            ) {
            classified_status
        } else {
            SeriesStatus::Unverified
        };
        assert_eq!(
            row.evidence,
            SeriesEvidence {
                status,
                expected_buckets,
                present_buckets,
                missing_buckets,
                deduped_duplicates,
                conflicting_buckets,
            }
        );
    }
});
