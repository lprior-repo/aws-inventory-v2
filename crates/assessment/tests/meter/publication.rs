use super::*;
use inventory_assessment::evidence::meter::publication::{
    IdlePublication, PublicationError, PublishedIdleRow,
};

fn zero_series(unit: TimestampUnit, evidence_id: &str) -> SeriesWire {
    let mut provenance = complete_provenance();
    provenance.source_evidence_id = evidence_id.to_owned();
    SeriesWire {
        unit,
        provenance,
        samples: zero_samples(),
    }
}

#[test]
fn equal_watermark_cannot_move_idle_evidence_to_a_different_period() -> Result<(), Box<dyn Error>> {
    let frame = |start, end, width, lag_bound_ms, value| -> Result<MeterFrame, MeterError> {
        Ok(MeterFrame {
            window: Window::new(start, end, width)?,
            watermark_ms: 1_001,
            lag_bound_ms,
            series: vec![SeriesWire {
                unit: TimestampUnit::Millis,
                provenance: generic_provenance(),
                samples: vec![Sample {
                    timestamp_ms: start,
                    value,
                }],
            }],
        })
    };
    for value in [0.0, 1.0] {
        let original = frame(0, 0, 1_000, 1_001, value)?;
        let conflicts = [
            frame(1_000, 1_000, 1_000, 1_001, value)?,
            frame(0, 1, 1_000, 1_001, value)?,
            frame(0, 0, 2_000, 1_001, value)?,
            frame(0, 0, 1_000, 1_002, value)?,
        ];
        let mut publication = IdlePublication::default();
        let prior = publication.replace(&original)?.to_vec();
        assert_eq!(prior.len(), usize::from(value == 0.0));
        let bytes = encode_meter(&original)?;
        for conflict in &conflicts {
            for encoded in [false, true] {
                let result = if encoded {
                    publication.replace_bytes(&encode_meter(conflict)?)
                } else {
                    publication.replace(conflict)
                };
                assert!(matches!(
                    result,
                    Err(PublicationError::WatermarkConflict {
                        watermark_ms: 1_001
                    })
                ));
                assert!(publication.current_rows().is_empty());
                assert_eq!(publication.committed_rows(), prior);
                let period = publication.committed_period().ok_or("missing period")?;
                assert_eq!(period.window, original.window);
                assert_eq!(period.lag_bound_ms, 1_001);
                assert_eq!(period.watermark_ms, 1_001);
                assert_eq!(publication.replace_bytes(&bytes)?, prior);
                assert_eq!(publication.current_rows(), prior);
                assert!(matches!(
                    publication.replace(conflict),
                    Err(PublicationError::WatermarkConflict {
                        watermark_ms: 1_001
                    })
                ));
                assert!(publication.current_rows().is_empty());
                assert_eq!(publication.replace(&original)?, prior);
                assert_eq!(publication.current_rows(), prior);
            }
        }
    }
    Ok(())
}

#[test]
fn higher_watermark_zero_series_replaces_published_idle_for_frame_and_wire()
-> Result<(), Box<dyn Error>> {
    for encoded in [false, true] {
        let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
        let mut empty = fixture_frame(Vec::new())?;
        empty.watermark_ms = accepted.watermark_ms + 1;
        let mut publication = IdlePublication::default();
        let prior = if encoded {
            publication.replace_bytes(&encode_meter(&accepted)?)?
        } else {
            publication.replace(&accepted)?
        }
        .to_vec();
        check_eq!(prior.len(), 1, "initial idle row");

        let replacement = if encoded {
            publication.replace_bytes(&encode_meter(&empty)?)
        } else {
            publication.replace(&empty)
        }?;
        check!(
            replacement.is_empty(),
            "zero-series replacement publishes no rows"
        );
        check!(
            publication.current_rows().is_empty(),
            "zero-series current rows"
        );
        check!(
            publication.committed_rows().is_empty(),
            "zero-series committed rows"
        );
        let period = publication
            .committed_period()
            .ok_or("missing empty period")?;
        check_eq!(period.window, empty.window, "zero-series window");
        check_eq!(
            period.watermark_ms,
            empty.watermark_ms,
            "zero-series watermark"
        );
        check_eq!(
            period.lag_bound_ms,
            empty.lag_bound_ms,
            "zero-series lag bound"
        );

        let stale = if encoded {
            publication.replace_bytes(&encode_meter(&accepted)?)
        } else {
            publication.replace(&accepted)
        };
        check!(
            matches!(
                stale,
                Err(PublicationError::WatermarkRegression { committed_ms, attempted_ms })
                    if committed_ms == empty.watermark_ms && attempted_ms == accepted.watermark_ms
            ),
            "prior idle frame cannot replace the empty higher-watermark commit"
        );
        check!(
            publication.current_rows().is_empty(),
            "stale frame clears current rows"
        );
        check!(
            publication.committed_rows().is_empty(),
            "stale frame preserves empty commit"
        );
    }
    Ok(())
}

