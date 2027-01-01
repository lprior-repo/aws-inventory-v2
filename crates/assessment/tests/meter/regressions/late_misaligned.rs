use super::*;

#[test]
fn misaligned_seconds_in_late_series_rejects_atomically_and_recovers() -> Result<(), Box<dyn Error>>
{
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
    let accepted_wire = encode_meter(&accepted)?;
    let mut publication = IdlePublication::default();
    let prior = publication.replace_bytes(&accepted_wire)?.to_vec();
    assert_eq!(prior.len(), 2);
    assert_eq!(prior[0].series_index, 0);
    assert_eq!(prior[0].timestamp_unit, TimestampUnit::Millis);
    assert_eq!(prior[0].evidence.status, SeriesStatus::IdleZero);
    assert_eq!(prior[1].series_index, 1);
    assert_eq!(prior[1].timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(prior[1].evidence.status, SeriesStatus::IdleZero);

    let misaligned_timestamp = FIX_START_MS + 1;
    let mut misaligned = accepted.clone();
    misaligned.watermark_ms += 1;
    misaligned.series[1].samples[0].timestamp_ms = misaligned_timestamp;
    assert!(matches!(
        publication.replace(&misaligned),
        Err(PublicationError::Meter(MeterError::SecondsNotAligned(timestamp)))
            if timestamp == misaligned_timestamp
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    let period = publication
        .committed_period()
        .ok_or("missing committed period")?;
    assert_eq!(period.window, accepted.window);
    assert_eq!(period.watermark_ms, accepted.watermark_ms);
    assert_eq!(period.lag_bound_ms, accepted.lag_bound_ms);

    let mut wire_candidate = accepted.clone();
    wire_candidate.watermark_ms += 1;
    let mut invalid_wire = encode_meter(&wire_candidate)?;
    let seconds_series = invalid_wire
        .windows(2)
        .position(|bytes| bytes == [0x83, 0])
        .ok_or("seconds series unit not found")?;
    invalid_wire[seconds_series + 1] = 1;
    assert!(matches!(
        publication.replace_bytes(&invalid_wire),
        Err(PublicationError::Meter(MeterError::SampleOutsideWindow))
    ));
    assert!(publication.current_rows().is_empty());
    assert_eq!(publication.committed_rows(), prior.as_slice());
    let next_period = publication
        .committed_period()
        .ok_or("missing committed period")?;
    assert_eq!(next_period.window, accepted.window);
    assert_eq!(next_period.watermark_ms, accepted.watermark_ms);
    assert_eq!(next_period.lag_bound_ms, accepted.lag_bound_ms);

    let mut recovered = accepted.clone();
    recovered.watermark_ms += 1;
    let recovered_wire = encode_meter(&recovered)?;
    let [millis, seconds] = publication.replace_bytes(&recovered_wire)? else {
        return Err(MeterError::Malformed.into());
    };
    assert_eq!(millis.series_index, 0);
    assert_eq!(millis.timestamp_unit, TimestampUnit::Millis);
    assert_eq!(millis.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(seconds.series_index, 1);
    assert_eq!(seconds.timestamp_unit, TimestampUnit::Seconds);
    assert_eq!(seconds.evidence.status, SeriesStatus::IdleZero);
    assert_eq!(publication.current_rows(), publication.committed_rows());
    let pending_period = publication
        .committed_period()
        .ok_or("missing recovered period")?;
    assert_eq!(pending_period.window, recovered.window);
    assert_eq!(pending_period.watermark_ms, recovered.watermark_ms);
    assert_eq!(pending_period.lag_bound_ms, recovered.lag_bound_ms);
    Ok(())
}
