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

pub(crate) fn target(index: usize, valid: bool, field: &'static str) -> Result<()> {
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
