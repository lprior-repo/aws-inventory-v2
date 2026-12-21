#![forbid(unsafe_code)]
#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wother03/core.rs"]
mod wother03_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    /// The deployed FSx classifier calls this same checked integer gate. The
    /// witness covers the threshold, its adjacent miss, and the largest capacity.
    fn fsx_capacity_gate_matches_its_observed_boundary() -> (answer: bool)
        ensures answer == true,
    {
        wother03_core::free_capacity_at_least_ninety_percent(90, 100)
            && !wother03_core::free_capacity_at_least_ninety_percent(89, 100)
            && wother03_core::free_capacity_at_least_ninety_percent(
                u64::MAX - u64::MAX / 10,
                u64::MAX,
            )
            && !wother03_core::free_capacity_at_least_ninety_percent(101, 100)
    }

    /// The Kinesis classifier delegates exactly this gate: both ingress
    /// aggregates must be zero and the deployed stream must have no consumers,
    /// protection, or excessive retention. On-demand does not require shards.
    fn kinesis_gate_rejects_counterexamples() -> (answer: bool)
        ensures answer == true,
    {
        wother03_core::kinesis_empty_signal(
            0, 0, 3, wother03_core::StreamMode::Provisioned, 0, false, 24,
        )
            && !wother03_core::kinesis_empty_signal(
                1, 0, 3, wother03_core::StreamMode::Provisioned, 0, false, 24,
            )
            && !wother03_core::kinesis_empty_signal(
                0, 1, 3, wother03_core::StreamMode::Provisioned, 0, false, 24,
            )
            && !wother03_core::kinesis_empty_signal(
                0, 0, 3, wother03_core::StreamMode::Provisioned, 1, false, 24,
            )
            && !wother03_core::kinesis_empty_signal(
                0, 0, 3, wother03_core::StreamMode::Provisioned, 0, true, 24,
            )
            && !wother03_core::kinesis_empty_signal(
                0, 0, 3, wother03_core::StreamMode::Provisioned, 0, false, 25,
            )
            && !wother03_core::kinesis_empty_signal(
                0, 0, 0, wother03_core::StreamMode::Provisioned, 0, false, 24,
            )
            && wother03_core::kinesis_empty_signal(
                0, 0, 0, wother03_core::StreamMode::OnDemand, 0, false, 24,
            )
    }

    fn main() {
        assert(fsx_capacity_gate_matches_its_observed_boundary());
        assert(kinesis_gate_rejects_counterexamples());
    }
}
