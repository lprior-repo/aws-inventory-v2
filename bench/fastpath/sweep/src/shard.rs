//! Sharded pagination. A scope whose last sweep needed many pages is listed by several
//! chains at once, each over a disjoint part of its resources. The parts together list exactly
//! what one unfiltered chain would. How a scope splits depends on its operation
//! (`fastpath::shard::Shard`):
//!
//! - EC2 splits by resource-ID prefix, with a `Filter.N` per shard (`partition`). The filtered
//!   resource is the row: for DescribeInstances that is the reservation, which holds its
//!   instances, so the filter is on `reservation-id`. Filtering on instance IDs would return part
//!   of a reservation in each shard it spans.
//! - CloudWatch Logs and SSM run whole unless `--adaptive-name-shards` is set. With it they
//!   start from their modeled root lanes (`fastpath::shard::name_leaves`) and expand heavy
//!   prefixes. Each expanded prefix gets an exact-name shard so a name equal to that prefix
//!   is still listed. Logs takes one prefix per request; SSM packs up to fifty `BeginsWith`
//!   values into a request.
//! - Every name shard checks its rows by bytes, and the scope checks for duplicates (see
//!   [`crate::verify`]). A violated assumption fails the shard, so the scope keeps its rows.
//!
//! Budget: a name-split scope takes at most `--name-shards` requests, counting its leaves and its
//! exact-name shards. SSM's `Equals` chunks and packed `BeginsWith` requests never add more than
//! that, since each chunk and each pack holds at least one leaf or exact name.
//!
//! Reconciliation: every `--shard-reconcile-every` sweeps of an account, its name-split scopes run
//! as one unsharded chain. A name the shard plan cannot reach is then listed at least that often.

use crate::chain::ChainSpec;
use crate::pg::learned::Learned;
use crate::verify::{Matcher, ScopeNames, VerifierBudget, Verify};
use fastpath::shard::{
    Leaf, MAX_BEGINS_WITH, Shard, expanded_prefixes, name_leaves, pack_begins_with,
};
pub use fastpath::shard::{MAX_SHARDS, MIN_SHARDS, partition};
use std::sync::Arc;

/// Pages of the previous sweep at or above which a scope is sharded, by default.
pub const DEFAULT_SHARD_PAGES: u32 = 4;
/// Chains per EC2 scope, by default.
pub const DEFAULT_SHARDS: usize = 16;
/// Requests per name-split scope, by default: its leaves plus its exact-name shards. A name scope
/// runs whole without `--adaptive-name-shards` or if its modeled alphabet exceeds this budget.
pub const DEFAULT_NAME_SHARDS: usize = 1024;
/// Every this many sweeps of an account, its name-split scopes run unsharded, by default.
pub const DEFAULT_RECONCILE_EVERY: u32 = 10;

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

/// How one scope runs in this sweep.
#[derive(Debug, PartialEq, Eq)]
pub enum Split {
    /// One unsharded chain.
    Whole,
    /// One unsharded chain in a reconcile sweep, where the scope would otherwise be sharded.
    Reconcile,
    /// One chain per slice.
    Slices(Vec<Slice>),
}

/// Which scopes are sharded, decided from the previous sweep of the account.
#[derive(Default)]
pub struct Plan {
    verifier_budget: Option<Arc<VerifierBudget>>,
    /// Sharding threshold and chains per EC2 scope. A threshold of zero turns sharding off.
    shard_pages: u32,
    shards: usize,
    /// Requests per name-split scope, see [`DEFAULT_NAME_SHARDS`].
    name_shards: usize,
    /// Every this many sweeps of the account reconciles. Zero never does.
    reconcile_every: u32,
    /// Whether name scopes split and expand heavy prefixes (`--adaptive-name-shards`, default off).
    adaptive_name_shards: bool,
    /// Pages and name heads of each scope in the previous sweep, and the account's sweep count.
    learned: Learned,
}

