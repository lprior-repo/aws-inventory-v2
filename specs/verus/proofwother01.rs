#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wother01.rs"]
mod production;

use vstd::prelude::*;

verus! {
    use production::decision::{
        classify_decision, series_validation_spec, reading_threshold_spec, validate_series,
        MetricReading, MetricUnit, NotAssessedReason, Sample, SeriesDecision, DAY_MS, MAX_COUNT,
    };
    use production::spec;
    use production::{
        classify_cache, classify_redshift, CacheInput, CloudEngine, MetricIdentity,
        MetricScope, MetricStatistic, NodeEvidence, RedshiftInput, Series,
    };

    /// Unroll `series_validation_spec` one day at a time. Each step is decided
    /// by a point comparison the SMT solver handles directly; only the
    /// `reading_threshold_spec` decision needs a bounded compute, so the
    /// recursion never enters the arithmetic evaluator.
    proof fn unroll_series_step(
        samples: Seq<Sample>,
        index: int,
        unit: MetricUnit,
        threshold: MetricReading,
        start: i64,
        end: i64,
        all_zero: bool,
    ) -> (step: Result<bool, NotAssessedReason>)
        requires
            index < samples.len(),
            samples[index].timestamp_ms == start + (index as i64) * DAY_MS,
            start <= samples[index].timestamp_ms < end,
        ensures
            step == series_validation_spec(samples, index, unit, threshold, start, end, all_zero),
            step is Ok || step == Err(NotAssessedReason::ValueOutOfRange),
        decreases samples.len() - index,
    {
        let sample = samples[index];
        let at = reading_threshold_spec(sample.reading, unit, threshold);
        assert(at == Ok(true) || at == Ok(false) || at == Err(NotAssessedReason::ValueOutOfRange))
            by (compute);
        if at is Ok {
            return series_validation_spec(
                samples,
                index + 1,
                unit,
                threshold,
                start,
                end,
                all_zero && at.unwrap(),
            );
        } else {
            return at;
        }
    }

    /// Fold the thirty-day window through the unroll step, preserving the
    /// exact result so callers never evaluate the recursive spec body.
    proof fn unroll_full_window(
        samples: Seq<Sample>,
        unit: MetricUnit,
        threshold: MetricReading,
        start: i64,
        end: i64,
    ) -> (result: Result<bool, NotAssessedReason>)
        requires
            samples.len() == 30,
            forall|i: int|
                0 <= i < 30
                    && samples[i].timestamp_ms == start + (i as i64) * DAY_MS
                    && start <= samples[i].timestamp_ms < end,
        ensures
            result == series_validation_spec(samples, 0, unit, threshold, start, end, true),
        decreases 30 - 0,
    {
        let mut index: int = 0;
        let mut folded: Result<bool, NotAssessedReason> = Ok(true);
        while index < 30
            invariant
                0 <= index <= 30,
                forall|i: int| 0 <= i < 30 && {
                    let _ = i;
                    true
                },
                forall|i: int|
                    index <= i < 30
                        ==> samples[i].timestamp_ms == start + (i as i64) * DAY_MS
                            && start <= samples[i].timestamp_ms < end,
                folded == series_validation_spec(
                    samples, index, unit, threshold, start, end, true,
                ),
            ensures
                folded == series_validation_spec(samples, 30, unit, threshold, start, end, true),
        {
            let step = unroll_series_step(
                samples,
                index,
                unit,
                threshold,
                start,
                end,
                true,
            );
            folded = match step {
                Ok(at_threshold) => {
                    index = index + 1;
                    Ok(at_threshold && true)
                }
                Err(reason) => {
                    return Err(reason);
                }
            };
        }
        result = folded;
    }

    const WINDOW_START: i64 = 0;
    const WINDOW_END: i64 = 30_i64 * DAY_MS;

    fn cache_thirty_zero_days_are_idle() -> (decision: SeriesDecision)
        ensures decision == SeriesDecision::Idle,
    {
        let samples = vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 1 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 2 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 3 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 4 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 5 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 6 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 7 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 8 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 9 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 10 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 11 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 12 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 13 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 14 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 15 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 16 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 17 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 18 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 19 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 20 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 21 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 22 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 23 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 24 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 25 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 26 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 27 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 28 * DAY_MS, reading: MetricReading::Count(0) },
            Sample { timestamp_ms: 29 * DAY_MS, reading: MetricReading::Count(0) },
        ];
        let validated = validate_series(
            &samples,
            MetricUnit::Count,
            MetricReading::Count(0),
            WINDOW_START,
            WINDOW_END,
        );
        let decision = classify_decision(validated);
        proof! {
            unroll_full_window(
                samples@, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END,
            );
            assert(validated == series_validation_spec(
                samples@, 0, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END, true,
            ));
            assert(validated == Ok(true));
            assert(decision == SeriesDecision::Idle);
        }
        decision
    }

    fn cache_thirty_active_days_are_not_idle() -> (decision: SeriesDecision)
        ensures decision == SeriesDecision::Active,
    {
        let samples = vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 1 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 2 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 3 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 4 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 5 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 6 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 7 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 8 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 9 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 10 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 11 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 12 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 13 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 14 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 15 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 16 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 17 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 18 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 19 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 20 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 21 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 22 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 23 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 24 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 25 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 26 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 27 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 28 * DAY_MS, reading: MetricReading::Count(1) },
            Sample { timestamp_ms: 29 * DAY_MS, reading: MetricReading::Count(1) },
        ];
        let validated = validate_series(
            &samples,
            MetricUnit::Count,
            MetricReading::Count(0),
            WINDOW_START,
            WINDOW_END,
        );
        let decision = classify_decision(validated);
        proof! {
            unroll_full_window(
                samples@, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END,
            );
            assert(validated == series_validation_spec(
                samples@, 0, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END, true,
            ));
            assert(validated == Ok(false));
            assert(decision == SeriesDecision::Active);
        }
        decision
    }

    fn redshift_positive_cpu_is_active() -> (decision: SeriesDecision)
        ensures decision == SeriesDecision::Active,
    {
        let samples = vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 1 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 2 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 3 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 4 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 5 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 6 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 7 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 8 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 9 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 10 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 11 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 12 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 13 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 14 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 15 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 16 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 17 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 18 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 19 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 20 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 21 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 22 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 23 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 24 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 25 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 26 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 27 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 28 * DAY_MS, reading: MetricReading::PercentMilli(1) },
            Sample { timestamp_ms: 29 * DAY_MS, reading: MetricReading::PercentMilli(1) },
        ];
        let validated = validate_series(
            &samples,
            MetricUnit::Percent,
            MetricReading::PercentMilli(0),
            WINDOW_START,
            WINDOW_END,
        );
        let decision = classify_decision(validated);
        proof! {
            unroll_full_window(
                samples@, MetricUnit::Percent, MetricReading::PercentMilli(0),
                WINDOW_START, WINDOW_END,
            );
            assert(validated == series_validation_spec(
                samples@, 0, MetricUnit::Percent, MetricReading::PercentMilli(0),
                WINDOW_START, WINDOW_END, true,
            ));
            assert(validated == Ok(false));
            assert(decision == SeriesDecision::Active);
        }
        decision
    }

    fn wrong_typed_reading_is_unknown() -> (decision: SeriesDecision)
        ensures decision == SeriesDecision::Unknown(NotAssessedReason::WrongUnit),
    {
        let samples = vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 1 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 2 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 3 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 4 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 5 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 6 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 7 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 8 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 9 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 10 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 11 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 12 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 13 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 14 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 15 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 16 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 17 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 18 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 19 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 20 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 21 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 22 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 23 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 24 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 25 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 26 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 27 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 28 * DAY_MS, reading: MetricReading::PercentMilli(0) },
            Sample { timestamp_ms: 29 * DAY_MS, reading: MetricReading::PercentMilli(0) },
        ];
        let validated = validate_series(
            &samples,
            MetricUnit::Count,
            MetricReading::Count(0),
            WINDOW_START,
            WINDOW_END,
        );
        let decision = classify_decision(validated);
        proof! {
            unroll_full_window(
                samples@, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END,
            );
            assert(validated == series_validation_spec(
                samples@, 0, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END, true,
            ));
            assert(validated == Err(NotAssessedReason::WrongUnit));
            assert(decision == SeriesDecision::Unknown(NotAssessedReason::WrongUnit));
        }
        decision
    }

    fn out_of_range_reading_is_unknown() -> (decision: SeriesDecision)
        ensures decision == SeriesDecision::Unknown(NotAssessedReason::ValueOutOfRange),
    {
        let samples = vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 1 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 2 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 3 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 4 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 5 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 6 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 7 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 8 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 9 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 10 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 11 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 12 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 13 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 14 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 15 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 16 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 17 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 18 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 19 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 20 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 21 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 22 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 23 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 24 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 25 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 26 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 27 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 28 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
            Sample { timestamp_ms: 29 * DAY_MS, reading: MetricReading::Count(MAX_COUNT + 1) },
        ];
        let validated = validate_series(
            &samples,
            MetricUnit::Count,
            MetricReading::Count(0),
            WINDOW_START,
            WINDOW_END,
        );
        let decision = classify_decision(validated);
        proof! {
            unroll_full_window(
                samples@, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END,
            );
            assert(validated == series_validation_spec(
                samples@, 0, MetricUnit::Count, MetricReading::Count(0),
                WINDOW_START, WINDOW_END, true,
            ));
            assert(validated == Err(NotAssessedReason::ValueOutOfRange));
            assert(decision == SeriesDecision::Unknown(NotAssessedReason::ValueOutOfRange));
        }
        decision
    }

    fn daily_samples(reading: MetricReading) -> Vec<Sample> {
        vec![
            Sample { timestamp_ms: 0 * DAY_MS, reading },
            Sample { timestamp_ms: 1 * DAY_MS, reading },
            Sample { timestamp_ms: 2 * DAY_MS, reading },
            Sample { timestamp_ms: 3 * DAY_MS, reading },
            Sample { timestamp_ms: 4 * DAY_MS, reading },
            Sample { timestamp_ms: 5 * DAY_MS, reading },
            Sample { timestamp_ms: 6 * DAY_MS, reading },
            Sample { timestamp_ms: 7 * DAY_MS, reading },
            Sample { timestamp_ms: 8 * DAY_MS, reading },
            Sample { timestamp_ms: 9 * DAY_MS, reading },
            Sample { timestamp_ms: 10 * DAY_MS, reading },
            Sample { timestamp_ms: 11 * DAY_MS, reading },
            Sample { timestamp_ms: 12 * DAY_MS, reading },
            Sample { timestamp_ms: 13 * DAY_MS, reading },
            Sample { timestamp_ms: 14 * DAY_MS, reading },
            Sample { timestamp_ms: 15 * DAY_MS, reading },
            Sample { timestamp_ms: 16 * DAY_MS, reading },
            Sample { timestamp_ms: 17 * DAY_MS, reading },
            Sample { timestamp_ms: 18 * DAY_MS, reading },
            Sample { timestamp_ms: 19 * DAY_MS, reading },
            Sample { timestamp_ms: 20 * DAY_MS, reading },
            Sample { timestamp_ms: 21 * DAY_MS, reading },
            Sample { timestamp_ms: 22 * DAY_MS, reading },
            Sample { timestamp_ms: 23 * DAY_MS, reading },
            Sample { timestamp_ms: 24 * DAY_MS, reading },
            Sample { timestamp_ms: 25 * DAY_MS, reading },
            Sample { timestamp_ms: 26 * DAY_MS, reading },
            Sample { timestamp_ms: 27 * DAY_MS, reading },
            Sample { timestamp_ms: 28 * DAY_MS, reading },
            Sample { timestamp_ms: 29 * DAY_MS, reading },
        ]
    }

    fn cache_fixture(reading: MetricReading) -> CacheInput {
        CacheInput {
            cluster_id: "cache-proof".to_owned(),
            engine: CloudEngine::RedisOss,
            region_id: "us-east-1".to_owned(),
            window_start_ms: WINDOW_START,
            lookback_days: 30,
            expected_node_ids: vec!["node-1".to_owned()],
            nodes: vec![NodeEvidence {
                node_id: "node-1".to_owned(),
                processed_commands: Series {
                    source: "AWS/ElastiCache".to_owned(),
                    identity: MetricIdentity::ProcessedCommands,
                    unit: MetricUnit::Count,
                    statistic: MetricStatistic::Sum,
                    scope: MetricScope::CacheNode,
                    scope_id: "node-1".to_owned(),
                    owner_cluster_id: "cache-proof".to_owned(),
                    region_id: "us-east-1".to_owned(),
                    samples: daily_samples(reading),
                },
            }],
            protected: false,
            retention_locked: false,
        }
    }

    fn redshift_fixture(cpu: MetricReading, connections: MetricReading) -> RedshiftInput {
        RedshiftInput {
            cluster_id: "redshift-proof".to_owned(),
            region_id: "us-east-1".to_owned(),
            window_start_ms: WINDOW_START,
            lookback_days: 30,
            protected: false,
            retention_locked: false,
            cpu: Series {
                source: "AWS/Redshift".to_owned(),
                identity: MetricIdentity::CpuUtilization,
                unit: MetricUnit::Percent,
                statistic: MetricStatistic::Maximum,
                scope: MetricScope::Cluster,
                scope_id: "redshift-proof".to_owned(),
                owner_cluster_id: "redshift-proof".to_owned(),
                region_id: "us-east-1".to_owned(),
                samples: daily_samples(cpu),
            },
            connections: Series {
                source: "AWS/Redshift".to_owned(),
                identity: MetricIdentity::DatabaseConnections,
                unit: MetricUnit::Count,
                statistic: MetricStatistic::Maximum,
                scope: MetricScope::Cluster,
                scope_id: "redshift-proof".to_owned(),
                owner_cluster_id: "redshift-proof".to_owned(),
                region_id: "us-east-1".to_owned(),
                samples: daily_samples(connections),
            },
        }
    }

    fn deployed_cache_idle_is_exact() {
        let input = cache_fixture(MetricReading::Count(0));
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_accepted_spec(&input)) by (compute);
            assert(spec::cache_idle_exact_spec(classification, &input));
        }
    }

    fn deployed_redshift_idle_is_exact() {
        let input = redshift_fixture(
            MetricReading::PercentMilli(0),
            MetricReading::Count(0),
        );
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_accepted_spec(&input)) by (compute);
            assert(spec::redshift_idle_exact_spec(classification, &input));
        }
    }

    fn deployed_cache_active_is_no_finding() {
        let input = cache_fixture(MetricReading::Count(1));
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_active_spec(&input)) by (compute);
            assert(spec::no_finding_exact_spec(
                classification,
                production::CheckId::IdleElastiCacheCluster,
            ));
        }
    }

    fn deployed_redshift_active_is_no_finding() {
        let input = redshift_fixture(
            MetricReading::PercentMilli(1),
            MetricReading::Count(0),
        );
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_active_spec(&input)) by (compute);
            assert(spec::no_finding_exact_spec(
                classification,
                production::CheckId::IdleRedshiftCluster,
            ));
        }
    }

    fn deployed_mixed_sample_order_is_first_failure() {
        let mut input = redshift_fixture(
            MetricReading::PercentMilli(0),
            MetricReading::Count(0),
        );
        input.cpu.samples[0].timestamp_ms = 2 * DAY_MS;
        input.cpu.samples[1].timestamp_ms = DAY_MS;
        input.cpu.samples[2].timestamp_ms = DAY_MS;
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_classification_exact_spec(classification, &input));
            assert(spec::redshift_before_series_spec(&input)) by (compute);
            assert(spec::validate_series_metadata_spec(
                &input.cpu,
                spec::redshift_cpu_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.cluster_id@,
                input.window_start_ms,
                WINDOW_END,
            ) == Err(NotAssessedReason::OutOfOrderSample)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleRedshiftCluster,
                NotAssessedReason::OutOfOrderSample,
            ));
        }
    }

    fn deployed_expected_duplicate_precedes_invalid_node() {
        let mut input = cache_fixture(MetricReading::Count(0));
        input.expected_node_ids = vec!["node-1".to_owned(), "node-1".to_owned()];
        let mut later = input.nodes[0].clone();
        later.node_id = "bad id".to_owned();
        input.nodes.push(later);
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_classification_exact_spec(classification, &input));
            assert(spec::cache_before_coverage_spec(&input)) by (compute);
            assert(spec::cache_coverage_valid_spec(&input)
                == Err(NotAssessedReason::DuplicateNode)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleElastiCacheCluster,
                NotAssessedReason::DuplicateNode,
            ));
        }
    }

    fn deployed_cache_active_precedes_later_invalid_node() {
        let mut input = cache_fixture(MetricReading::Count(1));
        input.expected_node_ids.push("node-2".to_owned());
        let mut later = input.nodes[0].clone();
        later.node_id = "node-2".to_owned();
        later.processed_commands.scope_id = "node-2".to_owned();
        later.processed_commands.unit = MetricUnit::Percent;
        input.nodes.push(later);
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_classification_exact_spec(classification, &input));
            assert(spec::cache_before_coverage_spec(&input)) by (compute);
            assert(spec::cache_coverage_valid_spec(&input) == Ok(())) by (compute);
            assert(spec::cache_nodes_decision_spec(&input, WINDOW_END, 0) == Ok(false)) by (compute);
            assert(spec::no_finding_exact_spec(
                classification,
                production::CheckId::IdleElastiCacheCluster,
            ));
        }
    }

    fn deployed_redshift_connections_error_precedes_active_cpu_no_finding() {
        let mut input = redshift_fixture(
            MetricReading::PercentMilli(1),
            MetricReading::Count(0),
        );
        input.connections.unit = MetricUnit::Percent;
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_classification_exact_spec(classification, &input));
            assert(spec::redshift_before_series_spec(&input)) by (compute);
            assert(spec::validate_series_metadata_spec(
                &input.cpu,
                spec::redshift_cpu_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.cluster_id@,
                input.window_start_ms,
                WINDOW_END,
            ) == Ok(false)) by (compute);
            assert(spec::validate_series_metadata_spec(
                &input.connections,
                spec::redshift_connections_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.cluster_id@,
                input.window_start_ms,
                WINDOW_END,
            ) == Err(NotAssessedReason::WrongUnit)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleRedshiftCluster,
                NotAssessedReason::WrongUnit,
            ));
        }
    }

    fn deployed_cache_bad_identity_is_not_assessed() {
        let mut input = cache_fixture(MetricReading::Count(0));
        input.cluster_id = "bad id".to_owned();
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_invalid_identity_spec(&input)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleElastiCacheCluster,
                production::NotAssessedReason::InvalidIdentifier,
            ));
        }
    }

    fn deployed_cache_bad_window_is_not_assessed() {
        let mut input = cache_fixture(MetricReading::Count(0));
        input.lookback_days = 29;
        let classification = classify_cache(&input);
        proof! {
            assert(spec::cache_invalid_window_spec(&input)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleElastiCacheCluster,
                spec::window_error_reason_spec(input.window_start_ms, input.lookback_days),
            ));
        }
    }

    fn deployed_redshift_bad_identity_is_not_assessed() {
        let mut input = redshift_fixture(
            MetricReading::PercentMilli(0),
            MetricReading::Count(0),
        );
        input.cluster_id = "bad id".to_owned();
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_invalid_identity_spec(&input)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleRedshiftCluster,
                production::NotAssessedReason::InvalidIdentifier,
            ));
        }
    }

    fn deployed_redshift_bad_window_is_not_assessed() {
        let mut input = redshift_fixture(
            MetricReading::PercentMilli(0),
            MetricReading::Count(0),
        );
        input.lookback_days = 29;
        let classification = classify_redshift(&input);
        proof! {
            assert(spec::redshift_invalid_window_spec(&input)) by (compute);
            assert(spec::not_assessed_exact_spec(
                classification,
                production::CheckId::IdleRedshiftCluster,
                spec::window_error_reason_spec(input.window_start_ms, input.lookback_days),
            ));
        }
    }

    fn main() {}
}
