
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(flux)]
use std::option::Option;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (manifest_version == requested_version),))]
#[cfg_attr(flux, flux::sig(fn(manifest_version: u32, requested_version: u32) -> bool))]
pub(super) fn version_is_current(manifest_version: u32, requested_version: u32) -> bool {
    manifest_version == requested_version
}

#[cfg_attr(flux, flux::sig(fn(manifest_period: &[u8], requested_period: &[u8]) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (manifest_period@ == requested_period@),
))]
pub(super) fn period_matches(manifest_period: &[u8], requested_period: &[u8]) -> bool {
    let len = manifest_period.len();
    if len != requested_period.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            len == manifest_period@.len(),
            len == requested_period@.len(),
            index <= len,
            forall|i: int| 0 <= i < index ==> manifest_period@[i] == requested_period@[i],
        decreases len - index,
    ))]
    while index < len {
        let (Some(left), Some(right)) = (manifest_period.get(index), requested_period.get(index))
        else {
            return false;
        };
        if left != right {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(manifest_period@ =~= requested_period@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (field_count > 0
        && field_count <= maximum
        && maximum <= hard_maximum
        && all_columns_supported
        && required_columns_present
        && has_cost_column),
))]
#[cfg_attr(flux, flux::sig(fn(
    field_count: usize,
    maximum: usize,
    hard_maximum: usize,
    all_columns_supported: bool,
    required_columns_present: bool,
    has_cost_column: bool,
) -> bool))]
pub(super) fn schema_admitted(
    field_count: usize,
    maximum: usize,
    hard_maximum: usize,
    all_columns_supported: bool,
    required_columns_present: bool,
    has_cost_column: bool,
) -> bool {
    field_count > 0
        && field_count <= maximum
        && maximum <= hard_maximum
        && all_columns_supported
        && required_columns_present
        && has_cost_column
}

#[cfg_attr(flux, flux::sig(fn(name: &str) -> bool))]
pub(super) fn supported_column(name: &str) -> bool {
    matches!(
        name,
        "bill_billing_period_start_date"
            | "bill_payer_account_id"
            | "line_item_line_item_type"
            | "line_item_usage_account_id"
            | "line_item_usage_start_date"
            | "line_item_usage_end_date"
            | "line_item_usage_amount"
            | "line_item_currency_code"
            | "line_item_usage_type"
            | "product_servicecode"
            | "product_region"
            | "line_item_unblended_cost"
            | "line_item_net_unblended_cost"
            | "reservation_reservation_a_r_n"
            | "line_item_availability_zone"
            | "line_item_resource_id"
            | "product_model"
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: &[u8; 32], right: &[u8; 32]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (
    left[0] == right[0] && left[1] == right[1] && left[2] == right[2] && left[3] == right[3]
        && left[4] == right[4] && left[5] == right[5] && left[6] == right[6] && left[7] == right[7]
        && left[8] == right[8] && left[9] == right[9] && left[10] == right[10] && left[11] == right[11]
        && left[12] == right[12] && left[13] == right[13] && left[14] == right[14] && left[15] == right[15]
        && left[16] == right[16] && left[17] == right[17] && left[18] == right[18] && left[19] == right[19]
        && left[20] == right[20] && left[21] == right[21] && left[22] == right[22] && left[23] == right[23]
        && left[24] == right[24] && left[25] == right[25] && left[26] == right[26] && left[27] == right[27]
        && left[28] == right[28] && left[29] == right[29] && left[30] == right[30] && left[31] == right[31]
),))]
pub(super) fn digest_bytes_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
    left[0] == right[0]
        && left[1] == right[1]
        && left[2] == right[2]
        && left[3] == right[3]
        && left[4] == right[4]
        && left[5] == right[5]
        && left[6] == right[6]
        && left[7] == right[7]
        && left[8] == right[8]
        && left[9] == right[9]
        && left[10] == right[10]
        && left[11] == right[11]
        && left[12] == right[12]
        && left[13] == right[13]
        && left[14] == right[14]
        && left[15] == right[15]
        && left[16] == right[16]
        && left[17] == right[17]
        && left[18] == right[18]
        && left[19] == right[19]
        && left[20] == right[20]
        && left[21] == right[21]
        && left[22] == right[22]
        && left[23] == right[23]
        && left[24] == right[24]
        && left[25] == right[25]
        && left[26] == right[26]
        && left[27] == right[27]
        && left[28] == right[28]
        && left[29] == right[29]
        && left[30] == right[30]
        && left[31] == right[31]
}

