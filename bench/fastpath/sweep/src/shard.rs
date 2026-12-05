//! Sharded pagination. A scope whose last sweep needed many pages is listed by several
//! chains at once, each over a disjoint part of its resources. The parts together list exactly
//! what one unfiltered chain would. How a scope splits depends on its operation
//! (`fastpath::shard::Shard`):
//!
//! - EC2 splits by resource-ID prefix, with a `Filter.N` per shard (`partition`). The filtered
//!   resource is the row: for DescribeInstances that is the reservation, which holds its
//!   instances, so the filter is on `reservation-id`. Filtering on instance IDs would return part
//!   of a reservation in each shard it spans.
//! - CloudWatch Logs and SSM split by one-character name lanes from their complete modeled
//!   alphabets (`fastpath::shard::name_leaves`). Logs takes one prefix per request. SSM takes
//!   up to fifty `BeginsWith` values per request, so its root lanes are packed into shards.

use crate::chain::ChainSpec;
use crate::pg::learned::Learned;
use fastpath::shard::{name_leaves, pack_begins_with, Leaf, Shard};
pub use fastpath::shard::{partition, MAX_SHARDS, MIN_SHARDS};
use std::sync::Arc;

/// Pages of the previous sweep at or above which a scope is sharded, by default.
pub const DEFAULT_SHARD_PAGES: u32 = 4;
/// Chains per EC2 scope, by default.
pub const DEFAULT_SHARDS: usize = 16;
/// Maximum complete name lanes per name-split scope, by default. A name scope falls back to an
/// unsharded request if its modeled alphabet does not fit in this budget.
pub const DEFAULT_NAME_SHARDS: usize = 1024;

/// One shard of a sharded scope: its position and the narrowing its requests carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    pub index: usize,
    pub narrow: Narrow,
}

/// How one shard narrows the requests of its chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Narrow {
    /// ec2Query: `Filter.N.Name` with these ID-pattern values (`<prefix>-*`).
    Filter {
        name: &'static str,
        values: Arc<[String]>,
    },
    /// awsJson: the request's `member` is this name prefix.
    Prefix {
        member: &'static str,
        prefix: String,
    },
    /// awsJson: `ParameterFilters` with `Name` `BeginsWith`, over these prefixes.
    Names { values: Arc<[String]> },
}

/// Adds the shard's narrowing to the request in `req` (after the operation's own members).
pub fn apply_narrow(
    meta: &fastpath::OpMeta,
    req: &mut fastpath::RequestParts,
    narrow: &Narrow,
) -> Result<(), fastpath::FilterError> {
    match narrow {
        Narrow::Filter { name, values } => fastpath::append_filter(meta, req, name, values),
        Narrow::Prefix { member, prefix } => {
            let mut fragment = Vec::with_capacity(prefix.len() + 2);
            fastpath::json_string(&mut fragment, prefix);
            fastpath::append_json_member(meta, req, member, &fragment)
        }
        Narrow::Names { values } => fastpath::append_json_member(
            meta,
            req,
            "ParameterFilters",
            &fastpath::begins_with_fragment(values),
        ),
    }
}

/// Which scopes are sharded, decided from the previous sweep of the account.
#[derive(Default)]
pub struct Plan {
    /// Sharding threshold and chains per EC2 scope. A threshold of zero turns sharding off.
    shard_pages: u32,
    shards: usize,
    /// Leaves per name-split scope, see [`DEFAULT_NAME_SHARDS`].
    name_shards: usize,
    /// Pages and name heads of each scope in the previous sweep.
    learned: Learned,
}

impl Plan {
    pub fn new(shard_pages: u32, shards: usize, name_shards: usize, learned: Learned) -> Self {
        Self {
            shard_pages,
            shards,
            name_shards,
            learned,
        }
    }

    /// The slices of a route, or `None` when the scope runs as one chain.
    pub fn slices(&self, entry: &fastpath::OpEntry, region: &str) -> Option<Vec<Slice>> {
        let shard = entry.meta.shard?;
        if self.shard_pages == 0 || self.shards == 0 {
            return None;
        }
        let service = crate::schedule::module_of(entry);
        let pages = self.learned.pages(&service, entry.meta.operation, region);
        if pages < u64::from(self.shard_pages) {
            return None;
        }
        match shard {
            Shard::Filter { name, prefix } => {
                let parts = partition(prefix, self.shards)?;
                Some(
                    parts
                        .into_iter()
                        .enumerate()
                        .map(|(index, values)| Slice {
                            index,
                            narrow: Narrow::Filter {
                                name,
                                values: values.into(),
                            },
                        })
                        .collect(),
                )
            }
            Shard::Prefix { member, chars, .. } => {
                let leaves = self.leaves(entry, &service, region, chars)?;
                Some(
                    leaves
                        .into_iter()
                        .enumerate()
                        .map(|(index, leaf)| Slice {
                            index,
                            narrow: Narrow::Prefix {
                                member,
                                prefix: leaf.prefix,
                            },
                        })
                        .collect(),
                )
            }
            Shard::BeginsWith { chars, .. } => {
                let leaves = self.leaves(entry, &service, region, chars)?;
                Some(
                    pack_begins_with(&leaves)
                        .into_iter()
                        .enumerate()
                        .map(|(index, values)| Slice {
                            index,
                            narrow: Narrow::Names {
                                values: values.into(),
                            },
                        })
                        .collect(),
                )
            }
        }
    }

