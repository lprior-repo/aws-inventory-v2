use crate::{Error, Result};

pub const PLAN_VERSION: u32 = 1;
pub const MAX_ACCOUNTS: usize = 100_000;
pub const MAX_PLAN_BYTES: usize = 16_777_216;
pub const MAX_REGIONS: usize = 128;
pub(crate) const MAX_SELECTORS: usize = 4_096;

pub(crate) fn text(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && !value.bytes().any(|byte| byte.is_ascii_control())
}

pub(crate) fn account(value: &str) -> Option<u64> {
    if value.len() != 12 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

pub(crate) fn region(value: &str) -> bool {
    text(value, 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && value.split('-').count() >= 3
        && value.split('-').all(|part| !part.is_empty())
}

pub(crate) fn environment(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 256
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(crate) const fn target(index: usize, valid: bool, field: &'static str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(Error::Target { index, field })
    }
}

pub(crate) fn selector(value: &str) -> bool {
    text(value, 256)
        && value.split(':').count() <= 2
        && value.split(':').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_accepts_exact_maximum_and_rejects_invalid_values() {
        assert!(text("a", 1));
        assert!(!text("", 1));
        assert!(!text("ab", 1));
        assert!(!text("a\n", 2));
    }

    #[test]
    fn account_parses_twelve_digits_and_rejects_invalid_values() {
        assert_eq!(account("000000000123"), Some(123));
        assert_eq!(account("00000000001"), None);
        assert_eq!(account("0000000000123"), None);
        assert_eq!(account("00000000012a"), None);
    }

    #[test]
    fn region_accepts_standard_name_and_rejects_invalid_names() {
        assert!(region("us-east-1"));
        assert!(!region("us-east"));
        assert!(!region("us--1"));
        assert!(!region("US-east-1"));
        assert!(region(&format!("{}-a-a", "a".repeat(60))));
        assert!(!region(&format!("{}-a-a", "a".repeat(61))));
    }

    #[test]
    fn environment_accepts_leading_underscore_and_rejects_invalid_names() {
        assert!(environment("_leading"));
        assert!(!environment("1leading"));
        assert!(!environment("bad-name"));
        assert!(!environment(""));
        assert!(environment(&"a".repeat(256)));
        assert!(!environment(&"a".repeat(257)));
    }

    #[test]
    fn selector_accepts_service_and_action_and_rejects_invalid_values() {
        assert!(selector("ec2"));
        assert!(selector("ec2:DescribeInstances"));
        assert!(!selector("ec2::DescribeInstances"));
        assert!(!selector(":DescribeInstances"));
        assert!(!selector("ec2:"));
        assert!(!selector("ec2 DescribeInstances"));
        assert!(selector(&"a".repeat(256)));
        assert!(!selector(&"a".repeat(257)));
    }
}
