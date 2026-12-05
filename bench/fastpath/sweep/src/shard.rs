//! Sharded pagination. A scope whose last sweep needed many pages is listed by several
//! chains at once, each asking EC2 for a disjoint slice of the resource IDs through a
//! filter. The slices cover every ID, so the shards together list exactly what one
//! unfiltered chain would. The partition itself is `fastpath::shard::partition`.
//!
//! The filtered resource is the row. For DescribeInstances that is the reservation, which
//! holds its instances, so the filter is on `reservation-id`: filtering on instance IDs
//! would return part of a reservation in each shard it spans.

use crate::chain::ChainSpec;
use crate::pg::learned::Learned;
pub use fastpath::shard::{MAX_SHARDS, MIN_SHARDS, partition};
use std::sync::Arc;

/// Pages of the previous sweep at or above which a scope is sharded, by default.
pub const DEFAULT_SHARD_PAGES: u32 = 4;
/// Chains per sharded scope, by default.
pub const DEFAULT_SHARDS: usize = 16;

/// One shard of a sharded scope: its position and the filter it sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    pub index: usize,
    /// EC2 filter name, for example `instance-id`.
    pub filter: &'static str,
    pub values: Arc<[String]>,
}

/// Which scopes are sharded, decided from the pages of the previous sweep of the account.
#[derive(Default)]
pub struct Plan {
    /// Sharding threshold and chains per scope. A threshold of zero turns sharding off.
    shard_pages: u32,
    shards: usize,
    /// Pages of each scope in the previous sweep.
    learned: Learned,
}

impl Plan {
    pub fn new(shard_pages: u32, shards: usize, learned: Learned) -> Self {
        Self {
            shard_pages,
            shards,
            learned,
        }
    }

    /// The slices of a route, or `None` when the scope runs as one chain.
    pub fn slices(&self, entry: &fastpath::OpEntry, region: &str) -> Option<Vec<Slice>> {
        let (filter, prefix) = entry.meta.shard?;
        if self.shard_pages == 0 || self.shards == 0 {
            return None;
        }
        let service = crate::schedule::module_of(entry);
        let pages = self.learned.pages(&service, entry.meta.operation, region);
        if pages < u64::from(self.shard_pages) {
            return None;
        }
        let parts = partition(prefix, self.shards)?;
        Some(
            parts
                .into_iter()
                .enumerate()
                .map(|(index, values)| Slice {
                    index,
                    filter,
                    values: values.into(),
                })
                .collect(),
        )
    }

