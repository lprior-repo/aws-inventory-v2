//! Sharded pagination. A scope whose last sweep needed many pages is listed by several
//! chains at once, each over a disjoint part of its resources. The parts together list exactly
//! what one unfiltered chain would. How a scope splits depends on its operation
//! (`fastpath::shard::Shard`):
//!
//! - EC2 splits by resource-ID prefix, with a `Filter.N` per shard (`partition`). The filtered
//!   resource is the row: for DescribeInstances that is the reservation, which holds its
//!   instances, so the filter is on `reservation-id`. Filtering on instance IDs would return part
//!   of a reservation in each shard it spans.
//! - CloudWatch Logs and SSM split by name prefixes from their complete modeled alphabets
//!   (`fastpath::shard::name_leaves`). A prefix whose previous rows were heavy is expanded one
//!   character further, within a budget. Each expanded prefix also gets an exact-name shard, so
//!   a name equal to it is still listed. Logs takes one prefix per request. SSM takes up to fifty
//!   `BeginsWith` values per request, so its leaves are packed into shards.

use crate::chain::ChainSpec;
use crate::pg::learned::Learned;
use fastpath::shard::{
    Leaf, MAX_BEGINS_WITH, Shard, expanded_prefixes, name_leaves, pack_begins_with,
};
pub use fastpath::shard::{MAX_SHARDS, MIN_SHARDS, partition};
use std::sync::Arc;

/// Pages of the previous sweep at or above which a scope is sharded, by default.
pub const DEFAULT_SHARD_PAGES: u32 = 4;
/// Chains per EC2 scope, by default.
pub const DEFAULT_SHARDS: usize = 16;
/// Maximum experimental name fan-out. Without `--adaptive-name-shards`, scopes remain on their
/// deterministic root lanes regardless of this budget.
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
    /// awsJson: the exact name `prefix` of an expanded prefix, requested with `limit` 1.
    /// `column` is the name column; pagination continues after empty pages until the exact row,
    /// a greater sorted name, or an exhausted token chain proves the result.
    Exact {
        member: &'static str,
        column: &'static str,
        prefix: String,
    },
    /// awsJson: `ParameterFilters` with `Name` `Equals`, over up to fifty exact names.
    Equals { values: Arc<[String]> },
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
        Narrow::Exact { member, prefix, .. } => {
            // Keep an existing continuation token: an empty page is not proof that an exact
            // name is absent. The request body already contains the current token, if any.
            if !replace_json_value(&mut req.body, "limit", b"1") {
                fastpath::append_json_member(meta, req, "limit", b"1")?;
            }
            let mut name = Vec::with_capacity(prefix.len() + 2);
            fastpath::json_string(&mut name, prefix);
            fastpath::append_json_member(meta, req, member, &name)
        }
        Narrow::Equals { values } => fastpath::append_json_member(
            meta,
            req,
            "ParameterFilters",
            &fastpath::name_filter_fragment("Equals", values),
        ),
    }
}

/// Replaces an existing scalar JSON member without disturbing the other request members (notably
/// a continuation token). Returns false when the member is absent.
fn replace_json_value(body: &mut Vec<u8>, key: &str, value: &[u8]) -> bool {
    let mut needle = Vec::with_capacity(key.len() + 4);
    needle.push(b'"');
    needle.extend_from_slice(key.as_bytes());
    needle.push(b'"');
    needle.push(b':');
    let Some(at) = body.windows(needle.len()).position(|w| w == needle) else {
        return false;
    };
    let start = at + needle.len();
    let end = body[start..]
        .iter()
        .position(|&b| matches!(b, b',' | b'}'))
        .map_or(body.len(), |n| start + n);
    body.splice(start..end, value.iter().copied());
    true
}

/// Numbers the narrowings of one scope as its slices, in order.
fn number(narrows: Vec<Narrow>) -> Vec<Slice> {
    narrows
        .into_iter()
        .enumerate()
        .map(|(index, narrow)| Slice { index, narrow })
        .collect()
}

/// Which scopes are sharded, decided from the previous sweep of the account.
#[derive(Default)]
pub struct Plan {
    /// Sharding threshold and chains per EC2 scope. A threshold of zero turns sharding off.
    shard_pages: u32,
    shards: usize,
    /// Leaves per name-split scope, see [`DEFAULT_NAME_SHARDS`].
    name_shards: usize,
    adaptive_name_shards: bool,
    /// Pages and name heads of each scope in the previous sweep.
    learned: Learned,
}

impl Plan {
    pub fn new(shard_pages: u32, shards: usize, name_shards: usize, learned: Learned) -> Self {
        Self::new_with_adaptive(shard_pages, shards, name_shards, false, learned)
    }

