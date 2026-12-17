use super::*;

const INVALID_SOURCE: &str = "cloudwatch:DescribeAlarmHistory";
const FUTURE_TIMESTAMP: i64 = FIX_START_MS + 2 * FIX_BUCKET_MS;

fn malformed_series(samples: Vec<Sample>) -> SeriesWire {
    SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: SeriesProvenance {
            source_id: INVALID_SOURCE.to_owned(),
            ..complete_provenance()
        },
        samples,
    }
}

fn future_series() -> SeriesWire {
    SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: complete_provenance(),
        samples: vec![Sample {
            timestamp_ms: FUTURE_TIMESTAMP,
            value: 0.0,
        }],
    }
}

fn wire_with_malformed_source(
    frame: &MeterFrame,
    malformed_index: usize,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let placeholder = "x".repeat(INVALID_SOURCE.len());
    let mut encodable = frame.clone();
    encodable.watermark_ms = FUTURE_TIMESTAMP;
    encodable.series[malformed_index]
        .provenance
        .source_id
        .clone_from(&placeholder);
    encodable.series[malformed_index].provenance.origin = SampleOrigin::Unknown;
    let mut wire = encode_meter(&encodable)?;
    let mut decoder = minicbor::Decoder::new(&wire);
    if decoder.array()? != Some(5) || decoder.u8()? != CBOR_VERSION || decoder.array()? != Some(3) {
        return Err(MeterError::Malformed.into());
    }
    decoder.i64()?;
    decoder.i64()?;
    decoder.i64()?;
    let watermark_start = decoder.position();
    decoder.i64()?;
    let watermark_end = decoder.position();
    if watermark_end - watermark_start != 9 || wire[watermark_start] != 0x1b {
        return Err(MeterError::Malformed.into());
    }
    wire[watermark_start + 1..watermark_end].copy_from_slice(&frame.watermark_ms.to_be_bytes());
    let source_start = wire
        .windows(placeholder.len())
        .position(|bytes| bytes == placeholder.as_bytes())
        .ok_or(MeterError::Malformed)?;
    wire[source_start..source_start + placeholder.len()].copy_from_slice(INVALID_SOURCE.as_bytes());
    Ok(wire)
}

fn accepted_frame() -> Result<MeterFrame, MeterError> {
    fixture_frame(vec![
        SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: zero_samples(),
        },
        SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: complete_provenance(),
            samples: zero_samples(),
        },
    ])
}

fn assert_recovered_rows(
    publication: &IdlePublication<'_>,
    recovered: &MeterFrame,
) -> Result<(), Box<dyn Error>> {
    let rows = publication.current_rows();
    assert_eq!(rows.len(), recovered.series.len());
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row.series_index, index);
        assert_eq!(row.evidence.status, SeriesStatus::IdleZero);
        assert_eq!(row.provenance.as_ref(), &recovered.series[index].provenance);
    }
    assert_eq!(rows, publication.committed_rows());
    Ok(())
}

#[test]
fn malformed_provenance_and_future_point_in_one_series_have_direct_wire_precedence()
-> Result<(), Box<dyn Error>> {
    let accepted = accepted_frame()?;
    let adverse = MeterFrame {
        watermark_ms: FIX_START_MS + FIX_BUCKET_MS,
        series: vec![malformed_series(future_series().samples)],
        ..accepted.clone()
    };
    let accepted_wire = encode_meter(&accepted)?;
    let adverse_wire = wire_with_malformed_source(&adverse, 0)?;

    assert!(matches!(
        classify_frame(&adverse),
        Err(MeterError::InvalidProvenance)
    ));
    assert!(matches!(
        decode_meter(&adverse_wire),
        Err(MeterError::SampleAfterWatermark(timestamp)) if timestamp == FUTURE_TIMESTAMP
    ));

    let mut direct = IdlePublication::default();
    let prior = direct.replace(&accepted)?.to_vec();
    assert_eq!(prior.len(), 2);
    assert!(matches!(
        direct.replace(&adverse),
        Err(PublicationError::Meter(MeterError::InvalidProvenance))
    ));
    assert!(direct.current_rows().is_empty());
    assert_eq!(direct.committed_rows(), prior.as_slice());

    let mut wire = IdlePublication::default();
    assert_eq!(wire.replace_bytes(&accepted_wire)?, prior.as_slice());
    assert!(matches!(
        wire.replace_bytes(&adverse_wire),
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == FUTURE_TIMESTAMP
    ));
    assert!(wire.current_rows().is_empty());
    assert_eq!(wire.committed_rows(), prior.as_slice());

    let mut recovered = accepted.clone();
    recovered.watermark_ms = FIX_WATERMARK_MS + 1;
    recovered.series[0].provenance.source_evidence_id = "recovered-first".to_owned();
    recovered.series[1].provenance.source_evidence_id = "recovered-second".to_owned();
    direct.replace(&recovered)?;
    wire.replace_bytes(&encode_meter(&recovered)?)?;
    assert_recovered_rows(&direct, &recovered)?;
    assert_recovered_rows(&wire, &recovered)?;
    Ok(())
}