impl Plan {
    pub fn new_with_adaptive(
        shard_pages: u32,
        shards: usize,
        name_shards: usize,
        reconcile_every: u32,
        adaptive_name_shards: bool,
        learned: Learned,
    ) -> Self {
        Self {
            verifier_budget: None,
            shard_pages,
            shards,
            name_shards,
            reconcile_every,
            adaptive_name_shards,
            learned,
        }
    }

    pub fn with_verifier_budget(mut self, budget: Option<Arc<VerifierBudget>>) -> Self {
        self.verifier_budget = budget;
        self
    }

    /// Whether this sweep reconciles: it is every `reconcile_every`th sweep of the account,
    /// counting the sweeps before it.
    pub fn reconciles(&self) -> bool {
        self.reconcile_every > 0
            && (self.learned.sweeps() + 1) % u64::from(self.reconcile_every) == 0
    }

    fn reconciles_scope(&self, service: &str, operation: &str, region: &str) -> bool {
        self.reconcile_every > 0
            && (self.learned.observations(service, operation, region) + 1)
                % u64::from(self.reconcile_every)
                == 0
    }

    /// How the scope of `entry` in `region` runs.
    pub fn split(&self, entry: &fastpath::OpEntry, region: &str) -> Split {
        let Some(shard) = entry.meta.shard else {
            return Split::Whole;
        };
        if self.shard_pages == 0 || self.shards == 0 {
            return Split::Whole;
        }
        // Root lanes add requests against the quota, and filtered SSM listings still scan all
        // names before filtering. Leave both name listings whole by default.
        if !self.adaptive_name_shards
            && matches!(shard, Shard::Prefix { .. } | Shard::BeginsWith { .. })
        {
            return Split::Whole;
        }
        let service = crate::schedule::module_of(entry);
        // A scope the rate limit hit last time is listed whole: splits add requests to a limit
        // the scope already exceeds.
        if self
            .learned
            .throttled(&service, entry.meta.operation, region)
        {
            return Split::Whole;
        }
        let pages = self.learned.pages(&service, entry.meta.operation, region);
        if pages < u64::from(self.shard_pages) {
            return Split::Whole;
        }
        match shard {
            Shard::Filter { name, prefix } => {
                let Some(parts) = partition(prefix, self.shards) else {
                    return Split::Whole;
                };
                Split::Slices(number(
                    parts
                        .into_iter()
                        .map(|values| Narrow::Filter {
                            name,
                            values: values.into(),
                        })
                        .collect(),
                ))
            }
            Shard::Prefix {
                member,
                column,
                chars,
            } => {
                let Some(leaves) = self.leaves(entry, &service, region, chars) else {
                    return Split::Whole;
                };
                if self.reconciles_scope(&service, entry.meta.operation, region) {
                    return Split::Reconcile;
                }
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
                Split::Slices(number(narrows))
            }
            Shard::BeginsWith { chars, .. } => {
                let Some(leaves) = self.leaves(entry, &service, region, chars) else {
                    return Split::Whole;
                };
                if self.reconciles_scope(&service, entry.meta.operation, region) {
                    return Split::Reconcile;
                }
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
                Split::Slices(number(narrows))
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
        name_leaves(chars, heads, self.name_shards, page.saturating_mul(2))
    }

    /// Chain specs for one route: one per slice when sliced, otherwise one.
    pub fn specs(
        &self,
        entry: &'static fastpath::OpEntry,
        route: crate::endpoints::Route,
        record: bool,
    ) -> Vec<ChainSpec> {
        let make = |shard: Option<Slice>, reconcile: bool, verify: Option<Verify>| ChainSpec {
            entry,
            route: route.clone(),
            capture: crate::chain::Capture::Nothing,
            record,
            shard,
            reconcile,
            verify,
        };
        match self.split(entry, &route.region) {
            Split::Whole => vec![make(None, false, None)],
            Split::Reconcile => vec![make(None, true, None)],
            Split::Slices(slices) => {
                // The slices of one scope share its names, so a name listed twice is caught.
                let scope = Arc::new(ScopeNames::new(self.verifier_budget.clone()));
                slices
                    .into_iter()
                    .map(|slice| {
                        let verify = verify_of(entry, &slice.narrow, scope.clone());
                        make(Some(slice), false, verify)
                    })
                    .collect()
            }
        }
    }
}

/// The name check of one slice: the name column, and what its rows must match by bytes. `None`
/// for an EC2 filter, which lists by ID and is not checked by name.
fn verify_of(entry: &fastpath::OpEntry, narrow: &Narrow, scope: Arc<ScopeNames>) -> Option<Verify> {
    let (matcher, ordered) = match narrow {
        Narrow::Prefix { prefix, .. } => (Matcher::Prefix(prefix.as_bytes().to_vec()), true),
        Narrow::Exact { prefix, .. } => (Matcher::Exact(prefix.as_bytes().to_vec()), true),
        Narrow::Names { values } => (Matcher::BeginsWith(values.clone()), false),
        Narrow::Equals { values } => (Matcher::Equals(values.clone()), false),
        Narrow::Filter { .. } => return None,
    };
    let column = match entry.meta.shard? {
        Shard::Prefix { column, .. } | Shard::BeginsWith { column, .. } => column,
        Shard::Filter { .. } => return None,
    };
    // A name column the table lacks makes every page fail as malformed, never pass unchecked.
    let field = entry
        .columns
        .iter()
        .position(|(name, _)| *name == column)
        .unwrap_or(usize::MAX);
    Some(Verify::new(field, matcher, ordered, scope))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slices of `entry` in `region` under `plan`, or `None` when the scope runs whole or as
    /// one reconcile chain.
    fn slices_of(plan: &Plan, entry: &fastpath::OpEntry, region: &str) -> Option<Vec<Slice>> {
        match plan.split(entry, region) {
            Split::Slices(slices) => Some(slices),
            Split::Whole | Split::Reconcile => None,
        }
    }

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
        let plan =
            Plan::new_with_adaptive(4, 16, DEFAULT_NAME_SHARDS, 0, false, Learned::default());
        let entry = instances();
        assert!(slices_of(&plan, entry, "us-east-1").is_none());
    }

    #[test]
    fn a_scope_at_the_threshold_is_sharded_with_one_slice_per_chain() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 4);
        let plan = Plan::new_with_adaptive(4, 16, DEFAULT_NAME_SHARDS, 0, false, learned);
        let slices = slices_of(&plan, instances(), "eu-west-1").expect("sharded at the threshold");
        assert_eq!(slices.len(), 16);
        assert!(slices.iter().all(|s| matches!(
            s.narrow,
            Narrow::Filter {
                name: "reservation-id",
                ..
            }
        )));
        assert_eq!(slices[15].index, 15);
        assert!(slices_of(&plan, instances(), "us-east-1").is_none());
    }

    #[test]
    fn a_scope_that_shrinks_below_the_threshold_is_unsharded() {
        let mut learned = Learned::default();
        // This is the normalized estimate from a prior 16-way run whose slices were empty.
        learned.insert("ec2", "DescribeInstances", "eu-west-1", 1);
        let plan = Plan::new_with_adaptive(4, 16, DEFAULT_NAME_SHARDS, 0, false, learned);
        assert!(slices_of(&plan, instances(), "eu-west-1").is_none());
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
    fn route_tables_split_by_route_table_id_at_the_threshold() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeRouteTables", "eu-west-1", 4);
        learned.insert("ec2", "DescribeRouteTables", "us-east-1", 3);
        let plan = Plan::new_with_adaptive(4, 16, DEFAULT_NAME_SHARDS, 0, false, learned);
        let entry = op("DescribeRouteTables");
        let slices = slices_of(&plan, entry, "eu-west-1").expect("sharded at threshold");
        assert_eq!(slices.len(), 16);
        assert!(slices.iter().all(|s| matches!(
            s.narrow,
            Narrow::Filter {
                name: "route-table-id",
                ..
            }
        )));
        assert_eq!(plan.split(entry, "us-east-1"), Split::Whole);
    }

    #[test]
    fn operations_without_a_shard_spec_are_never_split() {
        let mut learned = Learned::default();
        learned.insert("ec2", "DescribeRegions", "us-east-1", 99);
        let plan = Plan::new_with_adaptive(4, 16, DEFAULT_NAME_SHARDS, 0, false, learned);
        let entry = fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == "DescribeRegions")
            .expect("registered");
        assert!(slices_of(&plan, entry, "us-east-1").is_none());
    }

    fn route(region: &str) -> crate::endpoints::Route {
        crate::endpoints::Route {
            region: region.to_owned(),
            host: format!("logs.{region}.amazonaws.com"),
            signing_region: region.to_owned(),
        }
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
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
        let slices = slices_of(&plan, op("DescribeLogGroups"), "us-west-1").expect("sharded");
        // The hot `/aws/lambda/` family is expanded below the root, so there are more shards
        // than root leaves (the root-only behavior this test used to check), within the budget.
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
    fn a_throttled_scope_plans_whole_whatever_its_pages() {
        let names = log_names();
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        learned.insert_throttled("cloudwatch_logs", "DescribeLogGroups", "us-west-1");
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
        assert!(slices_of(&plan, op("DescribeLogGroups"), "us-west-1").is_none());

        // Another region of the same operation was not throttled, so it still splits.
        let mut other = Learned::default();
        other.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        other.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        other.insert_throttled("cloudwatch_logs", "DescribeLogGroups", "eu-west-1");
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, other);
        assert!(slices_of(&plan, op("DescribeLogGroups"), "us-west-1").is_some());
    }

    #[test]
    fn a_throttle_hold_keeps_a_scope_whole_until_it_runs_out() {
        let names = log_names();
        for hold in [3, 2, 1] {
            let mut learned = Learned::default();
            learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
            learned.insert_heads(
                "cloudwatch_logs",
                "DescribeLogGroups",
                "us-west-1",
                heads_of(&names),
            );
            learned.insert_throttle_hold("cloudwatch_logs", "DescribeLogGroups", "us-west-1", hold);
            let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
            assert!(
                slices_of(&plan, op("DescribeLogGroups"), "us-west-1").is_none(),
                "hold {hold} plans whole"
            );
        }
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
        assert!(slices_of(&plan, op("DescribeLogGroups"), "us-west-1").is_some());
    }

    #[test]
    fn a_reconcile_sweep_lists_name_scopes_whole_and_keeps_ec2_sharded() {
        let names = log_names();
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        learned.insert_observations("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 9);
        learned.insert("ec2", "DescribeInstances", "us-west-1", 60);
        // The ninth sweep of the account is the tenth with this one, which reconciles.
        learned.set_sweeps(9);
        let plan = Plan::new_with_adaptive(4, 16, 256, 10, true, learned);
        assert!(plan.reconciles());
        assert_eq!(
            plan.split(op("DescribeLogGroups"), "us-west-1"),
            Split::Reconcile
        );
        let specs = plan.specs(op("DescribeLogGroups"), route("us-west-1"), true);
        assert_eq!(specs.len(), 1, "one unsharded chain");
        assert!(specs[0].reconcile && specs[0].shard.is_none());
        assert!(specs[0].verify.is_none());
        // EC2 is not name-split, so it keeps its shards in a reconcile sweep.
        assert_eq!(
            plan.specs(instances(), route("us-west-1"), true).len(),
            16,
            "EC2 still splits"
        );
    }

    #[test]
    fn reconciliation_happens_on_every_nth_sweep_of_the_account_and_never_when_off() {
        for (before, every, want) in [
            (0_u64, 10_u32, false),
            (8, 10, false),
            (9, 10, true),
            (19, 10, true),
            (0, 1, true),
            (5, 0, false),
        ] {
            let mut learned = Learned::default();
            learned.set_sweeps(before);
            let plan = Plan::new_with_adaptive(4, 16, 256, every, false, learned);
            assert_eq!(plan.reconciles(), want, "{before} sweeps, every {every}");
        }
    }

    /// Every name is listed by exactly one slice, checked by prefix lookup, which is fast enough
    /// for large scopes: a name's prefixes are looked up in the leaf set, and its own name in the
    /// exact set. Leaves are prefix-free, so at most one prefix of a name is a leaf.
    fn assert_listed_once_by_lookup(slices: &[Slice], names: &[String]) {
        let mut leaves: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        let mut exact: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for slice in slices {
            match &slice.narrow {
                Narrow::Prefix { prefix, .. } => {
                    leaves.insert(prefix);
                }
                Narrow::Names { values } => leaves.extend(values.iter().map(String::as_str)),
                Narrow::Exact { prefix, .. } => {
                    exact.insert(prefix);
                }
                Narrow::Equals { values } => exact.extend(values.iter().map(String::as_str)),
                Narrow::Filter { .. } => panic!("a name scope has no filter slice"),
            }
        }
        for name in names {
            let by_leaf = (1..=name.len())
                .filter(|&k| name.is_char_boundary(k) && leaves.contains(&name[..k]))
                .count();
            let by_exact = usize::from(exact.contains(name.as_str()));
            assert_eq!(
                by_leaf + by_exact,
                1,
                "{name} is listed {by_leaf}+{by_exact} times"
            );
        }
    }

    #[test]
    fn a_name_scope_takes_at_most_the_budget_in_requests_for_both_services() {
        let budget = 200;
        let names: Vec<String> = (0..3000)
            .map(|i| format!("/aws/lambda/fn-{i:05}"))
            .chain((0..3000).map(|i| format!("/app/prod/svc{}/key{i}", i % 9)))
            .collect();
        let logs = {
            let mut learned = Learned::default();
            learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
            learned.insert_heads(
                "cloudwatch_logs",
                "DescribeLogGroups",
                "us-west-1",
                heads_of(&names),
            );
            Plan::new_with_adaptive(4, 16, budget, 0, true, learned)
        };
        let params = {
            let mut learned = Learned::default();
            learned.insert("ssm", "DescribeParameters", "eu-west-1", 60);
            learned.insert_heads("ssm", "DescribeParameters", "eu-west-1", heads_of(&names));
            Plan::new_with_adaptive(4, 16, budget, 0, true, learned)
        };
        let logs_requests = slices_of(&logs, op("DescribeLogGroups"), "us-west-1").expect("sliced");
        let param_requests =
            slices_of(&params, op("DescribeParameters"), "eu-west-1").expect("sliced");
        assert!(
            logs_requests.len() <= budget,
            "logs: {}",
            logs_requests.len()
        );
        assert!(
            param_requests.len() <= budget,
            "ssm: {}",
            param_requests.len()
        );
        assert!(logs_requests.len() > fastpath::shard::LOG_NAME_CHARS.len());
        assert_listed_once_by_lookup(&logs_requests, &names);
        assert_listed_once_by_lookup(&param_requests, &names);
    }

    #[test]
    fn every_expanded_prefix_gets_one_exact_shard() {
        let names = log_names();
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
        let slices = slices_of(&plan, op("DescribeLogGroups"), "us-west-1").expect("sharded");
        let leaves: Vec<Leaf> = slices
            .iter()
            .filter_map(|s| match &s.narrow {
                Narrow::Prefix { prefix, .. } => Some(Leaf {
                    prefix: prefix.clone(),
                    count: 0,
                }),
                _ => None,
            })
            .collect();
        let expanded = expanded_prefixes(&leaves);
        assert!(!expanded.is_empty(), "the hot family expands");
        let exact: Vec<String> = slices
            .iter()
            .filter_map(|s| match &s.narrow {
                Narrow::Exact { prefix, .. } => Some(prefix.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            exact, expanded,
            "one exact shard per expanded prefix, in order"
        );
    }

    #[test]
    fn more_than_fifty_expanded_prefixes_take_several_equals_slices_and_cover_every_name() {
        // Twelve heavy families, each split into eight heavy sub-families: every split adds a
        // leaf per character, so the budget must be large for over fifty expansions.
        let names: Vec<String> = (0..20_000)
            .map(|i| format!("/app/p{}/s{}/k{}-{i}", i % 12, (i / 12) % 8, i % 5))
            .collect();
        let mut learned = Learned::default();
        learned.insert("ssm", "DescribeParameters", "eu-west-1", 60);
        learned.insert_heads("ssm", "DescribeParameters", "eu-west-1", heads_of(&names));
        let plan = Plan::new_with_adaptive(4, 16, 8192, 0, true, learned);
        let slices = slices_of(&plan, op("DescribeParameters"), "eu-west-1").expect("sharded");
        let equals: Vec<usize> = slices
            .iter()
            .filter_map(|s| match &s.narrow {
                Narrow::Equals { values } => Some(values.len()),
                _ => None,
            })
            .collect();
        let exact_total: usize = equals.iter().sum();
        assert!(
            exact_total > fastpath::shard::MAX_BEGINS_WITH,
            "{exact_total} exact names"
        );
        assert_eq!(
            equals.len(),
            exact_total.div_ceil(fastpath::shard::MAX_BEGINS_WITH)
        );
        assert!(
            equals
                .iter()
                .all(|&n| n <= fastpath::shard::MAX_BEGINS_WITH)
        );
        assert!(slices.len() <= 8192, "budget: {}", slices.len());
        assert_listed_once_by_lookup(&slices, &names);
    }

    #[test]
    fn a_name_scope_without_names_in_the_previous_sweep_is_not_sliced_by_name() {
        let names = log_names();
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
        learned.insert_heads(
            "cloudwatch_logs",
            "DescribeLogGroups",
            "us-west-1",
            heads_of(&names),
        );
        learned.insert_observations("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 9);
        // Reconciling and having no heads both give one chain, but only the reconcile is marked.
        learned.set_sweeps(9);
        let plan = Plan::new_with_adaptive(4, 16, 256, 10, true, learned);
        assert!(plan.reconciles());
        let headless = Plan::new_with_adaptive(4, 16, 256, 10, true, Learned::default());
        assert_eq!(
            headless.split(op("DescribeLogGroups"), "us-west-1"),
            Split::Whole
        );
    }

    #[test]
    fn name_scopes_run_whole_without_the_adaptive_opt_in() {
        let mut learned = Learned::default();
        for (service, operation) in [
            ("cloudwatch_logs", "DescribeLogGroups"),
            ("ssm", "DescribeParameters"),
        ] {
            learned.insert(service, operation, "us-west-1", 25);
            learned.insert_heads(service, operation, "us-west-1", heads_of(&log_names()));
            learned.insert_observations(service, operation, "us-west-1", 9);
        }
        let plan = Plan::new_with_adaptive(4, 16, 256, 10, false, learned);
        for operation in ["DescribeLogGroups", "DescribeParameters"] {
            let entry = op(operation);
            assert_eq!(plan.split(entry, "us-west-1"), Split::Whole);
            let specs = plan.specs(entry, route("us-west-1"), true);
            assert_eq!(specs.len(), 1);
            assert!(!specs[0].reconcile && specs[0].shard.is_none());
        }
    }

    #[test]
    fn a_scope_without_known_names_is_not_split_by_name() {
        let mut learned = Learned::default();
        learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 25);
        let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
        assert!(slices_of(&plan, op("DescribeLogGroups"), "us-west-1").is_none());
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
            Narrow::Filter { .. } => unreachable!("an EC2 filter is never a name shard"),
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
        let slices = slices_of(&plan, entry, region).expect("sharded");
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
            let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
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
            let plan = Plan::new_with_adaptive(4, 16, 256, 0, true, learned);
            let slices = slices_of(&plan, op("DescribeParameters"), "eu-west-1").expect("sharded");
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
