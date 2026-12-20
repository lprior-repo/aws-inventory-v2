#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/b27/decision.rs"]
mod b27_decision;

use vstd::prelude::*;

verus! {
    fn accepted_case_two_partitions_are_loaded_exactly_once() -> (admitted: Option<usize>)
        ensures admitted == Some(2usize),
    {
        b27_decision::admitted_complete_shards(2, 2, 64, 2, 2, 2, 0)
    }

    fn missing_second_shard_marks_the_read_incomplete() -> (admitted: Option<usize>)
        ensures admitted.is_none(),
    {
        b27_decision::admitted_complete_shards(2, 2, 64, 2, 2, 2, 1)
    }

    fn superseded_manifest_version_is_excluded() {
        let current = b27_decision::version_is_current(2, 2);
        let before = b27_decision::version_is_current(1, 2);
        let after = b27_decision::version_is_current(3, 2);
        assert(current);
        assert(!before);
        assert(!after);
    }

    fn period_mismatch_blocks_the_read() {
        let manifest: &[u8] = &[50, 48, 50, 54, 45, 49, 49];
        let requested_other: &[u8] = &[50, 48, 50, 54, 45, 49, 50];
        let requested_same: &[u8] = &[50, 48, 50, 54, 45, 49, 49];
        let same_period = b27_decision::period_matches(manifest, requested_same);
        let other_period = b27_decision::period_matches(manifest, requested_other);
        assert(same_period);
        assert(!other_period);
    }

    fn per_shard_identity_chain_holds_for_matching_evidence(
        partition: &str,
        checksum: [u8; 32],
        rows: usize,
    ) {
        let matched = b27_decision::verified_shard_matches(
            partition,
            &checksum,
            partition,
            &checksum,
            &checksum,
            rows,
            rows,
        );
        assert(matched);
    }

    fn mismatched_verified_digest_breaks_the_chain(
        partition: &str,
        selected_checksum: [u8; 32],
        verified_checksum: [u8; 32],
        rows: usize,
    ) -> (matched: bool)
        ensures matched == (selected_checksum[0] == verified_checksum[0]
            && selected_checksum[1] == verified_checksum[1]
            && selected_checksum[2] == verified_checksum[2]
            && selected_checksum[3] == verified_checksum[3]
            && selected_checksum[4] == verified_checksum[4]
            && selected_checksum[5] == verified_checksum[5]
            && selected_checksum[6] == verified_checksum[6]
            && selected_checksum[7] == verified_checksum[7]
            && selected_checksum[8] == verified_checksum[8]
            && selected_checksum[9] == verified_checksum[9]
            && selected_checksum[10] == verified_checksum[10]
            && selected_checksum[11] == verified_checksum[11]
            && selected_checksum[12] == verified_checksum[12]
            && selected_checksum[13] == verified_checksum[13]
            && selected_checksum[14] == verified_checksum[14]
            && selected_checksum[15] == verified_checksum[15]
            && selected_checksum[16] == verified_checksum[16]
            && selected_checksum[17] == verified_checksum[17]
            && selected_checksum[18] == verified_checksum[18]
            && selected_checksum[19] == verified_checksum[19]
            && selected_checksum[20] == verified_checksum[20]
            && selected_checksum[21] == verified_checksum[21]
            && selected_checksum[22] == verified_checksum[22]
            && selected_checksum[23] == verified_checksum[23]
            && selected_checksum[24] == verified_checksum[24]
            && selected_checksum[25] == verified_checksum[25]
            && selected_checksum[26] == verified_checksum[26]
            && selected_checksum[27] == verified_checksum[27]
            && selected_checksum[28] == verified_checksum[28]
            && selected_checksum[29] == verified_checksum[29]
            && selected_checksum[30] == verified_checksum[30]
            && selected_checksum[31] == verified_checksum[31]),
    {
        b27_decision::verified_shard_matches(
            partition,
            &selected_checksum,
            partition,
            &verified_checksum,
            &verified_checksum,
            rows,
            rows,
        )
    }

    fn row_count_mismatch_never_matches(
        partition: &str,
        checksum: [u8; 32],
        loaded_rows: usize,
        exported_rows: usize,
    ) -> (matched: bool)
        ensures matched == (loaded_rows == exported_rows),
    {
        b27_decision::verified_shard_matches(
            partition,
            &checksum,
            partition,
            &checksum,
            &checksum,
            loaded_rows,
            exported_rows,
        )
    }

    fn hex_nibble_boundary_values_are_bounded() {
        let low = b27_decision::hex_nibble(48);
        let nine = b27_decision::hex_nibble(57);
        let lower = b27_decision::hex_nibble(97);
        let upper = b27_decision::hex_nibble(102);
        let below = b27_decision::hex_nibble(47);
        let above = b27_decision::hex_nibble(103);
        assert(low == Some(0u8));
        assert(nine == Some(9u8));
        assert(lower == Some(10u8));
        assert(upper == Some(15u8));
        assert(below.is_none());
        assert(above.is_none());
    }

    fn combined_nibbles_stay_within_one_byte() {
        let high_sixteen = b27_decision::combine_hex_nibbles(15, 0);
        let low_sixteen = b27_decision::combine_hex_nibbles(0, 15);
        let too_large = b27_decision::combine_hex_nibbles(16, 0);
        assert(high_sixteen == Some(240u8));
        assert(low_sixteen == Some(15u8));
        assert(too_large.is_none());
    }
}

fn main() {}