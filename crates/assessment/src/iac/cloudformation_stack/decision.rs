#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(value: &str) -> bool[value.len() > 0]))]
#[cfg_attr(inventory_verus, verus_spec(nonempty => ensures
    nonempty == (value.len() > 0),
))]
pub fn stack_id_has_text(value: &str) -> bool {
    !value.is_empty()
}
