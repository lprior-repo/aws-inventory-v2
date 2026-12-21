#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(not(inventory_verus))]
compile_error!("run this artifact with Verus and --cfg inventory_verus");

#[cfg(inventory_verus)]
use vstd::prelude::*;

// This module is the exact file included by crates/assessment/src/waste/wother03.rs.
// No production decision function is duplicated in this proof harness.
#[path = "../../../crates/assessment/src/waste/wother03/core.rs"]
mod production_core;

#[cfg(inventory_verus)]
verus! {
    pub fn production_fsx_boundary_witnesses() -> (result: bool)
        ensures result
    {
        let at_boundary = production_core::free_capacity_at_least_ninety_percent(90, 100);
        let below_boundary = production_core::free_capacity_at_least_ninety_percent(89, 100);
        let above_capacity = production_core::free_capacity_at_least_ninety_percent(101, 100);
        assert(at_boundary);
        assert(!below_boundary);
        assert(!above_capacity);
        at_boundary && !below_boundary && !above_capacity
    }

    pub fn production_kinesis_boundary_witnesses() -> (result: bool)
        ensures result
    {
        let empty = production_core::kinesis_empty_signal(
            0, 0, 0, production_core::StreamMode::OnDemand, 0, false, 24,
        );
        let provisioned_without_shards = production_core::kinesis_empty_signal(
            0, 0, 0, production_core::StreamMode::Provisioned, 0, false, 24,
        );
        let active_consumer = production_core::kinesis_empty_signal(
            0, 0, 1, production_core::StreamMode::OnDemand, 1, false, 24,
        );
        let deletion_protected = production_core::kinesis_empty_signal(
            0, 0, 1, production_core::StreamMode::OnDemand, 0, true, 24,
        );
        let beyond_retention = production_core::kinesis_empty_signal(
            0, 0, 1, production_core::StreamMode::OnDemand, 0, false, 25,
        );
        assert(empty);
        assert(!provisioned_without_shards);
        assert(!active_consumer);
        assert(!deletion_protected);
        assert(!beyond_retention);
        empty && !provisioned_without_shards && !active_consumer
            && !deletion_protected && !beyond_retention
    }
}

fn main() {}