    /// The name partition of a scope, from its previous rows. `None` without name heads: a
    /// partition of nothing would be one empty request per leaf.
    fn leaves(
        &self,
        entry: &fastpath::OpEntry,
        service: &str,
        region: &str,
        chars: &str,
    ) -> Option<Vec<Leaf>> {
        let heads = self.learned.heads(service, entry.meta.operation, region);
        if heads.is_empty() {
            return None;
        }
        name_leaves(chars, heads, self.name_shards)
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
        let plan = Plan::new(4, 16, DEFAULT_NAME_SHARDS, Learned::default());
        let entry = instances();
        assert!(plan.slices(entry, "us-east-1").is_none());
    }

    #[test]
    fn a_scope_at_the_threshold_is_sharded_with_one_slice_per_chain() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 4);
        let plan = Plan::new(4, 16, DEFAULT_NAME_SHARDS, learned);
        let slices = plan
            .slices(instances(), "eu-west-1")
            .expect("sharded at the threshold");
        assert_eq!(slices.len(), 16);
        assert!(slices.iter().all(|s| matches!(
            s.narrow,
            Narrow::Filter {
                name: "reservation-id",
                ..
            }
        )));
        assert_eq!(slices[15].index, 15);
        assert!(plan.slices(instances(), "us-east-1").is_none());
    }

    #[test]
    fn a_scope_that_shrinks_below_the_threshold_is_unsharded() {
        let mut learned = Learned::default();
        // This is the normalized estimate from a prior 16-way run whose slices were empty.
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 1);
        let plan = Plan::new(4, 16, DEFAULT_NAME_SHARDS, learned);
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
        let plan = Plan::new(4, 16, DEFAULT_NAME_SHARDS, learned);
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

    fn op(name: &str) -> &'static fastpath::OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == name)
            .expect("registered")
    }

    /// Names of a service the way the mock makes them: the head of each, counted.
    fn heads_of(names: &[String]) -> Vec<(String, u64)> {
        let mut map = std::collections::BTreeMap::new();
        for n in names {
            let head: String = n.chars().take(fastpath::shard::NAME_DEPTH).collect();
            *map.entry(head).or_insert(0u64) += 1;
        }
        map.into_iter().collect()
    }

    fn log_names() -> Vec<String> {
        (0..1200)
            .map(|i| format!("/aws/lambda/fn-{i:05}"))
            .chain((0..40).map(|i| format!("/ecs/app-{i}")))
            .collect()
    }

    #[test]
    fn log_groups_split_by_prefix_once_their_names_are_known() {
        let names = log_names();
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        let plan = Plan::new(4, 16, 256, learned);
        let slices = plan
            .slices(op("DescribeLogGroups"), "us-west-1")
            .expect("sharded");
        assert_eq!(slices.len(), fastpath::shard::LOG_NAME_CHARS.len());
        assert!(slices.len() <= 256, "budget: {}", slices.len());
        let prefixes: Vec<String> = slices
            .iter()
            .map(|s| match &s.narrow {
                Narrow::Prefix { member, prefix } => {
                    assert_eq!(*member, "logGroupNamePrefix");
                    prefix.clone()
                }
                other => panic!("{other:?}"),
            })
            .collect();
        // Every name matches exactly one shard's prefix.
        for n in &names {
            let hits = prefixes
                .iter()
                .filter(|p| n.starts_with(p.as_str()))
                .count();
            assert_eq!(hits, 1, "{n}");
        }
    }

    #[test]
    fn a_scope_without_known_names_is_not_split_by_name() {
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        let plan = Plan::new(4, 16, 256, learned);
        assert!(plan.slices(op("DescribeLogGroups"), "us-west-1").is_none());
    }

    #[test]
    fn parameters_pack_into_begins_with_shards_of_at_most_fifty_values() {
        let names: Vec<String> = (0..3000)
            .map(|i| format!("/app/prod/svc{}/key{i}", i % 37))
            .collect();
        let mut learned = Learned::default();
        learned.insert("ssm", "DescribeParameters", "eu-west-1", 60);
        learned.insert_heads("ssm", "DescribeParameters", "eu-west-1", heads_of(&names));
        let plan = Plan::new(4, 16, 256, learned);
        let slices = plan
            .slices(op("DescribeParameters"), "eu-west-1")
            .expect("sharded");
        let mut values = Vec::new();
        for slice in &slices {
            let Narrow::Names { values: v } = &slice.narrow else {
                panic!("{:?}", slice.narrow)
            };
            assert!(!v.is_empty() && v.len() <= fastpath::shard::MAX_BEGINS_WITH);
            values.extend(v.iter().cloned());
        }
        // Leaves are disjoint and cover every name exactly once.
        for n in &names {
            let hits = values.iter().filter(|p| n.starts_with(p.as_str())).count();
            assert_eq!(hits, 1, "{n}");
        }
    }

    #[test]
    fn a_name_shard_adds_its_prefix_or_filter_to_the_json_body() {
        let meta = op("DescribeLogGroups").meta;
        let mut req = fastpath::RequestParts {
            body: b"{\"limit\":50}".to_vec(),
            ..fastpath::RequestParts::default()
        };
        let prefix = Narrow::Prefix {
            member: "logGroupNamePrefix",
            prefix: "/aws/la".to_owned(),
        };
        apply_narrow(&meta, &mut req, &prefix).expect("json");
        assert_eq!(req.body, br#"{"limit":50,"logGroupNamePrefix":"/aws/la"}"#);

        let meta = op("DescribeParameters").meta;
        let mut req = fastpath::RequestParts {
            body: b"{}".to_vec(),
            ..fastpath::RequestParts::default()
        };
        let names = Narrow::Names {
            values: vec!["/app/".to_owned(), "tools-".to_owned()].into(),
        };
        apply_narrow(&meta, &mut req, &names).expect("json");
        assert_eq!(
            req.body,
            br#"{"ParameterFilters":[{"Key":"Name","Option":"BeginsWith","Values":["/app/","tools-"]}]}"#
        );
    }
}
