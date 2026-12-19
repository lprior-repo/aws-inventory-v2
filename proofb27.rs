#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-aib271850/crates/assessment/src/finance/b27/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn current_partition_is_selected() -> (result: bool)
        ensures result == true,
    {
        production_decision::version_is_current(7, 7)
    }

    fn superseded_partition_is_excluded() -> (result: bool)
        ensures result == false,
    {
        production_decision::version_is_current(6, 7)
    }

    fn identical_billing_period_is_accepted() -> (result: bool)
        ensures result == true,
    {
        production_decision::period_matches(b"2026-01", b"2026-01")
    }

    fn different_billing_period_is_rejected() -> (result: bool)
        ensures result == false,
    {
        let manifest = [49u8, 48, 50, 54, 45, 48, 49];
        let requested = [50u8, 48, 50, 54, 45, 48, 49];
        assert(manifest@[0] == 49);
        assert(requested@[0] == 50);
        assert(manifest@ != requested@);
        production_decision::period_matches(&manifest, &requested)
    }

    fn common_prefix_billing_period_suffix_mismatch_is_rejected() -> (result: bool)
        ensures result == false,
    {
        let manifest = [50u8, 48, 50, 54, 45, 48, 49];
        let requested = [50u8, 48, 50, 54, 45, 48, 50];
        assert(manifest@.subrange(0, 6) =~= requested@.subrange(0, 6));
        assert(manifest@[6] == 49);
        assert(requested@[6] == 50);
        assert(manifest@ != requested@);
        production_decision::period_matches(&manifest, &requested)
    }

    fn empty_or_unsupported_schema_fails_admission() -> (result: bool)
        ensures result == false,
    {
        production_decision::schema_admitted(0, 256, 256, false, false, false)
    }

    fn unsupported_column_blocks_schema_admission() -> (result: bool)
        ensures result == false,
    {
        production_decision::schema_admitted(14, 256, 256, false, true, true)
    }

    fn schema_above_limit_fails_admission() -> (result: bool)
        ensures result == false,
    {
        production_decision::schema_admitted(257, 257, 256, true, true, true)
    }

    fn schema_with_missing_required_column_fails_admission() -> (result: bool)
        ensures result == false,
    {
        production_decision::schema_admitted(14, 256, 256, true, false, true)
    }

    fn schema_without_cost_column_fails_admission() -> (result: bool)
        ensures result == false,
    {
        production_decision::schema_admitted(14, 256, 256, true, true, false)
    }

    fn supported_schema_is_admitted() -> (result: bool)
        ensures result == true,
    {
        production_decision::schema_admitted(14, 256, 256, true, true, true)
    }

    fn hex_nibbles_combine_into_a_byte() -> (result: Option<u8>)
        ensures result == Some(255u8),
    {
        production_decision::combine_hex_nibbles(15, 15)
    }

    fn out_of_range_hex_nibble_is_rejected() -> (result: Option<u8>)
        ensures result == None,
    {
        production_decision::combine_hex_nibbles(16, 0)
    }
    fn decimal_nibble_maps_to_its_value() -> (result: Option<u8>)
        ensures result == Some(9u8),
    {
        production_decision::hex_nibble(b'9')
    }


    fn two_selected_shards_with_exact_exports_are_admitted() -> (result: Option<usize>)
        ensures result == Some(2usize),
    {
        production_decision::admitted_complete_shards(2, 2, 2, 2, 2, 2, 0)
    }

    fn general_manifest_selection_and_verified_export_counts_are_admitted(
        expected: usize,
        selected: usize,
        bounds: usize,
        loaded: usize,
        verified: usize,
        exported: usize,
        missing: usize,
    ) -> (result: Option<usize>)
        ensures result.is_some() == (expected > 0
            && expected <= bounds
            && selected <= bounds
            && selected == expected
            && loaded == selected
            && verified == loaded
            && exported == verified
            && missing == 0),
        result.is_some() ==> result.unwrap() == selected,
    {
        production_decision::admitted_complete_shards(
            expected, selected, bounds, loaded, verified, exported, missing,
        )
    }

    fn selected_partition_checksum_rows_and_export_match_before_ledger() -> (result: bool)
        ensures result == true,
    {
        production_decision::verified_shard_matches(
            "partition-a", &[1u8; 32], "partition-a", &[1u8; 32], &[1u8; 32], 1, 1,
        )
    }

    fn checksum_verified_empty_partition_with_empty_export_is_admitted() -> (result: bool)
        ensures result == true,
    {
        production_decision::verified_shard_matches(
            "partition-empty", &[1u8; 32], "partition-empty", &[1u8; 32], &[1u8; 32], 0, 0,
        )
    }

    fn zero_record_shard_with_mismatched_export_is_rejected() -> (result: bool)
        ensures result == false,
    {
        production_decision::verified_shard_matches(
            "partition-empty", &[1u8; 32], "partition-empty", &[1u8; 32], &[1u8; 32], 0, 1,
        )
    }

    fn manifest_checksum_mismatch_blocks_ledger_ingestion() -> (result: bool)
        ensures result == false,
    {
        production_decision::verified_shard_matches(
            "partition-a", &[1u8; 32], "partition-a", &[2u8; 32], &[2u8; 32], 1, 1,
        )
    }

    fn partition_mismatch_blocks_ledger_ingestion() -> (result: bool)
        ensures result == false,
    {
        production_decision::verified_shard_matches(
            "partition-a", &[1u8; 32], "partition-b", &[1u8; 32], &[1u8; 32], 1, 1,
        )
    }

    fn truncated_export_rows_block_ledger_ingestion() -> (result: bool)
        ensures result == false,
    {
        production_decision::verified_shard_matches(
            "partition-a", &[1u8; 32], "partition-a", &[1u8; 32], &[1u8; 32], 2, 1,
        )
    }

    fn omitted_selected_shard_cannot_be_admitted() -> (result: Option<usize>)
        ensures result == None,
    {
        production_decision::admitted_complete_shards(2, 1, 2, 1, 1, 1, 1)
    }

    fn zero_expected_shards_cannot_be_admitted() -> (result: Option<usize>)
        ensures result == None,
    {
        production_decision::admitted_complete_shards(0, 0, 2, 0, 0, 0, 0)
    }

    fn manifest_selection_over_bound_cannot_be_admitted() -> (result: Option<usize>)
        ensures result == None,
    {
        production_decision::admitted_complete_shards(2, 3, 2, 3, 3, 3, 0)
    }

    fn omitted_verified_shard_cannot_be_admitted() -> (result: Option<usize>)
        ensures result == None,
    {
        production_decision::admitted_complete_shards(2, 2, 2, 2, 1, 2, 0)
    }

    fn omitted_exported_shard_cannot_be_admitted() -> (result: Option<usize>)
        ensures result == None,
    {
        production_decision::admitted_complete_shards(2, 2, 2, 2, 2, 1, 0)
    }

    fn unsupported_digest_byte_is_rejected() -> (result: Option<u8>)
        ensures result == None,
    {
        production_decision::hex_nibble(b'g')
    }

    fn uppercase_nibble_maps_to_its_value() -> (result: Option<u8>)
        ensures result == Some(15u8),
    {
        production_decision::hex_nibble(b'F')
    }

    fn lowercase_nibble_maps_to_its_value() -> (result: Option<u8>)
        ensures result == Some(10u8),
    {
        production_decision::hex_nibble(b'a')
    }

}
