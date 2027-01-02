use makepad_widgets::{Vec4f, vec4};

const PALETTE: [u32; 8] = [
    0x4ea1ff, 0x55d9cb, 0xf0b429, 0xc792ea, 0xff7a90, 0x7bd88f, 0xffa261, 0x9aa7ff,
];
const NEUTRAL: u32 = 0x7d8696;
const FILL_ALPHA: f32 = 0.18;
const BORDER_ALPHA: f32 = 0.55;
const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

pub(crate) fn badge_colour(kind: &str) -> Vec4f {
    let trimmed_kind = kind.trim();
    if trimmed_kind.is_empty() {
        return hex(NEUTRAL);
    }
    let service = if let Some(api_kind) = trimmed_kind.strip_prefix("AWS::ApiOnly::") {
        api_kind.split_once("::").map(|(service, _)| service)
    } else {
        trimmed_kind.split("::").nth(1)
    };
    let Some(present_service) = service.filter(|part| !part.is_empty()) else {
        return hex(NEUTRAL);
    };
    let hash = present_service.bytes().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME)
    });
    let slots = u32::try_from(PALETTE.len()).unwrap_or(1);
    let remainder = hash.checked_rem(slots).unwrap_or(0);
    let slot = usize::try_from(remainder).unwrap_or(0);
    PALETTE
        .get(slot)
        .map_or_else(|| hex(NEUTRAL), |&rgb| hex(rgb))
}

pub(crate) fn pill_fill(kind: &str) -> Vec4f {
    with_alpha(badge_colour(kind), FILL_ALPHA)
}

pub(crate) fn pill_border(kind: &str) -> Vec4f {
    with_alpha(badge_colour(kind), BORDER_ALPHA)
}

fn with_alpha(colour: Vec4f, alpha: f32) -> Vec4f {
    vec4(colour.x, colour.y, colour.z, alpha)
}

pub(crate) fn hex(rgb: u32) -> Vec4f {
    let [_, red, green, blue] = rgb.to_be_bytes();
    vec4(
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
        1.0,
    )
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
    fn given_api_only_kinds_then_badge_colours_follow_the_service() {
        assert_eq!(
            badge_colour("AWS::ApiOnly::Bedrock::Agent"),
            badge_colour("AWS::Bedrock::Agent")
        );
        assert_eq!(
            badge_colour("AWS::ApiOnly::S3::Bucket"),
            badge_colour("AWS::S3::Bucket")
        );
        assert_ne!(
            badge_colour("AWS::ApiOnly::Bedrock::Agent"),
            badge_colour("AWS::ApiOnly::S3::Bucket")
        );
        assert_eq!(badge_colour("AWS::ApiOnly::Instance"), hex(NEUTRAL));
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