#[test]
fn same_watermark_zero_series_conflict_retains_commit_and_recovers_next_period()
-> Result<(), Box<dyn Error>> {
    for encoded in [false, true] {
        let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
        let empty = fixture_frame(Vec::new())?;
        let mut recovered =
            fixture_frame(vec![zero_series(TimestampUnit::Seconds, "recovered-idle")])?;
        recovered.watermark_ms = accepted.watermark_ms + 1;
        let mut publication = IdlePublication::default();
        let prior = if encoded {
            publication.replace_bytes(&encode_meter(&accepted)?)?
        } else {
            publication.replace(&accepted)?
        }
        .to_vec();
        check_eq!(prior.len(), 1, "initial idle row");

        let conflict = if encoded {
            publication.replace_bytes(&encode_meter(&empty)?)
        } else {
            publication.replace(&empty)
        };
        check!(
            matches!(
                conflict,
                Err(PublicationError::WatermarkConflict { watermark_ms })
                    if watermark_ms == accepted.watermark_ms
            ),
            "same-watermark zero-series replacement conflicts with committed idle rows"
        );
        check!(
            publication.current_rows().is_empty(),
            "conflict clears current rows"
        );
        check_eq!(
            publication.committed_rows(),
            prior.as_slice(),
            "conflict retains commit"
        );
        let period = publication
            .committed_period()
            .ok_or("missing prior period")?;
        check_eq!(
            period.window,
            accepted.window,
            "conflict retains prior window"
        );
        check_eq!(
            period.watermark_ms,
            accepted.watermark_ms,
            "conflict retains watermark"
        );
        check_eq!(
            period.lag_bound_ms,
            accepted.lag_bound_ms,
            "conflict retains lag bound"
        );

        let replay = if encoded {
            publication.replace_bytes(&encode_meter(&accepted)?)?
        } else {
            publication.replace(&accepted)?
        };
        check_eq!(
            replay,
            prior.as_slice(),
            "exact replay restores committed rows"
        );
        check_eq!(
            publication.current_rows(),
            prior.as_slice(),
            "replay restores current rows"
        );

        let next_period = if encoded {
            publication.replace_bytes(&encode_meter(&recovered)?)?
        } else {
            publication.replace(&recovered)?
        };
        let [idle] = next_period else {
            return Err("expected one idle row from next-period recovery".into());
        };
        check_eq!(
            idle.provenance.source_evidence_id.as_str(),
            "recovered-idle",
            "next-period recovery provenance"
        );
        check_eq!(
            idle.timestamp_unit,
            TimestampUnit::Seconds,
            "next-period timestamp unit"
        );
        check_eq!(
            idle.evidence,
            prior[0].evidence,
            "next-period idle evidence"
        );
        check_eq!(
            publication.current_rows(),
            publication.committed_rows(),
            "recovery replaces current and committed rows together"
        );
        let [current] = publication.current_rows() else {
            return Err("expected one current row after recovery".into());
        };
        check_eq!(
            current.provenance.source_evidence_id.as_str(),
            "recovered-idle",
            "recovery replaces the previously committed observation"
        );

        let stale = if encoded {
            publication.replace_bytes(&encode_meter(&empty)?)
        } else {
            publication.replace(&empty)
        };
        check!(
            matches!(
                stale,
                Err(PublicationError::WatermarkRegression { committed_ms, attempted_ms })
                    if committed_ms == recovered.watermark_ms && attempted_ms == accepted.watermark_ms
            ),
            "same-watermark conflict cannot overwrite the recovered next-period commit"
        );
        check!(
            publication.current_rows().is_empty(),
            "stale conflict clears current rows"
        );
        let [committed] = publication.committed_rows() else {
            return Err("expected recovered commit to survive stale conflict".into());
        };
        check_eq!(
            committed.provenance.source_evidence_id.as_str(),
            "recovered-idle",
            "stale conflict preserves recovered commit"
        );
    }
    Ok(())
}

