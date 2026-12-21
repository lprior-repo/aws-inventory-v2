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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(width: usize, height: usize) -> bool[height > 0 && width > 0 && width <= 10240 && height <= 3200 && width <= 4194304 / height]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (width > 0 && height > 0 && width <= MAX_PNG_WIDTH && height <= MAX_PNG_HEIGHT
        && width <= MAX_PNG_PIXELS / height),
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Strict Flux and Verus prove height > 0 before the pixel-budget division"
)]
pub(crate) fn dimensions_admitted(width: usize, height: usize) -> bool {
    height > 0
        && width > 0
        && width <= MAX_PNG_WIDTH
        && height <= MAX_PNG_HEIGHT
        && width <= MAX_PNG_PIXELS / height
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(raw_bytes: usize, encoded_bytes: usize) -> bool[raw_bytes <= 20971520 && encoded_bytes <= 20971520 && raw_bytes <= 31457280 && encoded_bytes <= 31457280 - raw_bytes]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (raw_bytes <= MAX_PNG_BYTES && encoded_bytes <= MAX_PNG_BYTES && raw_bytes
        <= MAX_PNG_MEMORY_BYTES && encoded_bytes <= MAX_PNG_MEMORY_BYTES - raw_bytes),
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Strict Flux and Verus prove raw_bytes <= MAX_PNG_MEMORY_BYTES before the remaining-memory subtraction"
)]
pub(crate) fn memory_admitted(raw_bytes: usize, encoded_bytes: usize) -> bool {
    raw_bytes <= MAX_PNG_BYTES
        && encoded_bytes <= MAX_PNG_BYTES
        && raw_bytes <= MAX_PNG_MEMORY_BYTES
        && encoded_bytes <= MAX_PNG_MEMORY_BYTES - raw_bytes
}

#[cfg_attr(flux, flux::sig(fn(width: usize, height: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int == (width as int * 4 + 1) * height as int,
    (width <= MAX_PNG_WIDTH && height <= MAX_PNG_HEIGHT) ==> result.is_some(),
))]
pub(crate) fn raw_byte_count(width: usize, height: usize) -> Option<usize> {
    #[cfg(inventory_verus)]
    proof! {
        assert(usize::MAX as int >= 131_075_200int);
        assert((width <= MAX_PNG_WIDTH && height <= MAX_PNG_HEIGHT) ==> (width as int * 4int + 1int)
            * height as int <= 131_075_200int) by (nonlinear_arith);
    }
    match width.checked_mul(4) {
        None => None,
        Some(row_bytes) => match row_bytes.checked_add(1) {
            None => None,
            Some(row_stride) => row_stride.checked_mul(height),
        },
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(raw_bytes: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    raw_bytes <= MAX_PNG_MEMORY_BYTES,
    ensures
        result.is_some(),
        result.unwrap() as int == raw_bytes as int + 5int * (raw_bytes as int
            / MAX_DEFLATE_BLOCK_BYTES as int + if raw_bytes as int % MAX_DEFLATE_BLOCK_BYTES as int
            == 0 {
            0int
        } else {
            1int
        }) + 63int,
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Strict Flux and Verus prove the stored-block quotient/remainder arithmetic; subsequent size additions are checked"
)]
#[expect(
    clippy::manual_is_multiple_of,
    reason = "The explicit remainder stays identical to the Verus-proven stored-block sizing body"
)]
pub(crate) fn encoded_byte_count(raw_bytes: usize) -> Option<usize> {
    let block_count = raw_bytes / MAX_DEFLATE_BLOCK_BYTES
        + if raw_bytes % MAX_DEFLATE_BLOCK_BYTES == 0 {
            0
        } else {
            1
        };
    match block_count.checked_mul(5) {
        None => None,
        Some(block_bytes) => match raw_bytes.checked_add(block_bytes) {
            None => None,
            Some(stream_bytes) => stream_bytes.checked_add(63),
        },
    }
}
