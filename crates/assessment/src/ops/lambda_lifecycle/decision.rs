#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(digit =>
        ensures digit == (byte >= 48u8 && byte <= 57u8),
    )
)]
pub(crate) const fn digit_byte(byte: u8) -> bool {
    byte >= 48 && byte <= 57
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 97 && byte <= 122]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(lower =>
        ensures lower == (byte >= 97u8 && byte <= 122u8),
    )
)]
pub(crate) const fn lower_byte(byte: u8) -> bool {
    byte >= 97 && byte <= 122
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(byte: u8) -> bool[(byte >= 97 && byte <= 122) || (byte >= 48 && byte <= 57)]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(alnum =>
        ensures alnum == ((byte >= 97u8 && byte <= 122u8) || (byte >= 48u8 && byte <= 57u8)),
    )
)]
pub(crate) const fn alnum_byte(byte: u8) -> bool {
    lower_byte(byte) || digit_byte(byte)
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(byte: u8) -> bool[
            (byte >= 97 && byte <= 122)
                || (byte >= 48 && byte <= 57)
                || byte == 46
                || byte == 45
        ]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(canonical =>
        ensures canonical == (
            (byte >= 97u8 && byte <= 122u8)
            || (byte >= 48u8 && byte <= 57u8)
            || byte == 46u8
            || byte == 45u8
        ),
    )
)]
pub(crate) const fn canonical_byte(byte: u8) -> bool {
    alnum_byte(byte) || byte == b'.' || byte == b'-'
}

#[cfg_attr(
    flux,
    flux::sig(fn(bare: bool, segments_ok: bool) -> bool[bare || segments_ok])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (bare || segments_ok),
    )
)]
pub(crate) const fn admits_provided_suffix(bare: bool, segments_ok: bool) -> bool {
    bare || segments_ok
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(digit_run: bool, has_dot: bool, segment_ok: bool, extra_part: bool) -> bool[
            digit_run && !extra_part && (!has_dot || segment_ok)
        ]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (digit_run && !extra_part && (!has_dot || segment_ok)),
    )
)]
pub(crate) const fn admits_numeric_suffix(
    digit_run: bool,
    has_dot: bool,
    segment_ok: bool,
    extra_part: bool,
) -> bool {
    digit_run && !extra_part && (!has_dot || segment_ok)
}

#[cfg_attr(
    flux,
    flux::sig(fn(canonical: bool, configured: bool) -> bool[canonical && configured])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (canonical && configured),
    )
)]
pub(crate) const fn admits_runtime(canonical: bool, configured: bool) -> bool {
    canonical && configured
}

#[cfg_attr(flux, flux::sig(fn(lambda_kind: bool) -> bool[lambda_kind]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == lambda_kind,
    )
)]
pub(crate) const fn admits_runtime_kind(lambda_kind: bool) -> bool {
    lambda_kind
}
