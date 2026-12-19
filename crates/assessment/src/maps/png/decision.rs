#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! png_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

png_limits! {
    pub const MAX_PNG_WIDTH: usize = 10_240;
    pub const MAX_PNG_HEIGHT: usize = 3_200;
    pub const MAX_PNG_PIXELS: usize = 4_194_304;
    pub const MAX_PNG_MEMORY_BYTES: usize = 31_457_280;
    pub const MAX_PNG_BYTES: usize = 20_971_520;
    pub const MAX_DEFLATE_BLOCK_BYTES: usize = 65_535;
}

#[cfg_attr(
    flux,
    flux::sig(fn(width: usize, height: usize) -> bool[height > 0 && width > 0 && width <= 10240 && height <= 3200 && width <= 4194304 / height])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (width > 0 && height > 0
        && width <= MAX_PNG_WIDTH
        && height <= MAX_PNG_HEIGHT
        && width <= MAX_PNG_PIXELS / height),
))]
pub(crate) fn dimensions_admitted(width: usize, height: usize) -> bool {
    height > 0
        && width > 0
        && width <= MAX_PNG_WIDTH
        && height <= MAX_PNG_HEIGHT
        && MAX_PNG_PIXELS
            .checked_div(height)
            .is_some_and(|max_width| width <= max_width)
}

#[cfg_attr(
    flux,
    flux::sig(fn(raw_bytes: usize, encoded_bytes: usize) -> bool[raw_bytes <= 20971520 && encoded_bytes <= 20971520 && raw_bytes <= 31457280 && encoded_bytes <= 31457280 - raw_bytes])
)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn memory_admitted(raw_bytes: usize, encoded_bytes: usize) -> bool {
    raw_bytes <= MAX_PNG_BYTES
        && encoded_bytes <= MAX_PNG_BYTES
        && raw_bytes <= MAX_PNG_MEMORY_BYTES
        && MAX_PNG_MEMORY_BYTES
            .checked_sub(raw_bytes)
            .is_some_and(|remaining| encoded_bytes <= remaining)
}

#[cfg_attr(flux, flux::sig(fn(width: usize, height: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (width as int * 4 + 1 <= usize::MAX as int
        && (width as int * 4 + 1) * height as int <= usize::MAX as int),
    result.is_some() ==> result.unwrap() as int == (width as int * 4 + 1) * height as int,
))]
pub(crate) fn raw_byte_count(width: usize, height: usize) -> Option<usize> {
    width
        .checked_mul(4)
        .and_then(|row_bytes| row_bytes.checked_add(1))
        .and_then(|row_bytes| row_bytes.checked_mul(height))
}

#[cfg_attr(flux, flux::sig(fn(raw_bytes: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (raw_bytes as int
        + 5 * (raw_bytes as int / MAX_DEFLATE_BLOCK_BYTES as int
            + if raw_bytes as int % MAX_DEFLATE_BLOCK_BYTES as int == 0 { 0 } else { 1 })
        + 63 <= usize::MAX as int),
    result.is_some() ==> result.unwrap() as int
        == raw_bytes as int
            + 5 * (raw_bytes as int / MAX_DEFLATE_BLOCK_BYTES as int
                + if raw_bytes as int % MAX_DEFLATE_BLOCK_BYTES as int == 0 { 0 } else { 1 })
            + 63,
))]
pub(crate) fn encoded_byte_count(raw_bytes: usize) -> Option<usize> {
    let block_count = raw_bytes.div_ceil(MAX_DEFLATE_BLOCK_BYTES);
    block_count
        .checked_mul(5)
        .and_then(|block_bytes| raw_bytes.checked_add(block_bytes))
        .and_then(|stream_bytes| stream_bytes.checked_add(63))
}