#[test]
fn verified_idle_is_published_with_exact_replay() -> Result<(), Box<dyn Error>> {
    let millis = zero_series(TimestampUnit::Millis, "idle-ms");
    let mut seconds = zero_series(TimestampUnit::Seconds, "idle-s");
    seconds.samples.push(Sample {
        timestamp_ms: FIX_START_MS + 3 * FIX_BUCKET_MS,
        value: 0.0,
    });
    let frame = fixture_frame(vec![millis, seconds])?;
    let mut invalid = frame.clone();
    invalid.series[1].unit = TimestampUnit::Millis;
    invalid.series[1].samples.push(Sample {
        timestamp_ms: FIX_START_MS + 4 * FIX_BUCKET_MS,
        value: 0.0,
    });
    let decoded = decode_meter(&encode_meter(&frame)?)?;
    let mut publication = IdlePublication::default();
    let expected = [
        (TimestampUnit::Millis, "idle-ms", 0),
        (TimestampUnit::Seconds, "idle-s", 1),
    ];
    let first_attempt = publication.replace(&decoded)?.to_vec();
    check_eq!(first_attempt.len(), expected.len(), "published row count");
    for (row, (unit, id, duplicates)) in first_attempt.iter().zip(expected) {
        check_eq!(row.timestamp_unit, unit, "published timestamp unit");
        check_eq!(
            row.provenance.source_evidence_id.as_str(),
            id,
            "source link"
        );
        check_eq!(
            row.evidence,
            SeriesEvidence {
                status: SeriesStatus::IdleZero,
                expected_buckets: 4,
                present_buckets: 4,
                missing_buckets: 0,
                deduped_duplicates: duplicates,
                conflicting_buckets: 0,
            },
            "published evidence"
        );
    }
    check_eq!(
        publication.current_rows(),
        first_attempt.as_slice(),
        "current view matches replacement"
    );
    check_eq!(
        publication.committed_rows(),
        first_attempt.as_slice(),
        "committed view matches replacement"
    );
    let retry = publication.replace(&decoded)?;
    check_eq!(
        retry,
        first_attempt.as_slice(),
        "retry preserves published rows"
    );

    let mut permuted_frame = frame.clone();
    permuted_frame.series.reverse();
    for series in &mut permuted_frame.series {
        series.samples.reverse();
    }
    let mut missing = zero_series(TimestampUnit::Millis, "missing");
    missing.samples.clear();
    permuted_frame.series.insert(1, missing);
    let mut permuted_publication = IdlePublication::default();
    let permuted_wire = encode_meter(&permuted_frame)?;
    let permuted_expected = [
        (0, TimestampUnit::Seconds, "idle-s", 1),
        (2, TimestampUnit::Millis, "idle-ms", 0),
    ];
    for _ in 0..2 {
        let permuted_rows = permuted_publication.replace_bytes(&permuted_wire)?;
        check_eq!(
            permuted_rows.len(),
            permuted_expected.len(),
            "permuted row count"
        );
        for (row, (series_index, unit, id, duplicates)) in
            permuted_rows.iter().zip(permuted_expected)
        {
            check_eq!(row.series_index, series_index, "original wire series index");
            check_eq!(row.timestamp_unit, unit, "permuted publication order");
            check_eq!(
                row.provenance.source_evidence_id.as_str(),
                id,
                "permuted source link"
            );
            check_eq!(
                row.evidence,
                SeriesEvidence {
                    status: SeriesStatus::IdleZero,
                    expected_buckets: 4,
                    present_buckets: 4,
                    missing_buckets: 0,
                    deduped_duplicates: duplicates,
                    conflicting_buckets: 0,
                },
                "permuted evidence"
            );
        }
    }

    match publication.replace(&invalid) {
        Err(PublicationError::Meter(MeterError::SampleOutsideWindow)) => {}
        other => return Err(format!("expected adjacent-end rejection, got {other:?}").into()),
    }
    check!(
        publication.current_rows().is_empty(),
        "rejection clears current view"
    );
    check_eq!(
        publication.committed_rows(),
        first_attempt.as_slice(),
        "rejection preserves last commit"
    );
    Ok(())
}

fn assert_conflict_retains_commit_and_replays<'frame>(
    publication: &mut IdlePublication<'frame>,
    accepted: &'frame MeterFrame,
    conflict: &'frame MeterFrame,
    committed: &[PublishedIdleRow<'frame>],
) -> Result<(), Box<dyn Error>> {
    match publication.replace(conflict) {
        Err(PublicationError::WatermarkConflict { watermark_ms })
            if watermark_ms == accepted.watermark_ms => {}
        other => {
            return Err(format!("expected exact same-watermark conflict, got {other:?}").into());
        }
    }
    check!(
        publication.current_rows().is_empty(),
        "conflict clears current rows"
    );
    check_eq!(
        publication.committed_rows(),
        committed,
        "conflict retains commit"
    );
    check_eq!(
        publication.replace(accepted)?,
        committed,
        "exact replay restores committed rows"
    );
    check_eq!(
        publication.current_rows(),
        committed,
        "exact replay restores current rows"
    );
    Ok(())
}