#[cfg(inventory_verus)]
verus! {}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == ((value as int >= 48 && value as int <= 57)
        || (value as int >= 97 && value as int <= 102)
        || (value as int >= 65 && value as int <= 70)),
    result.is_some() ==> result.unwrap() as int == if value as int >= 48 && value as int <= 57 {
        value as int - 48
    } else if value as int >= 97 && value as int <= 102 {
        value as int - 97 + 10
    } else {
        value as int - 65 + 10
    },
    result.is_some() ==> result.unwrap() <= 15,
))]
#[cfg_attr(flux, flux::sig(fn(value: u8) -> Option<u8{v: v <= 15}>))]
pub(super) fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        48..=57 => Some(value.wrapping_sub(48)),
        97..=102 => Some(value.wrapping_sub(97).wrapping_add(10)),
        65..=70 => Some(value.wrapping_sub(65).wrapping_add(10)),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (expected > 0
        && selected <= bounds
        && expected <= bounds
        && selected == expected
        && loaded == selected
        && verified == loaded
        && exported == verified
        && missing == 0),
    result.is_some() ==> result->Some_0 as int == selected as int,
))]
#[cfg_attr(flux, flux::sig(fn(
    expected: usize,
    selected: usize,
    bounds: usize,
    loaded: usize,
    verified: usize,
    exported: usize,
    missing: usize,
) -> Option<usize>))]
pub(super) fn admitted_complete_shards(
    expected: usize,
    selected: usize,
    bounds: usize,
    loaded: usize,
    verified: usize,
    exported: usize,
    missing: usize,
) -> Option<usize> {
    if expected == 0
        || selected > bounds
        || selected != expected
        || loaded != selected
        || verified != loaded
        || exported != verified
        || missing != 0
    {
        return None;
    }
    Some(selected)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@),))]
