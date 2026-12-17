#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::evidence::meter::{
    ResourceEligibility, ResourceScope, SeriesEvidence, SeriesStatus, SourceCompleteness,
    classify_frame, decode_meter, encode_meter,
};
use libfuzzer_sys::fuzz_target;
use std::collections::BTreeMap;

const MAX_INPUT_BYTES: usize = 4096;

fuzz_target!(|bytes: &[u8]| {
    let bytes = &bytes[..bytes.len().min(MAX_INPUT_BYTES)];
    let Ok(frame) = decode_meter(bytes) else {
        return;
    };
    let Ok(encoded) = encode_meter(&frame) else {
        assert!(false, "decoded frames must encode");
        return;
    };
    assert_eq!(decode_meter(&encoded).as_ref().ok(), Some(&frame));
    if let Some(truncated_len) = encoded.len().checked_sub(1) {
        assert!(decode_meter(&encoded[..truncated_len]).is_err());
    }
    if encoded.len() <= MAX_INPUT_BYTES {
        for offset in [0, encoded.len() / 2, encoded.len().saturating_sub(1)] {
            let mut mutated = encoded.clone();
            if let Some(byte) = mutated.get_mut(offset) {
                *byte ^= 0x80;
            }
            let Ok(mutated_frame) = decode_meter(&mutated) else {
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
            match (
                classify_frame(&mutated_frame),
                classify_frame(&round_tripped),
            ) {
                (Ok(before), Ok(after)) => {
                    assert_eq!(before.len(), after.len());
                    for (before, after) in before.iter().zip(&after) {
                        assert_eq!(before.timestamp_unit, after.timestamp_unit);
                        assert_eq!(before.provenance, after.provenance);
                        assert_eq!(before.evidence, after.evidence);
                    }
                }
                (Err(_), Err(_)) => {}
                _ => assert!(false, "round-tripped classification must match"),
            }
        }
    }
    let window = &frame.window;
    let range = window.start_ms()..=window.end_ms();
    let result = classify_frame(&frame);
    if frame
        .series
        .iter()
        .flat_map(|series| &series.samples)
        .any(|s| !range.contains(&s.timestamp_ms))
    {
        assert!(result.is_err());
        return;
    }
    let Ok(rows) = result else {
        assert!(false, "valid in-window samples must classify");
        return;
    };
    assert_eq!(rows.len(), frame.series.len());
    for (row, series) in rows.iter().zip(&frame.series) {
        assert_eq!(row.timestamp_unit, series.unit);
        assert_eq!(row.provenance, &series.provenance);
        let mut buckets = BTreeMap::new();
        for sample in &series.samples {
            let index = (sample.timestamp_ms - window.start_ms()) / window.bucket_ms();
            let (first, conflict) = buckets.entry(index).or_insert((sample.value, false));
            *conflict |= *first != sample.value;
        }
        let expected_buckets =
            ((window.end_ms() - window.start_ms()) / window.bucket_ms() + 1) as u32;
        let present_buckets = buckets.len() as u32;
        let missing_buckets = expected_buckets - present_buckets;
        let deduped_duplicates = (series.samples.len() - buckets.len()) as u32;
        let conflicting_buckets = buckets.values().filter(|(_, conflict)| *conflict).count() as u32;
        let latest = series
            .samples
            .iter()
            .map(|sample| sample.timestamp_ms)
            .max();
        let classified_status = if latest.is_none() {
            SeriesStatus::Missing
        } else if latest.is_some_and(|last| last < frame.watermark_ms - frame.lag_bound_ms) {
            SeriesStatus::Delayed
        } else if missing_buckets != 0 {
            SeriesStatus::Partial
        } else if series.samples.iter().any(|sample| sample.value != 0.0) {
            SeriesStatus::Active
        } else {
            SeriesStatus::IdleZero
        };
        let status = if matches!(&series.provenance.scope, ResourceScope::Known { .. })
            && matches!(
                &series.provenance.eligibility,
                ResourceEligibility::Eligible
            )
            && matches!(
                &series.provenance.completeness,
                SourceCompleteness::Complete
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
