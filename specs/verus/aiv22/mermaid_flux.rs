#![allow(unexpected_cfgs)]

extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/mermaid/nibble.rs"]
mod production_nibble;

#[flux::opts(check_overflow = "strict")]
#[flux::sig(fn(value: u8) -> Option<u8[value]>[value <= 15])]
fn checked_nibble_fits(value: u8) -> Option<u8> {
    production_nibble::checked_nibble(value)
}

#[flux::opts(check_overflow = "strict")]
#[flux::sig(
    fn(account: usize, region: usize, kind: usize, id: usize)
        -> Option<usize{v: v == 4 + account + account + region + region + kind + kind + id + id}>
)]
fn identity_size_fits(account: usize, region: usize, kind: usize, id: usize) -> Option<usize> {
    production_nibble::identity_encoding_len(account, region, kind, id)
}