fn assert_unit_change_preserves_normalized_evidence(
    accepted: &MeterFrame,
    changed_unit: &MeterFrame,
) -> Result<(), Box<dyn Error>> {
    check_eq!(
        accepted.window,
        changed_unit.window,
        "unit change preserves window"
    );
    check_eq!(
        accepted.watermark_ms,
        changed_unit.watermark_ms,
        "unit change preserves watermark"
    );
    check_eq!(
        accepted.lag_bound_ms,
        changed_unit.lag_bound_ms,
        "unit change preserves lag bound"
    );
    check_eq!(
        accepted.series.len(),
        changed_unit.series.len(),
        "unit change preserves series count"
    );
    check_eq!(
        accepted.series[0].unit,
        TimestampUnit::Millis,
        "original timestamp unit"
    );
    check_eq!(
        changed_unit.series[0].unit,
        TimestampUnit::Seconds,
        "changed timestamp unit"
    );
    check_eq!(
        accepted.series[1].unit,
        changed_unit.series[1].unit,
        "other timestamp unit unchanged"
    );
    for (original, changed) in accepted.series.iter().zip(&changed_unit.series) {
        check_eq!(
            original.provenance,
            changed.provenance,
            "unit change preserves provenance"
        );
        check_eq!(
            original.samples,
            changed.samples,
            "unit change preserves samples"
        );
        for (original_sample, changed_sample) in original.samples.iter().zip(&changed.samples) {
            check_eq!(
                original_sample.timestamp_ms,
                changed_sample.timestamp_ms,
                "unit change preserves normalized time"
            );
            check_eq!(
                changed_sample.timestamp_ms % 1_000,
                0,
                "normalized time remains seconds-aligned"
            );
        }
    }
    let original = classify_frame(accepted)?;
    let changed = classify_frame(changed_unit)?;
    check_eq!(
        original.len(),
        changed.len(),
        "unit change preserves evidence row count"
    );
    for (current_original, current_changed) in original.iter().zip(&changed) {
        check_eq!(
            current_original.provenance,
            current_changed.provenance,
            "unit change preserves classified provenance"
        );
        check_eq!(
            current_original.evidence,
            current_changed.evidence,
            "unit change preserves evidence"
        );
    }
    Ok(())
}

#[test]
fn same_session_sample_permutation_replays_but_row_and_unit_changes_conflict()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![
        zero_series(TimestampUnit::Millis, "first-idle"),
        zero_series(TimestampUnit::Millis, "second-idle"),
    ])?;
    let mut publication = IdlePublication::default();
    let committed = publication.replace(&accepted)?.to_vec();
    check_eq!(committed.len(), 2, "initial committed rows");

    let mut permuted_samples = accepted.clone();
    for series in &mut permuted_samples.series {
        series.samples.reverse();
    }
    check_eq!(
        publication.replace(&permuted_samples)?,
        committed.as_slice(),
        "sample permutation replay"
    );
    check_eq!(
        publication.current_rows(),
        committed.as_slice(),
        "sample replay current rows"
    );

    let mut permuted_rows = accepted.clone();
    permuted_rows.series.reverse();
    assert_conflict_retains_commit_and_replays(
        &mut publication,
        &accepted,
        &permuted_rows,
        &committed,
    )?;

    let mut changed_unit = accepted.clone();
    changed_unit.series[0].unit = TimestampUnit::Seconds;
    assert_unit_change_preserves_normalized_evidence(&accepted, &changed_unit)?;
    assert_conflict_retains_commit_and_replays(
        &mut publication,
        &accepted,
        &changed_unit,
        &committed,
    )?;

    let mut recovered = accepted.clone();
    recovered.watermark_ms += 1;
    recovered.series[0].provenance.source_evidence_id = "recovered-idle".to_owned();
    let recovered_rows = publication.replace(&recovered)?;
    check_eq!(recovered_rows.len(), 2, "higher-watermark recovery rows");
    check_eq!(
        recovered_rows[0].provenance.source_evidence_id.as_str(),
        "recovered-idle",
        "recovery provenance"
    );
    check_eq!(
        publication.current_rows(),
        publication.committed_rows(),
        "recovery replaces current and committed rows"
    );
    check_eq!(
        publication
            .committed_period()
            .ok_or("missing recovered period")?
            .watermark_ms,
        recovered.watermark_ms,
        "higher-watermark recovery period"
    );
    Ok(())
}

