#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[inline]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(used: usize, incoming: usize, limit: usize) -> bool[
    used <= limit && incoming <= limit - used
]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures
    fits == (used as int + incoming as int <= limit as int),
))]
pub(crate) fn chunk_fits(used: usize, incoming: usize, limit: usize) -> bool {
    match limit.checked_sub(used) {
        Some(remaining) => within_remaining_capacity(remaining, incoming),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(remaining: usize, incoming: usize) -> bool[incoming <= remaining]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == (incoming as int <= remaining as int),))]
fn within_remaining_capacity(remaining: usize, incoming: usize) -> bool {
    incoming <= remaining
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(remaining: u128, incoming: u128) -> bool[incoming <= remaining]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == (incoming as int <= remaining as int),))]
fn within_remaining_u128(remaining: u128, incoming: u128) -> bool {
    incoming <= remaining
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(output_bytes: u128, byte_limit: u128) -> bool[output_bytes <= byte_limit]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == (output_bytes <= byte_limit),))]
pub(crate) fn byte_limit_fits(output_bytes: u128, byte_limit: u128) -> bool {
    output_bytes <= byte_limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(total: u128, added: u128) -> bool[total <= u128::MAX - added]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures
    fits == (total as int + added as int <= u128::MAX as int),
))]
pub(crate) fn encoded_sum_fits(total: u128, added: u128) -> bool {
    match u128::MAX.checked_sub(added) {
        Some(remaining) => within_remaining_u128(remaining, total),
        None => false,
    }
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (total as int + added as int <= u128::MAX as int),
    result.is_some() ==> result.unwrap() as int == total as int + added as int,
))]
pub(crate) fn add_encoded_bytes(total: u128, added: u128) -> Option<u128> {
    if encoded_sum_fits(total, added) {
        total.checked_add(added)
    } else {
        None
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn encoded_bytes_from(files: Seq<&[u8]>, index: int) -> int
        decreases files.len() as int - index,
    {
        if index < 0 || index >= files.len() as int {
            0
        } else {
            files[index]@.len() as int + encoded_bytes_from(files, index + 1)
        }
    }

    pub(super) proof fn encoded_bytes_from_nonnegative(files: Seq<&[u8]>, index: int)
        requires 0 <= index <= files.len() as int,
        ensures encoded_bytes_from(files, index) >= 0,
        decreases files.len() as int - index,
    {
        if index < files.len() as int {
            encoded_bytes_from_nonnegative(files, index + 1);
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(file_count: usize, file_limit: usize) -> bool[file_count <= file_limit]))]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == (file_count <= file_limit),))]
pub(crate) fn file_limit_fits(file_count: usize, file_limit: usize) -> bool {
    file_count <= file_limit
}
