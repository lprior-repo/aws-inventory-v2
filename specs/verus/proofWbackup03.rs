#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup03.rs"]
mod wbackup03;

use vstd::prelude::*;
use wbackup03::*;

verus! {

fn witness_stale_ami_accepted_actual_output() {
    let result = classify_stale_ami_chain(&StaleAmiChainInput {
        chain: StaleAmiChainObservations {
            newest_epoch_day: Observed::Known(20000 - 91),
            window_start: Observed::Known(19316),
            window_end: Observed::Known(20000),
            chain_complete: Observed::Known(true),
            chain_nonempty: Observed::Known(true),
            protection: Observed::Known(ProtectionState::Unprotected),
        },
        newest_ami_creation_epoch_day: Observed::Known(20000 - 91),
        live_launch_template_reference: Observed::Known(false),
    });
    assert(result == CoreOutcome::Waste { age_days: 91 });
}

fn witness_stale_ami_adverse_actual_output() {
    let result = classify_stale_ami_chain(&StaleAmiChainInput {
        chain: StaleAmiChainObservations {
            newest_epoch_day: Observed::Known(20000 - 90),
            window_start: Observed::Known(19316),
            window_end: Observed::Known(20000),
            chain_complete: Observed::Known(true),
            chain_nonempty: Observed::Known(true),
            protection: Observed::Known(ProtectionState::Unprotected),
        },
        newest_ami_creation_epoch_day: Observed::Known(20000 - 90),
        live_launch_template_reference: Observed::Known(false),
    });
    assert(result == CoreOutcome::BelowAgeThreshold { newest_age_days: 90 });
}

fn witness_stale_ami_original_accepted_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::Waste { age_days: 91 });
}

fn witness_stale_ami_original_adverse_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 90),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::BelowAgeThreshold { newest_age_days: 90 });
}

fn witness_stale_ami_empty_chain_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(false),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingNewestSnapshot);
}

fn witness_stale_ami_arithmetic_overflow_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(i64::MIN),
        window_start: Observed::Known(0),
        window_end: Observed::Known(i64::MAX),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::ArithmeticOverflow);
}

fn witness_stale_ami_short_lookback_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(20000 - 90),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: 20000 });
}

fn witness_stale_ami_missing_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Missing,
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingChainCompleteness);
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Missing,
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingNewestSnapshot);
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Missing,
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingChainWindowEnd);
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Missing,
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingNewestSnapshot);
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Missing,
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingChainEntries);
}

fn witness_stale_ami_incomplete_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(false),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: 20000 });
}

fn witness_duplicate_accepted_actual_output() {
    let rule_ids = vec![vec![114u8, 97u8], vec![114u8, 98u8]];
    let frequencies = vec![vec![100u8], vec![100u8]];
    let expressions = vec![vec![101u8], vec![101u8]];
    let ghost input = (rule_ids, frequencies, expressions);
    let accepted_count = duplicate_rule_pair_count(rule_ids, frequencies, expressions);
    proof! {
        assert(call_ensures(duplicate_rule_pair_count, (input.0, input.1, input.2), accepted_count));
        reveal(duplicate_rule_pair_count_spec);
        reveal(duplicate_rule_pair_count_is_valid);
        reveal(byte_rows);
        reveal_with_fuel(schedule_pair_max_occurrences_before, 3);
        reveal_with_fuel(schedule_pair_occurrences_from, 4);
        assert(duplicate_rule_pair_count_is_valid(input.0@, input.1@, input.2@));
        assert(input.1@[0]@ =~= input.1@[1]@);
        assert(input.2@[0]@ =~= input.2@[1]@);
        assert(schedule_pair_occurrences_from(byte_rows(input.1@), byte_rows(input.2@), 0, 0) == 2);
        assert(schedule_pair_occurrences_from(byte_rows(input.1@), byte_rows(input.2@), 1, 0) == 2);
        assert(schedule_pair_max_occurrences_before(byte_rows(input.1@), byte_rows(input.2@), 2) == 2);
        assert(duplicate_rule_pair_count_spec(input.0@, input.1@, input.2@) == (true, 2int));
    }
    assert(accepted_count.0 && accepted_count.1 == 2);
    let classification = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(accepted_count.0),
        occurrence_count: Observed::Known(accepted_count.1),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(classification == CoreOutcome::Waste { age_days: 0 });
}