#[test]
fn trailing_wire_bytes_clear_current_rows_and_allow_fresh_recovery() -> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
    let mut bytes = encode_meter(&accepted)?;
    let mut recovered = fixture_frame(vec![zero_series(TimestampUnit::Seconds, "recovered-idle")])?;
    recovered.watermark_ms = accepted.watermark_ms + 1;
    let mut publication = IdlePublication::default();
    let [prior] = publication.replace_bytes(&bytes)? else {
        return Err("expected one prior idle row".into());
    };
    check_eq!(
        prior.provenance.source_evidence_id.as_str(),
        "prior-idle",
        "initial byte publication"
    );
    let expected_evidence = prior.evidence;

    let accepted_len = bytes.len();
    bytes.push(0);
    match publication.replace_bytes(&bytes) {
        Err(PublicationError::Meter(MeterError::TrailingData(offset))) => {
            check_eq!(offset, accepted_len, "trailing byte offset");
        }
        other => return Err(format!("expected trailing-data rejection, got {other:?}").into()),
    }
    check!(
        publication.current_rows().is_empty(),
        "trailing data clears current rows"
    );
    let [committed] = publication.committed_rows() else {
        return Err("expected trailing data to preserve the prior commit".into());
    };
    check_eq!(
        committed.provenance.source_evidence_id.as_str(),
        "prior-idle",
        "commit survives malformed bytes"
    );
    check_eq!(
        committed.evidence,
        expected_evidence,
        "committed evidence is unchanged"
    );

    bytes.truncate(accepted_len);
    let [replayed] = publication.replace_bytes(&bytes)? else {
        return Err("expected equal-watermark byte replay to republish idle".into());
    };
    check_eq!(
        replayed.provenance.source_evidence_id.as_str(),
        "prior-idle",
        "replay source link"
    );
    check_eq!(
        replayed.evidence,
        expected_evidence,
        "replayed evidence is unchanged"
    );

    bytes = encode_meter(&recovered)?;
    publication.replace_bytes(&bytes)?;
    let [idle] = publication.current_rows() else {
        return Err("expected one recovered idle row".into());
    };
    check_eq!(
        idle.provenance.source_evidence_id.as_str(),
        "recovered-idle",
        "fresh recovery source link"
    );
    check_eq!(
        idle.timestamp_unit,
        TimestampUnit::Seconds,
        "fresh recovery unit"
    );
    check_eq!(
        idle.evidence,
        expected_evidence,
        "fresh recovery idle evidence"
    );
    check_eq!(
        publication.committed_rows(),
        publication.current_rows(),
        "fresh recovery replaces historical commit"
    );
    Ok(())
}

