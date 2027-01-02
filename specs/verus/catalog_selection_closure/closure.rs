use std::io::Write as _;
use vstd::prelude::*;
verus! {
spec fn expected(mask: u8) -> u8 {
    if mask == 0 { 255u8 } else {
        64u8 | (if mask & 1u8 != 0 { 63u8 } else { 0u8 })
             | (if mask & 2u8 != 0 { 62u8 } else { 0u8 })
             | (if mask & 4u8 != 0 { 60u8 } else { 0u8 })
             | (if mask & 8u8 != 0 { 128u8 } else { 0u8 })
    }
}

fn select(mask: u8) -> (out: u8)
    requires mask < 16
    ensures out == expected(mask)
{
    if mask == 0 { return 255; }
    let roots = (mask & 7) | (if mask & 8 != 0 { 64 } else { 0 });
    let plain = roots | (if roots & 1 != 0 { 2 } else { 0 });
    let branch = plain | (if plain & 2 != 0 { 4 } else { 0 });
    let tag = branch | (if branch & 4 != 0 { 8 } else { 0 });
    let alternatives = tag | (if tag & 8 != 0 { 48 } else { 0 });
    let closed = alternatives | (if alternatives & 64 != 0 { 128 } else { 0 });
    let result = closed | 64;
    assert(result == expected(mask)) by(bit_vector)
        requires
            mask > 0, mask < 16,
            roots == (mask & 7u8) | (if mask & 8u8 != 0 { 64u8 } else { 0u8 }),
            plain == roots | (if roots & 1u8 != 0 { 2u8 } else { 0u8 }),
            branch == plain | (if plain & 2u8 != 0 { 4u8 } else { 0u8 }),
            tag == branch | (if branch & 4u8 != 0 { 8u8 } else { 0u8 }),
            alternatives == tag | (if tag & 8u8 != 0 { 48u8 } else { 0u8 }),
            closed == alternatives | (if alternatives & 64u8 != 0 { 128u8 } else { 0u8 }),
            result == closed | 64u8,
            expected(mask) == 64u8 | (if mask & 1u8 != 0 { 63u8 } else { 0u8 })
                | (if mask & 2u8 != 0 { 62u8 } else { 0u8 })
                | (if mask & 4u8 != 0 { 60u8 } else { 0u8 })
                | (if mask & 8u8 != 0 { 128u8 } else { 0u8 }),
    ;
    result
}
}
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    for mask in 0..16 {
        emit(format_args!("{mask},{}", select(mask)));
    }
}
