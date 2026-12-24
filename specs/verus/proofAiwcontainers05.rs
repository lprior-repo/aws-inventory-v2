#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wcontainers05_signal.rs"]
mod production;

#[cfg(inventory_verus)]
macro_rules! classify_orphan_task {
    ($scope_complete:expr, $running:expr, $fargate:expr, $stopped_at:expr, $resource_nonempty:expr, $task_owned:expr, $billed_bytes_per_hour:expr, $continuing_charge:expr, $owner_verified_charge:expr, $data_in_use:expr, $now:expr $(,)?) => {{
        let input = production::OrphanTaskSignalInput {
            scope_complete: $scope_complete,
            running: $running,
            fargate: $fargate,
            stopped_at: $stopped_at,
            resource_nonempty: $resource_nonempty,
            task_owned: $task_owned,
            billed_bytes_per_hour: $billed_bytes_per_hour,
            continuing_charge: $continuing_charge,
            owner_verified_charge: $owner_verified_charge,
            data_in_use: $data_in_use,
            now: $now,
        };
        production::classify_orphan_task_signal_code(input)
    }};
}
#[cfg(inventory_verus)]
macro_rules! classify_underutilized_service {
    ($scope_complete:expr, $reservation:expr, $p95_tenths_percent:expr, $window:expr, $complete:expr, $latency_headroom_required:expr $(,)?) => {{
        let input = production::ServiceCpuSignalInput {
            scope_complete: $scope_complete,
            reservation: $reservation,
            p95_tenths_percent: $p95_tenths_percent,
            window: $window,
            complete: $complete,
            latency_headroom_required: $latency_headroom_required,
        };
        production::classify_underutilized_service_signal_code(input)
    }};
}
#[cfg(inventory_verus)]
verus! {
    use vstd::prelude::*;
    use production::{
        CPU_LOOKBACK_SECONDS, ORPHAN_LOOKBACK_SECONDS,
    };

    const NOW: u64 = 2_000_000_000;

    fn witness_task_resource_not_owned_by_task_is_excluded() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(false), Some(1), Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_stopped_billed_fargate_task_is_finding() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some(1_900_000_000),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 4);
    }

    fn witness_task_at_twenty_four_hours_is_not_finding() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_task_data_in_use_is_excluded() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(true), Some(true), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_missing_stop_time_is_unknown() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), None, None,
            Some(true), Some(1), Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 0);
    }

    fn witness_zero_charge_is_excluded() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(0), Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_missing_charge_is_unknown() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), None, Some(true), Some(true), Some(false), NOW,
        );
        assert(result == 0);
    }

    fn witness_not_continuing_charge_is_excluded() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(false), Some(true), Some(false), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_unknown_continuing_charge_is_not_assessed() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), None, Some(true), Some(false), NOW,
        );
        assert(result == 0);
    }

    fn witness_unverified_continuing_charge_is_excluded() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), Some(false), Some(false), NOW,
        );
        assert(result == 3) by(compute);
    }

    fn witness_unknown_owner_verification_is_not_assessed() {
        let result = classify_orphan_task!(
            Some(true), Some(false), Some(true), Some((NOW - ORPHAN_LOOKBACK_SECONDS - 1) as u64),
            Some(true), Some(true), Some(1), Some(true), None, Some(false), NOW,
        );
        assert(result == 0);
    }

    fn witness_cpu_p95_at_twenty_percent_is_eligible() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        );
        assert(result == 4);
    }

    fn witness_cpu_p95_above_twenty_percent_is_excluded() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(201), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        );
        assert(result == 3) by(compute);
    }

    fn witness_partial_thirty_day_cpu_evidence_is_unknown() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(false), Some(false),
        );
        assert(result == 0) by(compute);
    }

    fn witness_cpu_metric_window_overlookback_is_invalid() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(200), Some((CPU_LOOKBACK_SECONDS + 1) as u64), Some(true), Some(false),
        );
        assert(result == 2);
    }

    fn witness_zero_cpu_reservation_is_excluded() {
        let result = classify_underutilized_service!(
            Some(true), Some(0), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(false),
        );
        assert(result == 3) by(compute);
    }

    fn witness_cpu_latency_headroom_is_excluded() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), Some(true),
        );
        assert(result == 3) by(compute);
    }

    fn witness_unknown_latency_headroom_is_not_assessed() {
        let result = classify_underutilized_service!(
            Some(true), Some(2000), Some(200), Some(CPU_LOOKBACK_SECONDS), Some(true), None,
        );
        assert(result == 0) by(compute);
    }

    fn main() {}
}
