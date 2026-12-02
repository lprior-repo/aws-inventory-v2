#![forbid(unsafe_code)]
#![deny(unused_must_use)]
pub const DEFAULT_MAX_PAGES: u32 = 100_000;

pub mod catalog;
pub mod iam_trust;
pub mod inventory;
pub mod record;