#[test]
fn partial_and_unverified_rows_do_not_publish_idle_or_retain_stale_rows()
-> Result<(), Box<dyn Error>> {
    const INTERIOR_BUCKET_MS: i64 = FIX_START_MS + FIX_BUCKET_MS;
    const TAIL_BUCKET_MS: i64 = FIX_START_MS + 3 * FIX_BUCKET_MS;
    let missing_bucket = || {
        let mut series = zero_series(TimestampUnit::Millis, "missing-bucket");
        series
            .samples
            .retain(|sample| sample.timestamp_ms != INTERIOR_BUCKET_MS);
        series
    };
    let missing_tail = || {
        let mut series = zero_series(TimestampUnit::Millis, "missing-tail");
        series
            .samples
            .retain(|sample| sample.timestamp_ms != TAIL_BUCKET_MS);
        series
    };
    let mut tail_frame = fixture_frame(vec![missing_tail()])?;
    tail_frame.lag_bound_ms = 2 * FIX_BUCKET_MS;
    let classified = classify_frame(&tail_frame)?;
    let [tail] = classified.as_slice() else {
        return Err("expected tail-gap classification".into());
    };
    check_eq!(
        tail.evidence,
        SeriesEvidence {
            status: SeriesStatus::Partial,
            expected_buckets: 4,
            present_buckets: 3,
            missing_buckets: 1,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        },
        "incomplete CloudWatch tail is partial evidence"
    );
    let partial_source = || {
        let mut series = zero_series(TimestampUnit::Millis, "partial-source");
        series.provenance.completeness = SourceCompleteness::Partial {
            explanation: "provider reported a partial response".to_owned(),
            evidence_id: "partial-source".to_owned(),
        };
        series
    };
    let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
    let mut mixed = fixture_frame(vec![
        missing_bucket(),
        missing_tail(),
        zero_series(TimestampUnit::Millis, "current-idle"),
        partial_source(),
    ])?;
    let mut unknown = zero_series(TimestampUnit::Millis, "no-resource");
    unknown.provenance.scope = ResourceScope::Unknown {
        explanation: "resource not reported".to_owned(),
        evidence_id: "inventory-2".to_owned(),
    };
    let mut excluded = zero_series(TimestampUnit::Millis, "not-eligible");
    excluded.provenance.eligibility = ResourceEligibility::Ineligible {
        explanation: "resource excluded by policy".to_owned(),
        evidence_id: "policy-1".to_owned(),
    };
    let mut adverse = fixture_frame(vec![
        missing_bucket(),
        missing_tail(),
        partial_source(),
        unknown,
        excluded,
    ])?;
    mixed.watermark_ms = accepted.watermark_ms + 1;
    adverse.watermark_ms = accepted.watermark_ms + 2;
    let adverse_bytes = encode_meter(&adverse)?;
    let resolved_adverse = decode_meter(&adverse_bytes)?;
    let mut wire = IdlePublication::default();
    assert_eq!(wire.replace_bytes(&encode_meter(&accepted)?)?.len(), 1);
    assert!(wire.replace_bytes(&adverse_bytes)?.is_empty());
    assert!(wire.current_rows().is_empty());
    assert!(wire.committed_rows().is_empty());
    let period = wire.committed_period().ok_or("missing empty commit")?;
    assert_eq!(period.window, resolved_adverse.window);
    assert_eq!(period.watermark_ms, resolved_adverse.watermark_ms);
    assert_eq!(period.lag_bound_ms, resolved_adverse.lag_bound_ms);
    assert!(matches!(
        wire.replace_bytes(&encode_meter(&accepted)?),
        Err(PublicationError::WatermarkRegression { committed_ms, attempted_ms })
            if committed_ms == resolved_adverse.watermark_ms && attempted_ms == accepted.watermark_ms
    ));
    assert!(wire.current_rows().is_empty());
    assert!(wire.committed_rows().is_empty());
    let mut publication = IdlePublication::default();
    publication.replace(&accepted)?;
    let [idle] = publication.replace(&mixed)? else {
        return Err("expected only the verified idle row after a higher-watermark recovery".into());
    };
    check_eq!(
        idle.provenance.source_evidence_id.as_str(),
        "current-idle",
        "mixed frame replaces the previous idle evidence"
    );
    check_eq!(
        publication.committed_rows(),
        publication.current_rows(),
        "mixed replacement commits current rows"
    );
    check!(
        publication.replace(&resolved_adverse)?.is_empty(),
        "no idle publication for a frame containing only partial or unverified evidence"
    );
    check!(
        publication.current_rows().is_empty(),
        "no current idle rows"
    );
    check!(
        publication.committed_rows().is_empty(),
        "successful adverse frame replaces the commit"
    );
    match publication.replace(&accepted) {
        Err(PublicationError::WatermarkRegression {
            committed_ms,
            attempted_ms,
        }) => {
            check_eq!(
                committed_ms,
                resolved_adverse.watermark_ms,
                "empty commit advances the watermark"
            );
            check_eq!(
                attempted_ms,
                accepted.watermark_ms,
                "older idle frame cannot return"
            );
        }
        other => {
            return Err(
                format!("expected empty-commit regression rejection, got {other:?}").into(),
            );
        }
    }
    check!(
        publication.current_rows().is_empty(),
        "stale frame cannot restore current rows"
    );
    check!(
        publication.committed_rows().is_empty(),
        "stale frame cannot restore committed rows"
    );
    Ok(())
}

#[test]
fn invalid_late_observation_clears_current_and_preserves_commit_until_recovery()
-> Result<(), Box<dyn Error>> {
    const OUTSIDE_WINDOW_MS: i64 = FIX_START_MS + 4 * FIX_BUCKET_MS;
    let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
    let mut invalid_tail = zero_series(TimestampUnit::Millis, "invalid-tail");
    invalid_tail.samples.push(Sample {
        timestamp_ms: OUTSIDE_WINDOW_MS,
        value: 0.0,
    });
    let mut invalid = fixture_frame(vec![
        zero_series(TimestampUnit::Millis, "uncommitted-prefix"),
        invalid_tail,
    ])?;
    invalid.watermark_ms = accepted.watermark_ms + 2;
    let mut recovered = fixture_frame(vec![zero_series(TimestampUnit::Seconds, "recovered-idle")])?;
    recovered.watermark_ms = accepted.watermark_ms + 1;
    let mut publication = IdlePublication::default();
    let [prior] = publication.replace(&accepted)? else {
        return Err("expected one prior idle row".into());
    };
    let prior_copy = prior.clone();

    match publication.replace(&invalid) {
        Err(PublicationError::Meter(MeterError::SampleOutsideWindow)) => {}
        other => return Err(format!("expected out-of-window rejection, got {other:?}").into()),
    }
    check!(
        publication.current_rows().is_empty(),
        "late rejection clears current view"
    );
    check_eq!(
        publication.committed_rows(),
        std::slice::from_ref(&prior_copy),
        "late rejection preserves last commit"
    );

    publication.replace(&recovered)?;
    let [idle] = publication.current_rows() else {
        return Err("expected one recovered idle row".into());
    };
    check_eq!(
        idle.provenance.source_evidence_id.as_str(),
        "recovered-idle",
        "recovery replaces prior state"
    );
    check_eq!(
        idle.timestamp_unit,
        TimestampUnit::Seconds,
        "recovered unit"
    );
    check_eq!(
        idle.evidence,
        prior_copy.evidence,
        "recovered idle evidence"
    );
    check_eq!(
        publication.committed_rows(),
        publication.current_rows(),
        "recovery commits current rows"
    );
    Ok(())
}