    pub fn new_with_adaptive(
        shard_pages: u32,
        shards: usize,
        name_shards: usize,
        adaptive_name_shards: bool,
        learned: Learned,
    ) -> Self {
        Self {
            shard_pages,
            shards,
            name_shards,
            adaptive_name_shards,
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
            Shard::Prefix {
                member,
                column,
                chars,
            } => {
                let leaves = self.leaves(entry, &service, region, chars)?;
                // Every leaf, then one exact-name shard per expanded prefix.
                let exact = expanded_prefixes(&leaves);
                let mut narrows: Vec<Narrow> = leaves
                    .into_iter()
                    .map(|leaf| Narrow::Prefix {
                        member,
                        prefix: leaf.prefix,
                    })
                    .collect();
                narrows.extend(exact.into_iter().map(|prefix| Narrow::Exact {
                    member,
                    column,
                    prefix,
                }));
                Some(number(narrows))
            }
            Shard::BeginsWith { chars, .. } => {
                let leaves = self.leaves(entry, &service, region, chars)?;
                let mut narrows: Vec<Narrow> = pack_begins_with(&leaves)
                    .into_iter()
                    .map(|values| Narrow::Names {
                        values: values.into(),
                    })
                    .collect();
                let exact = expanded_prefixes(&leaves);
                narrows.extend(exact.chunks(MAX_BEGINS_WITH).map(|values| Narrow::Equals {
                    values: values.to_vec().into(),
                }));
                Some(number(narrows))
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
        // A prefix holding more than two pages of names is split further.
        let page = entry.meta.max_page_size.unwrap_or(100).max(1) as u64;
        let heavy = if self.adaptive_name_shards {
            page.saturating_mul(2)
        } else {
            u64::MAX
        };
        name_leaves(chars, heads, self.name_shards, heavy)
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
        let plan = Plan::new_with_adaptive(4, 16, 256, true, learned);
        let slices = plan
            .slices(op("DescribeLogGroups"), "us-west-1")
            .expect("sharded");
        // The hot `/aws/lambda/` family is expanded below the root, so there are more shards
        // than root lanes (the root-only behavior this test used to check), within the budget.
        assert!(slices.len() > fastpath::shard::LOG_NAME_CHARS.len());
        assert!(slices.len() <= 256, "budget: {}", slices.len());
        let prefixes: Vec<String> = slices
            .iter()
            .filter_map(|s| match &s.narrow {
                Narrow::Prefix { member, prefix } => {
                    assert_eq!(*member, "logGroupNamePrefix");
                    Some(prefix.clone())
                }
                Narrow::Exact { .. } => None,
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
    fn name_scopes_use_root_lanes_without_adaptive_opt_in() {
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
            .expect("root lanes");
        assert!(
            slices
                .iter()
                .all(|s| matches!(&s.narrow, Narrow::Prefix { .. }))
        );
        assert_eq!(slices.len(), fastpath::shard::LOG_NAME_CHARS.len());
    }

    #[test]
    fn a_scope_without_known_names_is_not_split_by_name() {
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        let plan = Plan::new(4, 16, 256, learned);
        assert!(plan.slices(op("DescribeLogGroups"), "us-west-1").is_none());
    }

    /// Whether a shard's request lists `name`, as the service matches it: a prefix or a
    /// `BeginsWith` value selects names under it, an `Equals` value selects that name alone, and
    /// an exact-name shard keeps only the row whose name is its prefix.
    fn serves(narrow: &Narrow, name: &str) -> bool {
        match narrow {
            Narrow::Prefix { prefix, .. } => name.starts_with(prefix.as_str()),
            Narrow::Names { values } => values.iter().any(|v| name.starts_with(v.as_str())),
            Narrow::Exact { prefix, .. } => name == prefix,
            Narrow::Equals { values } => values.iter().any(|v| name == v),
            Narrow::Filter { .. } => false,
        }
    }

    /// Tiny deterministic generator for the shard tests.
    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state >> 33
    }

    /// Names that stress a split: a heavy family, random names over the charset, and names that
    /// are prefixes of each other or share a long prefix.
    fn sample_names(charset: &str, heavy: impl Fn(usize) -> String, seed: u64) -> Vec<String> {
        let chars: Vec<char> = charset.chars().collect();
        let mut state = seed;
        let mut names: Vec<String> = (0..1500).map(heavy).collect();
        for _ in 0..300 {
            let len = 1 + lcg(&mut state) as usize % 12;
            names.push(
                (0..len)
                    .map(|_| chars[lcg(&mut state) as usize % chars.len()])
                    .collect(),
            );
        }
        let shared: String = chars.iter().cycle().take(24).collect();
        for i in 0..40 {
            names.push(format!("{shared}{}", &charset[i % charset.len()..][..1]));
        }
        names.push(shared);
        names
    }

    /// Every name in `names` (and every probe that stresses the split) is listed by exactly one
    /// slice of the plan's scope: no exceptions, and no name is missed or listed twice.
    fn assert_listed_once(
        plan: &Plan,
        entry: &'static fastpath::OpEntry,
        region: &str,
        names: &[String],
    ) {
        let slices = plan.slices(entry, region).expect("sharded");
        // The leaves the plan split the names into, from its prefix and BeginsWith values.
        let leaves: Vec<Leaf> = slices
            .iter()
            .flat_map(|s| match &s.narrow {
                Narrow::Prefix { prefix, .. } => vec![prefix.clone()],
                Narrow::Names { values } => values.to_vec(),
                _ => Vec::new(),
            })
            .map(|prefix| Leaf { prefix, count: 0 })
            .collect();
        // Probes: the names, and a name equal to each expanded prefix (which no leaf selects).
        let mut probes: Vec<String> = names.to_vec();
        for expanded in expanded_prefixes(&leaves) {
            probes.push(format!("{expanded}{expanded}"));
            probes.push(expanded);
        }
        for name in &probes {
            let hits = slices.iter().filter(|s| serves(&s.narrow, name)).count();
            assert_eq!(hits, 1, "{name:?} is listed {hits} times");
        }
    }

    #[test]
    fn log_groups_list_every_name_once_including_names_equal_to_an_expanded_prefix() {
        for seed in 0..6_u64 {
            let names = sample_names(
                fastpath::shard::LOG_NAME_CHARS,
                |i| format!("/aws/lambda/fn-{}-{i}", seed),
                seed + 1,
            );
            let mut learned = Learned::default();
            learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
            learned.insert_heads(
                "cloudwatch_logs",
                "DescribeLogGroups",
                "us-west-1",
                heads_of(&names),
            );
            let plan = Plan::new_with_adaptive(4, 16, 256, true, learned);
            assert_listed_once(&plan, op("DescribeLogGroups"), "us-west-1", &names);
        }
    }

    #[test]
    fn parameters_list_every_name_once_including_names_equal_to_an_expanded_prefix() {
        for seed in 0..6_u64 {
            let names = sample_names(
                fastpath::shard::PARAMETER_NAME_CHARS,
                |i| format!("/app/prod/svc{}/key{i}", seed % 3),
                seed + 7,
            );
            let mut learned = Learned::default();
            learned.insert("ssm", "DescribeParameters", "eu-west-1", 60);
            learned.insert_heads("ssm", "DescribeParameters", "eu-west-1", heads_of(&names));
            let plan = Plan::new_with_adaptive(4, 16, 256, true, learned);
            let slices = plan
                .slices(op("DescribeParameters"), "eu-west-1")
                .expect("sharded");
            for slice in &slices {
                if let Narrow::Names { values } | Narrow::Equals { values } = &slice.narrow {
                    assert!(!values.is_empty() && values.len() <= fastpath::shard::MAX_BEGINS_WITH);
                }
            }
            assert_listed_once(&plan, op("DescribeParameters"), "eu-west-1", &names);
        }
    }

    #[test]
    fn an_exact_name_request_is_one_row_with_limit_one_and_no_token() {
        let meta = op("DescribeLogGroups").meta;
        let mut req = fastpath::RequestParts {
            body: b"{\"limit\":50}".to_vec(),
            ..fastpath::RequestParts::default()
        };
        let exact = Narrow::Exact {
            member: "logGroupNamePrefix",
            column: "log_group_name",
            prefix: "/aws/lambda/".to_owned(),
        };
        apply_narrow(&meta, &mut req, &exact).expect("json");
        assert_eq!(
            req.body,
            br#"{"limit":1,"logGroupNamePrefix":"/aws/lambda/"}"#
        );
    }

    #[test]
    fn an_exact_name_request_preserves_a_continuation_token() {
        let meta = op("DescribeLogGroups").meta;
        let mut req = fastpath::RequestParts {
            body: br#"{"nextToken":"more"}"#.to_vec(),
            ..fastpath::RequestParts::default()
        };
        let exact = Narrow::Exact {
            member: "logGroupNamePrefix",
            column: "log_group_name",
            prefix: "/aws/lambda/".to_owned(),
        };
        apply_narrow(&meta, &mut req, &exact).expect("json");
        assert_eq!(
            req.body,
            br#"{"nextToken":"more","limit":1,"logGroupNamePrefix":"/aws/lambda/"}"#
        );
    }

    #[test]
    fn an_equals_shard_is_one_parameter_filter() {
        let meta = op("DescribeParameters").meta;
        let mut req = fastpath::RequestParts {
            body: b"{}".to_vec(),
            ..fastpath::RequestParts::default()
        };
        let equals = Narrow::Equals {
            values: vec!["/app/".to_owned()].into(),
        };
        apply_narrow(&meta, &mut req, &equals).expect("json");
        assert_eq!(
            req.body,
            br#"{"ParameterFilters":[{"Key":"Name","Option":"Equals","Values":["/app/"]}]}"#
        );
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
