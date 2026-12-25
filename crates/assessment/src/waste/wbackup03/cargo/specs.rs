use vstd::prelude::*;

verus! {

pub open spec fn bytes_equal_spec(left: Seq<u8>, right: Seq<u8>) -> bool {
    left =~= right
}

pub open spec fn byte_rows(rows: Seq<Vec<u8>>) -> Seq<Seq<u8>> {
    Seq::new(rows.len(), |index: int| rows[index]@)
}


pub open spec fn schedule_pair_occurrences_from(
    frequencies: Seq<Seq<u8>>,
    expressions: Seq<Seq<u8>>,
    index: int,
    next: int,
) -> int
    decreases frequencies.len() - next,
{
    if index < 0 || index >= frequencies.len() || index >= expressions.len()
        || next < 0 || next >= frequencies.len() || next >= expressions.len()
    {
        0
    } else {
        (if bytes_equal_spec(frequencies[index], frequencies[next])
            && bytes_equal_spec(expressions[index], expressions[next]) { 1int } else { 0int })
            + schedule_pair_occurrences_from(frequencies, expressions, index, next + 1)
    }
}

pub open spec fn schedule_pair_occurrences(
    frequencies: Seq<Seq<u8>>,
    expressions: Seq<Seq<u8>>,
    index: int,
) -> int {
    schedule_pair_occurrences_from(frequencies, expressions, index, 0)
}

pub open spec fn schedule_pair_max_occurrences_before(
    frequencies: Seq<Seq<u8>>,
    expressions: Seq<Seq<u8>>,
    end: int,
) -> int
    decreases end,
{
    if end <= 0 {
        0
    } else {
        let previous = schedule_pair_max_occurrences_before(
            frequencies, expressions, end - 1,
        );
        let current = schedule_pair_occurrences(frequencies, expressions, end - 1);
        if current > previous { current } else { previous }
    }
}
pub open spec fn duplicate_rule_pair_count_is_valid(
    rule_ids: Seq<Vec<u8>>,
    frequencies: Seq<Vec<u8>>,
    expressions: Seq<Vec<u8>>,
) -> bool {
    rule_ids.len() == frequencies.len()
        && rule_ids.len() == expressions.len()
        && rule_ids.len() as int <= i64::MAX as int
        && (forall|index: int| 0 <= index < rule_ids.len() ==>
            rule_ids[index].len() > 0
                && frequencies[index].len() > 0
                && expressions[index].len() > 0)
        && (forall|left: int, right: int| 0 <= left < right < rule_ids.len() ==>
            !bytes_equal_spec(rule_ids[right]@, rule_ids[left]@))
}

pub open spec fn duplicate_rule_pair_count_bytes_valid(
    rule_ids: Seq<Seq<u8>>,
    frequencies: Seq<Seq<u8>>,
    expressions: Seq<Seq<u8>>,
) -> bool {
    rule_ids.len() == frequencies.len()
        && rule_ids.len() == expressions.len()
        && rule_ids.len() as int <= i64::MAX as int
        && (forall|index: int| 0 <= index < rule_ids.len() ==>
            rule_ids[index].len() > 0
                && frequencies[index].len() > 0
                && expressions[index].len() > 0)
        && (forall|left: int, right: int| 0 <= left < right < rule_ids.len() ==>
            !bytes_equal_spec(rule_ids[right], rule_ids[left]))
}

pub open spec fn duplicate_rule_pair_count_bytes_spec(
    rule_ids: Seq<Seq<u8>>,
    frequencies: Seq<Seq<u8>>,
    expressions: Seq<Seq<u8>>,
) -> (bool, int) {
    if !duplicate_rule_pair_count_bytes_valid(rule_ids, frequencies, expressions) {
        (false, -1)
    } else {
        let max_occurrences = schedule_pair_max_occurrences_before(
            frequencies, expressions, rule_ids.len() as int,
        );
        (
            max_occurrences >= 2,
            if max_occurrences >= 2 { max_occurrences } else { rule_ids.len() as int },
        )
    }
}

pub open spec fn duplicate_rule_pair_count_spec(
    rule_ids: Seq<Vec<u8>>,
    frequencies: Seq<Vec<u8>>,
    expressions: Seq<Vec<u8>>,
) -> (bool, int) {
    if !duplicate_rule_pair_count_is_valid(rule_ids, frequencies, expressions) {
        (false, -1)
    } else {
        let max_occurrences = schedule_pair_max_occurrences_before(
            byte_rows(frequencies), byte_rows(expressions), rule_ids.len() as int,
        );
        (
            max_occurrences >= 2,
            if max_occurrences >= 2 { max_occurrences } else { rule_ids.len() as int },
        )
    }
}

pub(crate) open spec fn active_rule_ids(pairs: Seq<DerivedSchedulePair>, start: int) -> Seq<Vec<u8>>
    decreases pairs.len() - start,
{
    if start >= pairs.len() {
        Seq::empty()
    } else if pairs[start].active == Observed::Known(true) {
        active_rule_ids(pairs, start + 1).push(pairs[start].rule_id)
    } else {
        active_rule_ids(pairs, start + 1)
    }
}

pub(crate) open spec fn active_frequencies(pairs: Seq<DerivedSchedulePair>, start: int) -> Seq<Vec<u8>>
    decreases pairs.len() - start,
{
    if start >= pairs.len() {
        Seq::empty()
    } else if pairs[start].active == Observed::Known(true) {
        active_frequencies(pairs, start + 1).push(pairs[start].frequency)
    } else {
        active_frequencies(pairs, start + 1)
    }
}

pub(crate) open spec fn active_expressions(pairs: Seq<DerivedSchedulePair>, start: int) -> Seq<Vec<u8>>
    decreases pairs.len() - start,
{
    if start >= pairs.len() {
        Seq::empty()
    } else if pairs[start].active == Observed::Known(true) {
        active_expressions(pairs, start + 1).push(pairs[start].expression)
    } else {
        active_expressions(pairs, start + 1)
    }
}

pub(crate) open spec fn derived_outcome_spec(pairs: Seq<DerivedSchedulePair>) -> (Observed<bool>, Observed<i64>) {
    if exists|i: int| 0 <= i < pairs.len()
        && (pairs[i].active == Observed::Missing || pairs[i].active == Observed::Partial)
    {
        (Observed::Missing, Observed::Missing)
    } else {
        let counted = duplicate_rule_pair_count_spec(
            active_rule_ids(pairs, 0),
            active_frequencies(pairs, 0),
            active_expressions(pairs, 0),
        );
        if counted.1 < 0 {
            (Observed::Missing, Observed::Missing)
        } else {
            (Observed::Known(counted.0), Observed::Known(counted.1 as i64))
        }
    }
}

pub open spec fn age_from_spec(day: i64, window_end: i64) -> Option<i64> {
    let age = window_end as int - day as int;
    if age >= 0 && age <= i64::MAX as int {
        Some(age as i64)
    } else {
        None
    }
}

pub open spec fn classify_empty_chain_spec(
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match protection {
        Observed::Known(_) => CoreOutcome::MissingNewestSnapshot,
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

pub open spec fn classify_newest_known_spec(
    day: i64,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    if day > end {
        CoreOutcome::InvalidObservation {
            newest_epoch_day: day,
            lookback_epoch_day: start,
        }
    } else {
        match age_from_spec(day, end) {
            Some(age) => match protection {
                Observed::Known(ProtectionState::Unprotected)
                    if age >= STALE_AMI_AGE_DAYS =>
                {
                    CoreOutcome::Waste { age_days: age }
                }
                Observed::Known(ProtectionState::Unprotected) => {
                    CoreOutcome::BelowAgeThreshold { newest_age_days: age }
                }
                Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
            },
            None => CoreOutcome::ArithmeticOverflow,
        }
    }
}

pub open spec fn classify_newest_snapshot_spec(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match newest {
        Observed::Known(day) => classify_newest_known_spec(day, start, end, protection),
        Observed::Missing | Observed::Partial => CoreOutcome::MissingNewestSnapshot,
    }
}

pub open spec fn classify_complete_chain_spec(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match nonempty {
        Observed::Known(false) => classify_empty_chain_spec(protection),
        Observed::Known(true) => {
            classify_newest_snapshot_spec(newest, start, end, protection)
        }
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainEntries,
    }
}

pub open spec fn classify_stale_ami_chain_spec(
    newest_snapshot_epoch_day: Observed<i64>,
    newest_ami_creation_epoch_day: Observed<i64>,
    live_launch_template_reference: Observed<bool>,
    window: (Observed<i64>, Observed<i64>),
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (window_start, window_end) = window;
    let chain_outcome = classify_stale_ami_spec(
        newest_snapshot_epoch_day,
        window_start,
        window_end,
        chain_complete,
        chain_nonempty,
        protection,
    );
    match chain_outcome {
        CoreOutcome::Waste { .. } => match window_end {
            Observed::Missing | Observed::Partial => CoreOutcome::MissingChainWindowEnd,
            Observed::Known(end) => match newest_ami_creation_epoch_day {
                Observed::Missing | Observed::Partial => CoreOutcome::MissingAmiCreationDate,
                Observed::Known(day) if day > end => CoreOutcome::InvalidObservation {
                    newest_epoch_day: day,
                    lookback_epoch_day: end,
                },
                Observed::Known(day) => match live_launch_template_reference {
                    Observed::Missing | Observed::Partial => {
                        CoreOutcome::MissingLaunchTemplateReferences
                    }
                    Observed::Known(true) => CoreOutcome::LiveLaunchTemplateReference,
                    Observed::Known(false) => {
                        let age = end as int - day as int;
                        if age > i64::MAX as int {
                            CoreOutcome::ArithmeticOverflow
                        } else if age < STALE_AMI_AGE_DAYS as int {
                            CoreOutcome::BelowAmiAgeThreshold {
                                ami_age_days: age as i64,
                            }
                        } else {
                            chain_outcome
                        }
                    }
                },
            },
        },
        other => other,
    }
}

pub open spec fn classify_stale_ami_spec(
    newest_epoch_day: Observed<i64>,
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => {
            if (end as int - start as int) < (STALE_AMI_AGE_DAYS as int) {
                CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: end }
            } else {
                match chain_complete {
                    Observed::Known(true) => classify_complete_chain_spec(
                        newest_epoch_day,
                        start,
                        end,
                        chain_nonempty,
                        protection,
                    ),
                    Observed::Known(false) => CoreOutcome::IncompleteChainCoverage {
                        window_end_epoch_day: end,
                    },
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingChainCompleteness,
                }
            }
        }
        (Observed::Known(start), Observed::Known(end)) => CoreOutcome::InvalidObservation {
            newest_epoch_day: start,
            lookback_epoch_day: end,
        },
        (Observed::Missing | Observed::Partial, _) => CoreOutcome::MissingChainWindowStart,
        (_, Observed::Missing | Observed::Partial) => CoreOutcome::MissingChainWindowEnd,
    }
}

pub open spec fn classify_duplicate_schedules_spec(
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    entries_complete: Observed<bool>,
    schedules_complete: Observed<bool>,
    schedule_value: Observed<bool>,
    occurrence_count: Observed<i64>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => {
            if (end as int - start as int) < (DUPLICATE_SCHEDULE_LOOKBACK_DAYS as int) {
                CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: end }
            } else {
                match entries_complete {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanEntries,
                    Observed::Known(false) => CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: end },
                    Observed::Known(true) => match schedules_complete {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanSchedules,
                        Observed::Known(false) => CoreOutcome::IncompleteScheduleCoverage { window_end_epoch_day: end },
                        Observed::Known(true) => match schedule_value {
                            Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                            Observed::Known(false) => match occurrence_count {
                                Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                                Observed::Known(0) => CoreOutcome::DistinctScheduleValue,
                                Observed::Known(n) if n < 1 => CoreOutcome::InvalidObservation {
                                    newest_epoch_day: n,
                                    lookback_epoch_day: 1,
                                },
                                Observed::Known(n) if n < DUPLICATE_SCHEDULE_COUNT => {
                                    CoreOutcome::UniqueSchedule { occurrence_count: n }
                                },
                                Observed::Known(_) => CoreOutcome::DistinctScheduleValue,
                            },
                            Observed::Known(true) => match occurrence_count {
                                Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                                Observed::Known(0) => CoreOutcome::InvalidObservation {
                                    newest_epoch_day: 0,
                                    lookback_epoch_day: 1,
                                },
                                Observed::Known(n) if n < 1 => CoreOutcome::InvalidObservation {
                                    newest_epoch_day: n,
                                    lookback_epoch_day: 1,
                                },
                                Observed::Known(n) if n < DUPLICATE_SCHEDULE_COUNT => {
                                    CoreOutcome::UniqueSchedule { occurrence_count: n }
                                },
                                Observed::Known(_) => match protection {
                                    Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
                                    Observed::Known(ProtectionState::Unprotected) => CoreOutcome::Waste { age_days: 0 },
                                    Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                                },
                            },
                        },
                    },
                }
            }
        }
        (Observed::Known(start), Observed::Known(end)) => CoreOutcome::InvalidObservation {
            newest_epoch_day: start,
            lookback_epoch_day: end,
        },
        (Observed::Missing | Observed::Partial, _) => CoreOutcome::MissingPlanWindowStart,
        (_, Observed::Missing | Observed::Partial) => CoreOutcome::MissingBackupPlanWindowEnd,
    }
}

}