#[test]
fn future_samples_and_valid_regressions_preserve_the_committed_evidence()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
    let committed_watermark = accepted.watermark_ms;
    let mut future_frame =
        fixture_frame(vec![zero_series(TimestampUnit::Millis, "future-sample")])?;
    future_frame.window = Window::new(
        FIX_START_MS,
        committed_watermark + FIX_BUCKET_MS,
        FIX_BUCKET_MS,
    )?;
    future_frame.series[0].samples.push(Sample {
        timestamp_ms: committed_watermark,
        value: 0.0,
    });
    let mut future_attempt = future_frame.clone();
    future_attempt.watermark_ms = committed_watermark - 1;
    let mut future_bytes = encode_meter(&future_frame)?;
    let committed_wire = committed_watermark.to_be_bytes();
    let watermark_offset = future_bytes
        .windows(9)
        .position(|encoded| encoded[0] == 0x1b && encoded[1..] == committed_wire[..])
        .ok_or("encoded watermark not found")?;
    future_bytes[watermark_offset + 1..watermark_offset + 9]
        .copy_from_slice(&future_attempt.watermark_ms.to_be_bytes());
    let mut valid_regression = accepted.clone();
    valid_regression.watermark_ms = committed_watermark - 1;
    let valid_regression_bytes = encode_meter(&valid_regression)?;
    let mut publication = IdlePublication::default();
    let expected = publication.replace(&accepted)?.to_vec();
    check_eq!(expected.len(), 1, "initial watermark publishes idle");

    match publication.replace(&future_attempt) {
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == committed_watermark => {}
        other => return Err(format!("expected future-sample rejection, got {other:?}").into()),
    }
    check!(
        publication.current_rows().is_empty(),
        "future direct rejection clears current rows"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "future direct rejection preserves committed evidence"
    );

    match publication.replace_bytes(&future_bytes) {
        Err(PublicationError::Meter(MeterError::SampleAfterWatermark(timestamp)))
            if timestamp == committed_watermark => {}
        other => {
            return Err(format!("expected future-sample wire rejection, got {other:?}").into());
        }
    }
    check!(
        publication.current_rows().is_empty(),
        "future wire rejection clears current rows"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "future wire rejection preserves committed evidence"
    );

    match publication.replace(&valid_regression) {
        Err(PublicationError::WatermarkRegression {
            committed_ms,
            attempted_ms,
        }) => {
            check_eq!(
                committed_ms,
                committed_watermark,
                "direct regression committed watermark"
            );
            check_eq!(
                attempted_ms,
                committed_watermark - 1,
                "direct regression attempted watermark"
            );
        }
        other => {
            return Err(
                format!("expected valid direct regression rejection, got {other:?}").into(),
            );
        }
    }
    check!(
        publication.current_rows().is_empty(),
        "valid direct regression clears current rows"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "valid direct regression preserves committed evidence"
    );

    match publication.replace_bytes(&valid_regression_bytes) {
        Err(PublicationError::WatermarkRegression {
            committed_ms,
            attempted_ms,
        }) => {
            check_eq!(
                committed_ms,
                committed_watermark,
                "wire regression committed watermark"
            );
            check_eq!(
                attempted_ms,
                committed_watermark - 1,
                "wire regression attempted watermark"
            );
        }
        other => {
            return Err(format!("expected valid wire regression rejection, got {other:?}").into());
        }
    }
    check!(
        publication.current_rows().is_empty(),
        "valid wire regression clears current rows"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "valid wire regression preserves committed evidence"
    );
    Ok(())
}

