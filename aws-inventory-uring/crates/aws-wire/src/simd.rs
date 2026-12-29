use wide::{CmpEq, u8x32};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Masks {
    pub(crate) quote: u64,
    pub(crate) backslash: u64,
    pub(crate) open: u64,
    pub(crate) close: u64,
    pub(crate) bad: u64,
    pub(crate) ctl: u64,
}

#[inline]
fn matching(bytes: u8x32, needle: u8) -> u8x32 {
    bytes.cmp_eq(u8x32::splat(needle))
}

#[inline]
fn at_most(bytes: u8x32, limit: u8) -> u8x32 {
    matching(bytes.max(u8x32::splat(limit)), limit)
}

#[inline]
fn mask(bytes: u8x32) -> u32 {
    bytes.move_mask() as u32
}

#[inline]
fn invalid_text(bytes: u8x32) -> u8x32 {
    bytes | matching(bytes, 0)
}

#[inline]
fn half(bytes: u8x32) -> Masks {
    let folded = bytes | u8x32::splat(0x20);
    Masks {
        quote: u64::from(mask(matching(bytes, b'"'))),
        backslash: u64::from(mask(matching(bytes, b'\\'))),
        open: u64::from(mask(matching(folded, b'{'))),
        close: u64::from(mask(matching(folded, b'}'))),
        bad: u64::from(mask(invalid_text(bytes))),
        ctl: u64::from(mask(at_most(bytes, 0x1f))),
    }
}

#[inline]
pub(crate) fn masks(block: &[u8; 64]) -> Masks {
    let lo = half(u8x32::new(*block.first_chunk::<32>().unwrap_or(&[0; 32])));
    let hi = half(u8x32::new(*block.last_chunk::<32>().unwrap_or(&[0; 32])));
    Masks {
        quote: lo.quote | hi.quote << 32,
        backslash: lo.backslash | hi.backslash << 32,
        open: lo.open | hi.open << 32,
        close: lo.close | hi.close << 32,
        bad: lo.bad | hi.bad << 32,
        ctl: lo.ctl | hi.ctl << 32,
    }
}

#[inline]
pub(crate) fn string_window<const CTL: bool>(p: &[u8; 32]) -> (u32, u32, u32) {
    let bytes = u8x32::new(*p);
    let bad = if CTL {
        bytes | at_most(bytes, 0x1f)
    } else {
        invalid_text(bytes)
    };
    (
        mask(matching(bytes, b'"')),
        mask(matching(bytes, b'\\')),
        mask(bad),
    )
}

#[inline]
pub(crate) fn lt_amp(p: &[u8; 32]) -> (u32, u32, u32) {
    let bytes = u8x32::new(*p);
    (
        mask(matching(bytes, b'<')),
        mask(matching(bytes, b'&')),
        mask(invalid_text(bytes)),
    )
}

#[inline]
pub(crate) fn json_special(p: &[u8; 32]) -> u32 {
    let (quote, slash, bad) = string_window::<true>(p);
    quote | slash | bad
}

#[inline]
pub(crate) fn name_end(p: &[u8; 32]) -> u32 {
    let bytes = u8x32::new(*p);
    mask(at_most(bytes, b' ') | matching(bytes, b'>') | matching(bytes, b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bytes_match_scalar_classification_at_every_lane() {
        for offset in 0..=u8::MAX {
            let block = std::array::from_fn(|i| offset.wrapping_add(i as u8));
            let actual = masks(&block);
            let bits = |accept: fn(u8) -> bool| {
                block.iter().enumerate().fold(0u64, |acc, (i, &value)| {
                    acc | (u64::from(accept(value)) << i)
                })
            };
            assert_eq!(actual.quote, bits(|c| c == b'"'));
            assert_eq!(actual.backslash, bits(|c| c == b'\\'));
            assert_eq!(actual.open, bits(|c| matches!(c, b'[' | b'{')));
            assert_eq!(actual.close, bits(|c| matches!(c, b']' | b'}')));
            assert_eq!(actual.ctl, bits(|c| c < 0x20));
            assert_eq!(actual.bad, bits(|c| c >= 128 || c == 0));
            let p = block.first_chunk::<32>().unwrap_or(&[0; 32]);
            assert_eq!(
                name_end(p),
                bits(|c| c <= 32 || matches!(c, b'>' | b'/')) as u32
            );
            assert_eq!(
                lt_amp(p),
                (
                    bits(|c| c == b'<') as u32,
                    bits(|c| c == b'&') as u32,
                    actual.bad as u32
                )
            );
            assert_eq!(
                json_special(p),
                (actual.quote | actual.backslash | actual.bad | actual.ctl) as u32
            );
        }
    }
}