fn partition_ids_equal(left: &str, right: &str) -> bool {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    if left_bytes.len() != right_bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(left@);
            vstd::utf8::encode_utf8_valid_utf8(right@);
            assert(left.spec_bytes() != right.spec_bytes());
            assert(left@ != right@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= left_bytes.len(),
            left_bytes.len() == right_bytes.len(),
            forall|i: int| 0 <= i < index ==> left_bytes@[i] == right_bytes@[i],
            left_bytes@ =~= left.spec_bytes(),
            right_bytes@ =~= right.spec_bytes(),
        decreases left_bytes.len() - index,
    ))]
    while index < left_bytes.len() {
        if left_bytes.get(index) != right_bytes.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(left_bytes[index as int] != right_bytes[index as int]);
                assert(left_bytes@ != right_bytes@);
                assert(left.spec_bytes() != right.spec_bytes());
                assert(left@ != right@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(left@);
        assert(left.spec_bytes() =~= right.spec_bytes());
        vstd::utf8::decode_utf8_encode_utf8(left.spec_bytes());
        assert(vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(left@))
            == vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(right@)));
        vstd::utf8::encode_utf8_decode_utf8(left@);
        vstd::utf8::encode_utf8_decode_utf8(right@);
        assert(left@ == right@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (selected_partition@ == loaded_partition@
        && (selected_checksum@[0] == loaded_checksum@[0]
            && selected_checksum@[1] == loaded_checksum@[1]
            && selected_checksum@[2] == loaded_checksum@[2]
            && selected_checksum@[3] == loaded_checksum@[3]
            && selected_checksum@[4] == loaded_checksum@[4]
            && selected_checksum@[5] == loaded_checksum@[5]
            && selected_checksum@[6] == loaded_checksum@[6]
            && selected_checksum@[7] == loaded_checksum@[7]
            && selected_checksum@[8] == loaded_checksum@[8]
            && selected_checksum@[9] == loaded_checksum@[9]
            && selected_checksum@[10] == loaded_checksum@[10]
            && selected_checksum@[11] == loaded_checksum@[11]
            && selected_checksum@[12] == loaded_checksum@[12]
            && selected_checksum@[13] == loaded_checksum@[13]
            && selected_checksum@[14] == loaded_checksum@[14]
            && selected_checksum@[15] == loaded_checksum@[15]
            && selected_checksum@[16] == loaded_checksum@[16]
            && selected_checksum@[17] == loaded_checksum@[17]
            && selected_checksum@[18] == loaded_checksum@[18]
            && selected_checksum@[19] == loaded_checksum@[19]
            && selected_checksum@[20] == loaded_checksum@[20]
            && selected_checksum@[21] == loaded_checksum@[21]
            && selected_checksum@[22] == loaded_checksum@[22]
            && selected_checksum@[23] == loaded_checksum@[23]
            && selected_checksum@[24] == loaded_checksum@[24]
            && selected_checksum@[25] == loaded_checksum@[25]
            && selected_checksum@[26] == loaded_checksum@[26]
            && selected_checksum@[27] == loaded_checksum@[27]
            && selected_checksum@[28] == loaded_checksum@[28]
            && selected_checksum@[29] == loaded_checksum@[29]
            && selected_checksum@[30] == loaded_checksum@[30]
            && selected_checksum@[31] == loaded_checksum@[31])
        && (loaded_checksum@[0] == verified_checksum@[0]
            && loaded_checksum@[1] == verified_checksum@[1]
            && loaded_checksum@[2] == verified_checksum@[2]
            && loaded_checksum@[3] == verified_checksum@[3]
            && loaded_checksum@[4] == verified_checksum@[4]
            && loaded_checksum@[5] == verified_checksum@[5]
            && loaded_checksum@[6] == verified_checksum@[6]
            && loaded_checksum@[7] == verified_checksum@[7]
            && loaded_checksum@[8] == verified_checksum@[8]
            && loaded_checksum@[9] == verified_checksum@[9]
            && loaded_checksum@[10] == verified_checksum@[10]
            && loaded_checksum@[11] == verified_checksum@[11]
            && loaded_checksum@[12] == verified_checksum@[12]
            && loaded_checksum@[13] == verified_checksum@[13]
            && loaded_checksum@[14] == verified_checksum@[14]
            && loaded_checksum@[15] == verified_checksum@[15]
            && loaded_checksum@[16] == verified_checksum@[16]
            && loaded_checksum@[17] == verified_checksum@[17]
            && loaded_checksum@[18] == verified_checksum@[18]
            && loaded_checksum@[19] == verified_checksum@[19]
            && loaded_checksum@[20] == verified_checksum@[20]
            && loaded_checksum@[21] == verified_checksum@[21]
            && loaded_checksum@[22] == verified_checksum@[22]
            && loaded_checksum@[23] == verified_checksum@[23]
            && loaded_checksum@[24] == verified_checksum@[24]
            && loaded_checksum@[25] == verified_checksum@[25]
            && loaded_checksum@[26] == verified_checksum@[26]
            && loaded_checksum@[27] == verified_checksum@[27]
            && loaded_checksum@[28] == verified_checksum@[28]
            && loaded_checksum@[29] == verified_checksum@[29]
            && loaded_checksum@[30] == verified_checksum@[30]
            && loaded_checksum@[31] == verified_checksum@[31])
        && loaded_rows == exported_rows),
))]
#[cfg_attr(flux, flux::sig(fn(
    selected_partition: &str,
    selected_checksum: &[u8; 32],
    loaded_partition: &str,
    loaded_checksum: &[u8; 32],
    verified_checksum: &[u8; 32],
    loaded_rows: usize,
    exported_rows: usize,
) -> bool))]
pub(super) fn verified_shard_matches(
    selected_partition: &str,
    selected_checksum: &[u8; 32],
    loaded_partition: &str,
    loaded_checksum: &[u8; 32],
    verified_checksum: &[u8; 32],
    loaded_rows: usize,
    exported_rows: usize,
) -> bool {
    let selected_checksum_matches = digest_bytes_equal(selected_checksum, loaded_checksum);
    let verified_checksum_matches = digest_bytes_equal(loaded_checksum, verified_checksum);
    #[cfg(inventory_verus)]
    proof! {
        broadcast use vstd::array::group_array_axioms;
        assert(selected_checksum_matches == (
            selected_checksum@[0] == loaded_checksum@[0]
                && selected_checksum@[1] == loaded_checksum@[1]
                && selected_checksum@[2] == loaded_checksum@[2]
                && selected_checksum@[3] == loaded_checksum@[3]
                && selected_checksum@[4] == loaded_checksum@[4]
                && selected_checksum@[5] == loaded_checksum@[5]
                && selected_checksum@[6] == loaded_checksum@[6]
                && selected_checksum@[7] == loaded_checksum@[7]
                && selected_checksum@[8] == loaded_checksum@[8]
                && selected_checksum@[9] == loaded_checksum@[9]
                && selected_checksum@[10] == loaded_checksum@[10]
                && selected_checksum@[11] == loaded_checksum@[11]
                && selected_checksum@[12] == loaded_checksum@[12]
                && selected_checksum@[13] == loaded_checksum@[13]
                && selected_checksum@[14] == loaded_checksum@[14]
                && selected_checksum@[15] == loaded_checksum@[15]
                && selected_checksum@[16] == loaded_checksum@[16]
                && selected_checksum@[17] == loaded_checksum@[17]
                && selected_checksum@[18] == loaded_checksum@[18]
                && selected_checksum@[19] == loaded_checksum@[19]
                && selected_checksum@[20] == loaded_checksum@[20]
                && selected_checksum@[21] == loaded_checksum@[21]
                && selected_checksum@[22] == loaded_checksum@[22]
                && selected_checksum@[23] == loaded_checksum@[23]
                && selected_checksum@[24] == loaded_checksum@[24]
                && selected_checksum@[25] == loaded_checksum@[25]
                && selected_checksum@[26] == loaded_checksum@[26]
                && selected_checksum@[27] == loaded_checksum@[27]
                && selected_checksum@[28] == loaded_checksum@[28]
                && selected_checksum@[29] == loaded_checksum@[29]
                && selected_checksum@[30] == loaded_checksum@[30]
                && selected_checksum@[31] == loaded_checksum@[31]));
        assert(verified_checksum_matches == (
            loaded_checksum@[0] == verified_checksum@[0]
                && loaded_checksum@[1] == verified_checksum@[1]
                && loaded_checksum@[2] == verified_checksum@[2]
                && loaded_checksum@[3] == verified_checksum@[3]
                && loaded_checksum@[4] == verified_checksum@[4]
                && loaded_checksum@[5] == verified_checksum@[5]
                && loaded_checksum@[6] == verified_checksum@[6]
                && loaded_checksum@[7] == verified_checksum@[7]
                && loaded_checksum@[8] == verified_checksum@[8]
                && loaded_checksum@[9] == verified_checksum@[9]
                && loaded_checksum@[10] == verified_checksum@[10]
                && loaded_checksum@[11] == verified_checksum@[11]
                && loaded_checksum@[12] == verified_checksum@[12]
                && loaded_checksum@[13] == verified_checksum@[13]
                && loaded_checksum@[14] == verified_checksum@[14]
                && loaded_checksum@[15] == verified_checksum@[15]
                && loaded_checksum@[16] == verified_checksum@[16]
                && loaded_checksum@[17] == verified_checksum@[17]
                && loaded_checksum@[18] == verified_checksum@[18]
                && loaded_checksum@[19] == verified_checksum@[19]
                && loaded_checksum@[20] == verified_checksum@[20]
                && loaded_checksum@[21] == verified_checksum@[21]
                && loaded_checksum@[22] == verified_checksum@[22]
                && loaded_checksum@[23] == verified_checksum@[23]
                && loaded_checksum@[24] == verified_checksum@[24]
                && loaded_checksum@[25] == verified_checksum@[25]
                && loaded_checksum@[26] == verified_checksum@[26]
                && loaded_checksum@[27] == verified_checksum@[27]
                && loaded_checksum@[28] == verified_checksum@[28]
                && loaded_checksum@[29] == verified_checksum@[29]
                && loaded_checksum@[30] == verified_checksum@[30]
                && loaded_checksum@[31] == verified_checksum@[31]));
    }
    partition_ids_equal(selected_partition, loaded_partition)
        && selected_checksum_matches
        && verified_checksum_matches
        && loaded_rows == exported_rows
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (high <= 15 && low <= 15),
    result.is_some() ==> result.unwrap() as int == high as int * 16 + low as int,
))]
pub(super) fn combine_hex_nibbles(high: u8, low: u8) -> Option<u8> {
    if high > 15 || low > 15 {
        return None;
    }
    high.checked_mul(16)?.checked_add(low)
}

pub(super) fn decode_sha256(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let bytes = value.as_bytes();
    let mut output = [0_u8; 32];
    for index in 0_usize..32 {
        let offset = index.checked_mul(2)?;
        let high_byte = bytes.get(offset)?;
        let low_offset = offset.checked_add(1)?;
        let low_byte = bytes.get(low_offset)?;
        let high = hex_nibble(*high_byte)?;
        let low = hex_nibble(*low_byte)?;
        *output.get_mut(index)? = combine_hex_nibbles(high, low)?;
    }
    Some(output)
}
