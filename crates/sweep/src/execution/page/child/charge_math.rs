#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(used: usize, bytes: usize, cap: usize) ->
    (usize[if used + bytes <= cap { used + bytes } else { used }], bool[used + bytes <= cap])))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (used as int + bytes as int <= cap as int),
    result.0 as int == if result.1 { used as int + bytes as int } else { used as int },
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Short-circuiting proves used <= cap before subtraction and bytes <= cap - used before addition. The Verus and Flux checks exercise this exact guard."
)]
pub(crate) fn charge_bytes(used: usize, bytes: usize, cap: usize) -> (usize, bool) {
    if used <= cap && bytes <= cap - used {
        (used + bytes, true)
    } else {
        (used, false)
    }
}
