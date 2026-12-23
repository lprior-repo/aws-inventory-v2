#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    use vstd::prelude::*;

    const ORPHAN_LOOKBACK_SECONDS: u64 = 24 * 60 * 60;
    const CPU_LOOKBACK_SECONDS: u64 = 30 * 24 * 60 * 60;
    const CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT: u16 = 200;
    const NOW: u64 = 2_000_000_000;

    spec fn classify_orphan_task_signal_code(
        scope_complete: Option<bool>, running: Option<bool>, fargate: Option<bool>,
        stopped_at: Option<u64>, resource_nonempty: Option<bool>, task_owned: Option<bool>,
        billed_bytes_per_hour: Option<u64>, continuing_charge: Option<bool>,
        owner_verified_charge: Option<bool>, data_in_use: Option<bool>, now: u64,
    ) -> u8 {
        if scope_complete == Some(false) { 1 }
        else if running == Some(true) || fargate == Some(false) || task_owned == Some(false)
            || billed_bytes_per_hour == Some(0u64) || continuing_charge == Some(false)
            || owner_verified_charge == Some(false) || data_in_use == Some(true) { 3 }
        else { match (scope_complete, running, fargate, stopped_at, resource_nonempty, task_owned,
            billed_bytes_per_hour, continuing_charge, owner_verified_charge, data_in_use) {
            (Some(true), Some(false), Some(true), Some(stopped_at), Some(true), Some(true),
                Some(billed_bytes_per_hour), Some(true), Some(true), Some(false)) =>
                if stopped_at > now { 2 }
                else if billed_bytes_per_hour == 0
                    || stopped_at <= now && now - stopped_at < ORPHAN_LOOKBACK_SECONDS + 1 { 3 }
                else { 4 },
            _ => 0,
        }}
    }

    spec fn classify_underutilized_service_signal_code(
        scope_complete: Option<bool>, reservation: Option<u32>,
        p95_tenths_percent: Option<u16>, window: Option<u64>, complete: Option<bool>,
        latency_headroom_required: Option<bool>,
    ) -> u8 {
        if scope_complete == Some(false) { 1 }
        else if scope_complete != Some(true) || complete != Some(true) { 0 }
        else if latency_headroom_required == Some(true) { 3 }
        else if latency_headroom_required != Some(false) { 0 }
        else { match (reservation, p95_tenths_percent, window) {
            (Some(reservation), Some(p95), Some(window)) =>
                if window < CPU_LOOKBACK_SECONDS { 0 }
                else if window > CPU_LOOKBACK_SECONDS { 2 }
                else if reservation == 0 || p95 > CPU_UTILIZATION_THRESHOLD_TENTHS_PERCENT { 3 }
                else { 4 },
            _ => 0,
        }}
    }

    exec fn witness_task_resource_not_owned_by_task_is_excluded() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(false), Some(1), Some(true), Some(true), Some(false), NOW,
        ) == 3);
    }

    exec fn witness_stopped_billed_fargate_task_is_finding() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some(1_900_000_000),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        ) == 4);
    }

    exec fn witness_task_at_twenty_four_hours_is_not_finding() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        ) == 3);
    }

    exec fn witness_task_data_in_use_is_excluded() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(true), NOW,
        ) == 3);
    }

    exec fn witness_missing_stop_time_is_unknown() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), None, Some(true),
            Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        ) == 0);
    }

    exec fn witness_zero_charge_is_excluded() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(0), Some(true), Some(true), Some(false), NOW,
        ) == 3);
    }

    exec fn witness_missing_charge_is_unknown() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), None, Some(true), Some(true), Some(false), NOW,
        ) == 0);
    }

    exec fn witness_not_continuing_charge_is_excluded() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(false), Some(true), Some(false), NOW,
        ) == 3);
    }

    exec fn witness_unknown_continuing_charge_is_not_assessed() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), None, Some(true), Some(false), NOW,
        ) == 0);
    }

    exec fn witness_unverified_continuing_charge_is_excluded() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(false), Some(false), NOW,
        ) == 3);
    }

    exec fn witness_unknown_owner_verification_is_not_assessed() {
        assert(classify_orphan_task_signal_code(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), None, Some(false), NOW,
        ) == 0);
    }

    exec fn witness_cpu_p95_at_twenty_percent_is_eligible() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        ) == 4);
    }

    exec fn witness_cpu_p95_above_twenty_percent_is_excluded() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(201), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        ) == 3);
    }

    exec fn witness_partial_thirty_day_cpu_evidence_is_unknown() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(false), Some(false),
        ) == 0);
    }

    exec fn witness_cpu_metric_window_overlookback_is_invalid() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(200), Some((CPU_LOOKBACK_SECONDS + 1) as u64), Some(true), Some(false),
        ) == 2);
    }

    exec fn witness_zero_cpu_reservation_is_excluded() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(0), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        ) == 3);
    }

    exec fn witness_cpu_latency_headroom_is_excluded() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(true),
        ) == 3);
    }

    exec fn witness_unknown_latency_headroom_is_not_assessed() {
        assert(classify_underutilized_service_signal_code(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), None,
        ) == 0);
    }

    fn main() {}
}