fn witness_derive_unknown_active_missing() {
    let mut pairs = vec![
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
        DerivedSchedulePair {
            active: Observed::Partial,
            rule_id: vec![114u8, 98u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
    ];
    let ghost original = pairs@;
    let result = derive_active_schedule_pairs(&mut pairs);
    proof {
        reveal(derived_outcome_spec);
        assert(original[1int].active == Observed::Partial);
        assert(exists|i: int| 0 <= i < original.len()
            && (original[i].active == Observed::Missing || original[i].active == Observed::Partial));
    }
    assert(result == (Observed::Missing, Observed::Missing));
}

fn witness_derive_two_active_counts_both() {
    let mut pairs = vec![
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8, 98u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
    ];
    let ghost original = pairs@;
    let result = derive_active_schedule_pairs(&mut pairs);
    proof {
        reveal(derived_outcome_spec);
        reveal_with_fuel(active_rule_ids, 3);
        reveal_with_fuel(active_frequencies, 3);
        reveal_with_fuel(active_expressions, 3);
        reveal(duplicate_rule_pair_count_spec);
        reveal(duplicate_rule_pair_count_is_valid);
        reveal(byte_rows);
        reveal_with_fuel(schedule_pair_max_occurrences_before, 3);
        reveal_with_fuel(schedule_pair_occurrences_from, 4);
        assert(original[0int].active == Observed::Known(true));
        assert(original[1int].active == Observed::Known(true));
        assert(duplicate_rule_pair_count_spec(
            active_rule_ids(original, 0),
            active_frequencies(original, 0),
            active_expressions(original, 0),
        ) == (true, 2int));
    }
    assert(result == (Observed::Known(true), Observed::Known(2)));
}

fn witness_derive_inactive_excluded_from_count() {
    let mut pairs = vec![
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
        DerivedSchedulePair {
            active: Observed::Known(false),
            rule_id: vec![114u8, 98u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
    ];
    let ghost original = pairs@;
    let result = derive_active_schedule_pairs(&mut pairs);
    proof {
        reveal(derived_outcome_spec);
        reveal_with_fuel(active_rule_ids, 3);
        reveal_with_fuel(active_frequencies, 3);
        reveal_with_fuel(active_expressions, 3);
        reveal(duplicate_rule_pair_count_spec);
        reveal(duplicate_rule_pair_count_is_valid);
        reveal(byte_rows);
        reveal_with_fuel(schedule_pair_max_occurrences_before, 3);
        reveal_with_fuel(schedule_pair_occurrences_from, 4);
        assert(original[1int].active == Observed::Known(false));
        assert(active_rule_ids(original, 0).len() == 1);
    }
    assert(result == (Observed::Known(false), Observed::Known(1)));
}

fn witness_derive_mixed_active_inactive_counts() {
    let mut pairs = vec![
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
        DerivedSchedulePair {
            active: Observed::Known(false),
            rule_id: vec![114u8, 98u8],
            frequency: vec![100u8],
            expression: vec![101u8],
        },
        DerivedSchedulePair {
            active: Observed::Known(true),
            rule_id: vec![114u8, 99u8],
            frequency: vec![102u8],
            expression: vec![103u8],
        },
    ];
    let ghost original = pairs@;
    let result = derive_active_schedule_pairs(&mut pairs);
    proof {
        reveal(derived_outcome_spec);
        reveal_with_fuel(active_rule_ids, 4);
        reveal_with_fuel(active_frequencies, 4);
        reveal_with_fuel(active_expressions, 4);
        reveal(duplicate_rule_pair_count_spec);
        reveal(duplicate_rule_pair_count_is_valid);
        reveal(byte_rows);
        reveal_with_fuel(schedule_pair_max_occurrences_before, 3);
        reveal_with_fuel(schedule_pair_occurrences_from, 4);
        assert(original[1int].active == Observed::Known(false));
        assert(active_rule_ids(original, 0).len() == 2);
    }
    assert(result == (Observed::Known(false), Observed::Known(2)));
}

fn witness_duplicate_short_window_actual_output() {
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(20000 - 29),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: 20000 });
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Missing,
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingPlanWindowStart);
}

fn witness_duplicate_adverse_actual_output() {
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(1),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::UniqueSchedule { occurrence_count: 1 });
}

fn proof_duplicate_classifier_matches_spec() {
    let derived = duplicate_rule_pair_count(
        vec![vec![114u8, 97u8], vec![114u8, 98u8]],
        vec![vec![100u8], vec![100u8]],
        vec![vec![101u8], vec![101u8]],
    );
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(derived.0),
        occurrence_count: Observed::Known(derived.1),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == classify_duplicate_schedules_spec(
        Observed::Known(19_970i64),
        Observed::Known(20000),
        Observed::Known(true),
        Observed::Known(true),
        Observed::Known(derived.0),
        Observed::Known(derived.1),
        Observed::Known(ProtectionState::Unprotected),
    ));
}