    /// Chain specs for one route: one per slice when sharded, otherwise one.
    pub fn specs(
        &self,
        entry: &'static fastpath::OpEntry,
        route: crate::endpoints::Route,
        record: bool,
    ) -> Vec<ChainSpec> {
        let slices = self.slices(entry, &route.region);
        let make = |shard: Option<Slice>| ChainSpec {
            entry,
            route: route.clone(),
            capture: crate::chain::Capture::Nothing,
            record,
            shard,
        };
        match slices {
            Some(slices) => slices.into_iter().map(|s| make(Some(s))).collect(),
            None => vec![make(None)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Filter matching for the patterns here, which end in one `*` (or have none).
    fn glob(pattern: &str, text: &str) -> bool {
        match pattern.strip_suffix('*') {
            Some(head) => text.starts_with(head),
            None => pattern == text,
        }
    }

    /// How many shards of `parts` an ID falls in.
    fn hits(parts: &[Vec<String>], id: &str) -> usize {
        parts
            .iter()
            .filter(|values| values.iter().any(|v| glob(v, id)))
            .count()
    }

    /// Deterministic hex IDs of both lengths after the prefix: 17 digits (new format,
    /// first digit 0 for most) and 8 digits (legacy).
    fn sample_ids(prefix: &str, seed: u64, n: usize) -> Vec<String> {
        let mut state = seed;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize
        };
        let hex = b"0123456789abcdef";
        (0..n)
            .map(|i| {
                let len = if i % 4 == 0 { 8 } else { 17 };
                let mut id = format!("{prefix}-");
                for pos in 0..len {
                    // New-format IDs start with 0; legacy ones with 1 to f, as AWS issues them.
                    let digit = if pos == 0 && len == 17 {
                        0
                    } else if pos == 0 {
                        1 + next() % 15
                    } else {
                        next() % 16
                    };
                    id.push(char::from(hex[digit]));
                }
                id
            })
            .collect()
    }

    #[test]
    fn every_id_falls_in_exactly_one_shard_for_every_count() {
        for count in MIN_SHARDS..=MAX_SHARDS {
            let parts = partition("i", count).expect("valid count");
            assert_eq!(parts.len(), count);
            for id in sample_ids("i", count as u64, 3000) {
                assert_eq!(hits(&parts, &id), 1, "{id} with {count} shards");
            }
        }
    }

    #[test]
    fn every_hex_digit_after_the_prefix_is_covered_once() {
        let parts = partition("vol", 16).expect("valid count");
        // Every ID has at least one character after its first digit, so the tails start with one.
        for digit in "0123456789abcdef".chars() {
            for tail in ["0", "a", "00000000000000000", "fffffffff"] {
                let id = format!("vol-{digit}{tail}");
                assert_eq!(hits(&parts, &id), 1, "{id}");
            }
        }
        // Not hex, or not the prefix: no shard.
        assert_eq!(hits(&parts, "vol-g00"), 0);
        assert_eq!(hits(&parts, "snap-0a"), 0);
    }

    #[test]
    fn sixteen_chains_are_fifteen_digit_groups_and_the_legacy_shard() {
        let parts = partition("i", 16).expect("valid count");
        assert_eq!(parts[15].len(), 15, "legacy shard lists 1 to f");
        assert_eq!(parts[15][0], "i-1*");
        assert_eq!(parts[15][14], "i-f*");
        let digits: usize = parts[..15].iter().map(Vec::len).sum();
        assert_eq!(digits, 16, "every digit 0 to f belongs to a group");
        assert_eq!(parts[0], vec!["i-00*".to_owned(), "i-01*".to_owned()]);
    }

    #[test]
    fn counts_outside_the_range_are_refused() {
        assert!(partition("i", 1).is_none());
        assert!(partition("i", 17).is_none());
        assert!(partition("i", 0).is_none());
    }

    #[test]
    fn a_small_scope_is_not_sharded() {
        let plan = Plan::new(4, 16, Learned::default());
        let entry = instances();
        assert!(plan.slices(entry, "us-east-1").is_none());
    }

    #[test]
    fn a_scope_at_the_threshold_is_sharded_with_one_slice_per_chain() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 4);
        let plan = Plan::new(4, 16, learned);
        let slices = plan
            .slices(instances(), "eu-west-1")
            .expect("sharded at the threshold");
        assert_eq!(slices.len(), 16);
        assert!(slices.iter().all(|s| s.filter == "reservation-id"));
        assert_eq!(slices[15].index, 15);
        assert!(plan.slices(instances(), "us-east-1").is_none());
    }

    #[test]
    fn a_scope_that_shrinks_below_the_threshold_is_unsharded() {
        let mut learned = Learned::default();
        // This is the normalized estimate from a prior 16-way run whose slices were empty.
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 1);
        let plan = Plan::new(4, 16, learned);
        assert!(plan.slices(instances(), "eu-west-1").is_none());
        assert_eq!(
            plan.specs(
                instances(),
                crate::endpoints::Route {
                    region: "eu-west-1".to_owned(),
                    host: "ec2.eu-west-1.amazonaws.com".to_owned(),
                    signing_region: "eu-west-1".to_owned(),
                },
                true
            )
            .len(),
            1
        );
    }

    #[test]
    fn operations_without_a_shard_spec_are_never_split() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeRegions", "us-east-1", 99);
        let plan = Plan::new(4, 16, learned);
        let entry = fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == "DescribeRegions")
            .expect("registered");
        assert!(plan.slices(entry, "us-east-1").is_none());
    }

    fn instances() -> &'static fastpath::OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == "DescribeInstances")
            .expect("registered")
    }
}
