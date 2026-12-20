use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/mermaid/nibble.rs"]
mod mermaid_nibble;

verus! {

fn production_checked_nibble_matches_contract(byte: u8) {
    let digit = mermaid_nibble::checked_nibble(byte);
    assert(digit.is_Some() == (byte <= 15));
    assert(match digit {
        Some(digit) => digit as int == byte as int,
        None => byte > 0x0f,
    });
}

fn production_checked_nibble_covers_hex_emission(byte: u8) {
    assert((byte >> 4u8) <= 15u8) by (bit_vector);
    assert((byte & 15u8) <= 15u8) by (bit_vector);
    let high_byte = byte >> 4;
    let low_byte = byte & 0x0f;
    let high = mermaid_nibble::checked_nibble(high_byte);
    let low = mermaid_nibble::checked_nibble(low_byte);
    assert(high.is_some() && low.is_some());
}

fn production_identity_encoding_len_is_exact(
    account: usize,
    region: usize,
    kind: usize,
    id: usize,
) {
    let len = mermaid_nibble::identity_encoding_len(account, region, kind, id);
    assert(len.is_Some() ==> len.unwrap() as int == 4 + account as int + account as int
        + region as int + region as int + kind as int + kind as int + id as int + id as int);
}

} // verus!
fn main() {}