fn witness_duplicate_invalid_rule_pairs() {
    let empty_pair_count = duplicate_rule_pair_count(
        vec![Vec::new()],
        vec![vec![100u8]],
        vec![vec![101u8]],
    );
    assert(!empty_pair_count.0 && empty_pair_count.1 == -1);
    let rule_ids = vec![vec![114u8, 97u8], vec![114u8, 97u8]];
    let frequencies = vec![vec![100u8], vec![100u8]];
    let expressions = vec![vec![101u8], vec![101u8]];
    let ghost input = (rule_ids, frequencies, expressions);
    let repeated_rule_count = duplicate_rule_pair_count(rule_ids, frequencies, expressions);
    proof! {
        assert(call_ensures(duplicate_rule_pair_count, (input.0, input.1, input.2), repeated_rule_count));
        assert(!duplicate_rule_pair_count_is_valid(input.0@, input.1@, input.2@)) by {
            assert(input.0@.len() == 2);
            assert(bytes_equal_spec(input.0@[1]@, input.0@[0]@)) by(compute);
            reveal(duplicate_rule_pair_count_is_valid);
            assert(0 <= 0 < 1 < 2);
        }
    }
    assert(!repeated_rule_count.0 && repeated_rule_count.1 == -1);
}

fn witness_duplicate_nonmatching_actual_output() {
    let rule_ids = vec![vec![114u8, 97u8], vec![114u8, 98u8]];
    let frequencies = vec![vec![100u8], vec![119u8]];
    let expressions = vec![vec![101u8], vec![102u8]];
    let ghost input = (rule_ids, frequencies, expressions);
    let nonmatching_count = duplicate_rule_pair_count(rule_ids, frequencies, expressions);
    proof! {
        assert(call_ensures(duplicate_rule_pair_count, (input.0, input.1, input.2), nonmatching_count));
        reveal(duplicate_rule_pair_count_spec);
        reveal(duplicate_rule_pair_count_is_valid);
        reveal(byte_rows);
        reveal_with_fuel(schedule_pair_max_occurrences_before, 3);
        reveal_with_fuel(schedule_pair_occurrences_from, 4);
        assert(duplicate_rule_pair_count_is_valid(input.0@, input.1@, input.2@));
        assert(!bytes_equal_spec(input.1@[0]@, input.1@[1]@));
        assert(!bytes_equal_spec(input.2@[0]@, input.2@[1]@));
        assert(schedule_pair_occurrences_from(byte_rows(input.1@), byte_rows(input.2@), 0, 0) == 1);
        assert(schedule_pair_occurrences_from(byte_rows(input.1@), byte_rows(input.2@), 1, 0) == 1);
        assert(schedule_pair_max_occurrences_before(byte_rows(input.1@), byte_rows(input.2@), 2) == 1);
        assert(duplicate_rule_pair_count_spec(input.0@, input.1@, input.2@) == (false, 2int));
    }
    assert(!nonmatching_count.0 && nonmatching_count.1 == 2);
    let classification = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(nonmatching_count.0),
        occurrence_count: Observed::Known(nonmatching_count.1),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(classification == CoreOutcome::DistinctScheduleValue);
}

fn witness_duplicate_missing_actual_output() {
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Missing,
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingSchedulePairs);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Missing,
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingBackupPlanWindowEnd);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Missing,
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingBackupPlanEntries);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Missing,
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingBackupPlanSchedules);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Missing,
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingSchedulePairs);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Partial,
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingSchedulePairs);
}

fn witness_duplicate_incomplete_actual_output() {
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(false),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: 20000 });
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(false),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::IncompleteScheduleCoverage { window_end_epoch_day: 20000 });
}

fn witness_active_counterexample_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20001),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::InvalidObservation {
        newest_epoch_day: 20001,
        lookback_epoch_day: 19316,
    });
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(0),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::InvalidObservation {
        newest_epoch_day: 0,
        lookback_epoch_day: 1,
    });
}

fn witness_protection_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 90 - 1),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::LegalHold),
    });
    assert(result == CoreOutcome::ExclusionProtected { state: ProtectionState::LegalHold });
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::RetainedPolicy),
    });
    assert(result == CoreOutcome::ExclusionProtected { state: ProtectionState::RetainedPolicy });
}

fn witness_missing_interval_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Missing,
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingChainWindowEnd);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Missing,
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingBackupPlanWindowEnd);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Missing,
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Known(ProtectionState::Unprotected),
    });
    assert(result == CoreOutcome::MissingPlanWindowStart);
}

fn witness_missing_protection_actual_output() {
    let result = classify_stale_ami(&StaleAmiChainObservations {
        newest_epoch_day: Observed::Known(20000 - 91),
        window_start: Observed::Known(19316),
        window_end: Observed::Known(20000),
        chain_complete: Observed::Known(true),
        chain_nonempty: Observed::Known(true),
        protection: Observed::Missing,
    });
    assert(result == CoreOutcome::MissingProtectionState);
    let result = classify_duplicate_schedules(&DuplicateScheduleObservations {
        window_start: Observed::Known(19_970i64),
        window_end: Observed::Known(20000),
        entries_complete: Observed::Known(true),
        schedules_complete: Observed::Known(true),
        schedule_value: Observed::Known(true),
        occurrence_count: Observed::Known(2),
        protection: Observed::Partial,
    });
    assert(result == CoreOutcome::MissingProtectionState);
}

}
