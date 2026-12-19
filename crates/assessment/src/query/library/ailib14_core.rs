//! Pure registration constants shared by the topic pack and its standalone proof.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const PACK_NUMBER: u8 = 14;
#[cfg_attr(inventory_verus, verus_verify)]
pub const QUESTION_COUNT: usize = 5;

#[cfg_attr(inventory_verus, verus_verify)]
pub const IDENTIFIERS_ID: u32 = 141;
#[cfg_attr(inventory_verus, verus_verify)]
pub const COUNT_BY_ACCOUNT_ID: u32 = 142;
#[cfg_attr(inventory_verus, verus_verify)]
pub const COUNT_BY_REGION_ID: u32 = 143;
#[cfg_attr(inventory_verus, verus_verify)]
pub const BY_STATE_ID: u32 = 144;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MISSING_DETAILS_ID: u32 = 145;