#[test]
fn separate_series_malformed_and_future_precedence_follows_series_order()
-> Result<(), Box<dyn Error>> {
    for future_first in [true, false] {
        let accepted = accepted_frame()?;
        let series = if future_first {
            vec![future_series(), malformed_series(Vec::new())]
        } else {
            vec![malformed_series(Vec::new()), future_series()]
        };
        let malformed_index = usize::from(future_first);
        let adverse = MeterFrame {
            watermark_ms: FIX_START_MS + FIX_BUCKET_MS,
            series,
            ..accepted.clone()
        };
        let adverse_wire = wire_with_malformed_source(&adverse, malformed_index)?;

        match (future_first, classify_frame(&adverse)) {
            (true, Err(MeterError::SampleAfterWatermark(timestamp)))
                if timestamp == FUTURE_TIMESTAMP => {}
            (false, Err(MeterError::InvalidProvenance)) => {}
            (_, Err(error)) => return Err(format!("unexpected direct error: {error:?}").into()),
            (_, Ok(_)) => return Err("expected direct rejection".into()),
        }
        match (future_first, decode_meter(&adverse_wire)) {
            (true, Err(MeterError::SampleAfterWatermark(timestamp)))
                if timestamp == FUTURE_TIMESTAMP => {}
            (false, Err(MeterError::InvalidProvenance)) => {}
            (_, Err(error)) => return Err(format!("unexpected wire error: {error:?}").into()),
            (_, Ok(_)) => return Err("expected wire rejection".into()),
        }
        let mut direct = IdlePublication::default();
        let prior = direct.replace(&accepted)?.to_vec();
        let direct_result = direct.replace(&adverse).map(|_| ());
        match (future_first, direct_result) {
            (true, Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp))))
                if timestamp == FUTURE_TIMESTAMP => {}
            (false, Err(PublicationError::Meter(MeterError::InvalidProvenance))) => {}
            (_, Err(error)) => {
                return Err(format!("unexpected direct publication error: {error:?}").into());
            }
            (_, Ok(())) => return Err("expected direct publication rejection".into()),
        }
        assert!(direct.current_rows().is_empty());
        assert_eq!(direct.committed_rows(), prior.as_slice());

        let mut wire = IdlePublication::default();
        wire.replace(&accepted)?;
        let wire_result = wire.replace_bytes(&adverse_wire).map(|_| ());
        match (future_first, wire_result) {
            (true, Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp))))
                if timestamp == FUTURE_TIMESTAMP => {}
            (false, Err(PublicationError::Meter(MeterError::InvalidProvenance))) => {}
            (_, Err(error)) => {
                return Err(format!("unexpected wire publication error: {error:?}").into());
            }
            (_, Ok(())) => return Err("expected wire publication rejection".into()),
        }
        assert!(wire.current_rows().is_empty());
        assert_eq!(wire.committed_rows(), prior.as_slice());

        let mut recovered = accepted.clone();
        recovered.watermark_ms = FIX_WATERMARK_MS + 1;
        recovered.series[0].provenance.source_evidence_id = "recovered-first".to_owned();
        recovered.series[1].provenance.source_evidence_id = "recovered-second".to_owned();
        direct.replace(&recovered)?;
        wire.replace_bytes(&encode_meter(&recovered)?)?;
        assert_recovered_rows(&direct, &recovered)?;
        assert_recovered_rows(&wire, &recovered)?;
    }
    Ok(())
}
