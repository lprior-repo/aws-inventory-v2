use std::time::Duration;

use inventory_core::inventory::{AccountId, Kind, Region, ResourceKey};
use inventory_core::record::ContentHash;

use super::NativeReadError;
use crate::model::TagFilter;

#[derive(Clone, Copy, Debug)]
pub struct NativeReadOptions {
    pub max_connections: u32,
    pub acquire_timeout: Duration,
    pub statement_timeout: Duration,
    pub max_snapshot_age: Duration,
}

impl Default for NativeReadOptions {
    fn default() -> Self {
        Self {
            max_connections: 4,
            acquire_timeout: Duration::from_secs(5),
            statement_timeout: Duration::from_secs(30),
            max_snapshot_age: Duration::from_secs(300),
        }
    }
}

impl NativeReadOptions {
    pub fn validate(self) -> Result<Self, NativeReadError> {
        if !crate::pg::valid_pool_options(self.max_connections, self.acquire_timeout)
            || !duration(self.statement_timeout, 300)
            || !duration(self.max_snapshot_age, 3_600)
        {
            return Err(NativeReadError::Options);
        }
        Ok(self)
    }
}

fn duration(value: Duration, seconds: u64) -> bool {
    value >= Duration::from_millis(1) && value <= Duration::from_secs(seconds)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativePageBudget {
    pub max_rows: u16,
    pub max_bytes: usize,
}

impl Default for NativePageBudget {
    fn default() -> Self {
        Self {
            max_rows: 256,
            max_bytes: 1_048_576,
        }
    }
}

impl NativePageBudget {
    pub fn validate(self) -> Result<Self, NativeReadError> {
        if !(1..=1_000).contains(&self.max_rows) || !(1_024..=16_777_216).contains(&self.max_bytes)
        {
            return Err(NativeReadError::PageBudget);
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeFilter {
    pub account: Option<AccountId>,
    pub region: Option<Region>,
    pub kind: Option<Kind>,
    pub text: Option<String>,
    pub tag: Option<TagFilter>,
    pub changed_since_ms: Option<i64>,
    pub changed_before_ms: Option<i64>,
}

impl NativeFilter {
    pub fn validate(&self) -> Result<(), NativeReadError> {
        if self
            .text
            .as_ref()
            .is_some_and(|text| !bounded_text(text, 256))
            || self.tag.as_ref().is_some_and(|tag| {
                tag.key.is_empty()
                    || !bounded_text(&tag.key, 512)
                    || tag
                        .value
                        .as_ref()
                        .is_some_and(|value| !bounded_text(value, 1_024))
            })
            || self.changed_since_ms.is_some_and(|value| value < 0)
            || self.changed_before_ms.is_some_and(|value| value < 0)
            || matches!((self.changed_since_ms, self.changed_before_ms), (Some(first), Some(last)) if first >= last)
        {
            return Err(NativeReadError::Filter);
        }
        Ok(())
    }

    #[must_use]
    pub fn permits_key(&self, key: &ResourceKey) -> bool {
        self.account
            .as_ref()
            .is_none_or(|value| value == &key.account)
            && self
                .region
                .as_ref()
                .is_none_or(|value| value == &key.region)
            && self.kind.as_ref().is_none_or(|value| value == &key.kind)
    }
}

fn bounded_text(value: &str, limit: usize) -> bool {
    value.len() <= limit && !value.contains('\0')
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeHeader {
    pub key: ResourceKey,
    pub name: Option<String>,
    pub content_hash: ContentHash,
    pub first_seen_ms: i64,
    pub last_changed_ms: i64,
}

impl NativeHeader {
    pub fn retained_bytes(&self) -> usize {
        self.key
            .account
            .as_str()
            .len()
            .saturating_add(self.key.region.as_str().len())
            .saturating_add(self.key.kind.as_str().len())
            .saturating_add(self.key.id.as_str().len())
            .saturating_add(self.name.as_ref().map_or(0, String::len))
            .saturating_add(96)
    }
}

#[derive(Clone, Debug)]
pub struct NativeHeaderPage {
    pub rows: Vec<NativeHeader>,
    pub next: Option<ResourceKey>,
    pub retained_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeReadContract {
    pub endpoint_host: String,
    pub endpoint_port: u16,
    pub catalog_digest: [u8; 32],
    pub database_name: String,
    pub database_oid: u32,
    pub collation: String,
    pub collation_version: Option<String>,
    pub collation_provider: String,
    pub locale: Option<String>,
    pub actual_collation_version: Option<String>,
}

#[cfg(test)]
mod invariant_tests;