#[test]
fn watermark_regression_preserves_commit_until_equal_replay_or_higher_recovery()
-> Result<(), Box<dyn Error>> {
    let accepted = fixture_frame(vec![zero_series(TimestampUnit::Millis, "prior-idle")])?;
    let mut stale = fixture_frame(vec![zero_series(TimestampUnit::Millis, "stale-idle")])?;
    stale.watermark_ms = accepted.watermark_ms - 1;
    let stale_bytes = encode_meter(&stale)?;
    let mut recovered = fixture_frame(vec![zero_series(TimestampUnit::Seconds, "new-idle")])?;
    recovered.watermark_ms = accepted.watermark_ms + 1;
    let mut publication = IdlePublication::default();
    let expected = publication.replace(&accepted)?.to_vec();
    check_eq!(expected.len(), 1, "initial watermark publishes idle");

    match publication.replace(&stale) {
        Err(PublicationError::WatermarkRegression {
            committed_ms,
            attempted_ms,
        }) => {
            check_eq!(
                committed_ms,
                accepted.watermark_ms,
                "committed watermark on regression"
            );
            check_eq!(
                attempted_ms,
                stale.watermark_ms,
                "attempted watermark on regression"
            );
        }
        other => return Err(format!("expected frame regression rejection, got {other:?}").into()),
    }
    check!(
        publication.current_rows().is_empty(),
        "regression clears the current view"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "regression retains the commit"
    );
    check_eq!(
        publication.replace(&accepted)?,
        expected.as_slice(),
        "equal replay restores current rows"
    );

    check!(
        matches!(
            publication.replace_bytes(&stale_bytes),
            Err(PublicationError::WatermarkRegression { .. })
        ),
        "wire replay shares the watermark guard"
    );
    check!(
        publication.current_rows().is_empty(),
        "stale wire frame clears the current view"
    );
    check_eq!(
        publication.committed_rows(),
        expected.as_slice(),
        "stale wire frame retains the commit"
    );

    let [idle] = publication.replace_bytes(&encode_meter(&recovered)?)? else {
        return Err("expected idle recovery above the last committed watermark".into());
    };
    check_eq!(
        idle.provenance.source_evidence_id.as_str(),
        "new-idle",
        "higher commit replaces old provenance"
    );
    check_eq!(
        idle.timestamp_unit,
        TimestampUnit::Seconds,
        "higher commit preserves the timestamp unit"
    );
    check_eq!(
        idle.evidence.status,
        SeriesStatus::IdleZero,
        "higher valid frame recovers idle"
    );
    check!(
        matches!(
            publication.replace(&accepted),
            Err(PublicationError::WatermarkRegression { .. })
        ),
        "byte commit also advances the frame watermark guard"
    );
    check!(
        publication.current_rows().is_empty(),
        "old frame cannot overwrite the higher commit"
    );
    let [next_idle] = publication.committed_rows() else {
        return Err("expected the higher commit to survive regression".into());
    };
    check_eq!(
        next_idle.provenance.source_evidence_id.as_str(),
        "new-idle",
        "higher commit survives regression"
    );
    Ok(())
}

#[test]
fn idle_publication_waits_until_watermark_passes_inclusive_window_end() -> Result<(), Box<dyn Error>>
{
    const END_MS: i64 = FIX_START_MS + FIX_BUCKET_MS - 1;
    let series = SeriesWire {
        unit: TimestampUnit::Millis,
        provenance: SeriesProvenance {
            source_evidence_id: "window-edge".to_owned(),
            ..generic_provenance()
        },
        samples: vec![Sample {
            timestamp_ms: FIX_START_MS,
            value: 0.0,
        }],
    };
    let mut frame = MeterFrame {
        window: Window::new(FIX_START_MS, END_MS, FIX_BUCKET_MS)?,
        watermark_ms: END_MS,
        lag_bound_ms: FIX_LAG_MS,
        series: vec![series],
    };
    let mut publication = IdlePublication::default();

    let at_end = publication.replace_bytes(&encode_meter(&frame)?)?;
    check!(
        at_end.is_empty(),
        "inclusive window end is not yet a closed observation period"
    );
    check!(
        publication.current_rows().is_empty(),
        "inclusive window end publishes no current idle row"
    );
    check!(
        publication.committed_rows().is_empty(),
        "inclusive window end publishes no committed idle row"
    );

    frame.watermark_ms = END_MS + 1;
    let [idle] = publication.replace(&frame)? else {
        return Err("expected idle publication after the inclusive window end".into());
    };
    check_eq!(
        idle.provenance.source_evidence_id.as_str(),
        "window-edge",
        "window-end source link"
    );
    check_eq!(
        idle.evidence,
        SeriesEvidence {
            status: SeriesStatus::IdleZero,
            expected_buckets: 1,
            present_buckets: 1,
            missing_buckets: 0,
            deduped_duplicates: 0,
            conflicting_buckets: 0,
        },
        "exact window closure publishes complete zero evidence"
    );
    Ok(())
}
