#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(value: &str) -> bool[value.len() > 0]))]
#[cfg_attr(inventory_verus, verus_spec(nonempty => ensures
    nonempty == (value.len() > 0),
))]
pub fn has_text(value: &str) -> bool {
    !value.is_empty()
}

pub fn logical_id_is_valid(value: &str) -> bool {
    has_text(value)
        && value.len() <= 255
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_uppercase())
}

pub fn resource_type_is_valid(value: &str) -> bool {
    has_text(value)
        && value.len() <= 256
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == ':')
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_uppercase())
}

pub fn physical_id_is_valid(value: &str) -> bool {
    has_text(value) && value.len() <= 1024 && !value.chars().any(char::is_control)
}
