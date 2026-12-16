//! Kind badges: one stable hue per AWS service, drawn as a pill behind a kind.

use makepad_widgets::*;

/// Badge hues in the order a stable hash of the service picks from.
const PALETTE: [u32; 8] = [
    0x4ea1ff, 0x55d9cb, 0xf0b429, 0xc792ea, 0xff7a90, 0x7bd88f, 0xffa261, 0x9aa7ff,
];
/// Hue for an empty kind.
const NEUTRAL: u32 = 0x7d8696;
/// Alpha of the pill fill over the table row.
const FILL_ALPHA: f32 = 0.18;
/// Alpha of the pill border.
const BORDER_ALPHA: f32 = 0.55;
/// FNV-1a 32-bit offset basis and prime.
const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

/// Hue for `kind`, chosen by its service part: `EC2` in `AWS::EC2::Instance`.
/// Kinds of one service share a hue; an empty kind gets the neutral grey.
pub(crate) fn badge_colour(kind: &str) -> Vec4f {
    let kind = kind.trim();
    if kind.is_empty() {
        return hex(NEUTRAL);
    }
    // Only the AWS::<Service>::<Type> shape has a service to hash; anything
    // else is unknown and gets the neutral colour.
    let Some(service) = kind.split("::").nth(1).filter(|part| !part.is_empty()) else {
        return hex(NEUTRAL);
    };
    let hash = service.bytes().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME)
    });
    let slots = u32::try_from(PALETTE.len()).unwrap_or(1);
    let slot = usize::try_from(hash.checked_rem(slots).unwrap_or(0)).unwrap_or(0);
    PALETTE
        .get(slot)
        .map_or_else(|| hex(NEUTRAL), |&rgb| hex(rgb))
}

/// Pill fill for `kind`: its badge hue at 18% alpha.
pub(crate) fn pill_fill(kind: &str) -> Vec4f {
    with_alpha(badge_colour(kind), FILL_ALPHA)
}

/// Pill border for `kind`: its badge hue at 55% alpha.
pub(crate) fn pill_border(kind: &str) -> Vec4f {
    with_alpha(badge_colour(kind), BORDER_ALPHA)
}

fn with_alpha(colour: Vec4f, alpha: f32) -> Vec4f {
    vec4(colour.x, colour.y, colour.z, alpha)
}

/// Opaque colour from a packed `0xRRGGBB` value.
pub(crate) fn hex(rgb: u32) -> Vec4f {
    let channel = |shift: u32| f32::from(u8::try_from((rgb >> shift) & 0xff).unwrap_or(0)) / 255.0;
    vec4(channel(16), channel(8), channel(0), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_two_kinds_of_one_service_then_they_share_a_badge_colour() {
        assert_eq!(
            badge_colour("AWS::EC2::Instance"),
            badge_colour("AWS::EC2::SecurityGroup")
        );
    }

    #[test]
    fn given_a_kind_without_a_service_segment_then_the_neutral_colour_is_used() {
        assert_eq!(badge_colour("Instance"), hex(NEUTRAL));
        assert_eq!(badge_colour("AWS::"), hex(NEUTRAL));
        assert_eq!(badge_colour("AWS::::Instance"), hex(NEUTRAL));
    }

    #[test]
    fn given_an_empty_kind_then_the_neutral_colour_is_used() {
        assert_eq!(badge_colour(""), hex(NEUTRAL));
        assert_eq!(badge_colour("   "), hex(NEUTRAL));
    }
}
