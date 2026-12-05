//! Shard partitions of resource IDs, for sharded pagination chains (see `OpMeta::shard`).
//!
//! New-format IDs are `<prefix>-` followed by 17 hex digits whose first digit is 0. Their
//! second digit picks the digit group a shard owns. Legacy IDs (8 hex digits) begin with
//! 1 to f, so one shard takes all of those. Every ID starts with `<prefix>-` and then a
//! hex digit, so the slices are exact: each ID matches exactly one of them.

/// Fewest and most shards a scope can be split into. Two is one digit group and one legacy shard.
pub const MIN_SHARDS: usize = 2;
pub const MAX_SHARDS: usize = 16;

/// The filter values of `count` shards for IDs `<prefix>-<hex digit>...`, one list per shard.
/// The first `count - 1` shards split the digits `0`, which all new-format IDs start with,
/// into contiguous groups (`<prefix>-0<d>*`). The last shard takes the legacy IDs
/// (`<prefix>-1*` to `<prefix>-f*`). `None` when `count` is out of range.
pub fn partition(prefix: &str, count: usize) -> Option<Vec<Vec<String>>> {
    if !(MIN_SHARDS..=MAX_SHARDS).contains(&count) {
        return None;
    }
    let groups = count - 1;
    let mut shards: Vec<Vec<String>> = vec![Vec::new(); count];
    for digit in 0..16_usize {
        // Digits map to groups in order, so each group is a contiguous run of digits.
        let group = digit * groups / 16;
        shards[group].push(format!("{prefix}-0{digit:x}*"));
    }
    shards[count - 1] = (1..16_usize)
        .map(|digit| format!("{prefix}-{digit:x}*"))
        .collect();
    Some(shards)
}

/// How a sharded operation narrows each request to one shard. `OpMeta::shard` holds one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shard {
    /// ec2Query: `Filter.N.Name` with ID-pattern values (`<prefix>-*`), see [`partition`].
    Filter {
        name: &'static str,
        prefix: &'static str,
    },
    /// awsJson: one string member holding a name prefix (CloudWatch Logs
    /// `logGroupNamePrefix`). `column` is the table column that holds the name.
    Prefix {
        member: &'static str,
        column: &'static str,
        /// Characters the name may use (the tree's first level).
        chars: &'static str,
    },
    /// awsJson: `ParameterFilters` with key `Name` and option `BeginsWith`, up to
    /// [`MAX_BEGINS_WITH`] values per request. `column` is the table column that holds the name.
    BeginsWith {
        column: &'static str,
        chars: &'static str,
    },
}

/// Values one `BeginsWith` parameter filter accepts (SSM DescribeParameters).
pub const MAX_BEGINS_WITH: usize = 50;
/// Characters a CloudWatch Logs log group name may use.
pub const LOG_NAME_CHARS: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-/.#";
/// Characters an SSM parameter name may use.
pub const PARAMETER_NAME_CHARS: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-/";
/// Characters of each name the name histogram keeps.
pub const NAME_DEPTH: usize = 32;

/// One leaf of a name partition: the prefix, and the names the previous sweep saw under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leaf {
    pub prefix: String,
    pub count: u64,
}

/// Complete one-character name lanes, counted from the previous sweep's histogram.
///
/// `heads` holds `(first NAME_DEPTH characters of a name, names with that head)`. Only
/// first-character lanes are used: deeper historical prefixes cannot cover names created
/// after the histogram was recorded. If the modeled alphabet or lane budget cannot prove
/// complete coverage, return `None` so the caller can use one unsharded request.
pub fn name_leaves(chars: &str, heads: &[(String, u64)], budget: usize) -> Option<Vec<Leaf>> {
    let chars: Vec<char> = chars.chars().collect();
    let mut allowed = std::collections::HashSet::with_capacity(chars.len());
    if chars.is_empty()
        || chars.len() > budget
        || chars.iter().any(|c| !allowed.insert(*c))
        || heads
            .iter()
            .any(|(head, _)| head.chars().next().is_none_or(|c| !allowed.contains(&c)))
    {
        return None;
    }
    let count_of = |p: &str| -> u64 {
        heads
            .iter()
            .filter(|(h, _)| h.starts_with(p))
            .map(|(_, c)| *c)
            .sum()
    };
    let leaves: Vec<Leaf> = chars
        .iter()
        .map(|c| {
            let prefix = c.to_string();
            Leaf {
                count: count_of(&prefix),
                prefix,
            }
        })
        .collect();
    Some(leaves)
}

/// Packs leaves into shards of at most [`MAX_BEGINS_WITH`] values each, balancing the names
/// per shard. Every leaf lands in exactly one shard.
pub fn pack_begins_with(leaves: &[Leaf]) -> Vec<Vec<String>> {
    let bins = leaves.len().div_ceil(MAX_BEGINS_WITH);
    let mut out: Vec<(u64, Vec<String>)> = vec![(0, Vec::new()); bins];
    let mut order: Vec<&Leaf> = leaves.iter().collect();
    order.sort_by(|a, b| b.count.cmp(&a.count).then(a.prefix.cmp(&b.prefix)));
    for leaf in order {
        // The least-loaded bin that still has room; one always does, since bins * 50 >= leaves.
        let (total, bin) = out
            .iter_mut()
            .filter(|(_, v)| v.len() < MAX_BEGINS_WITH)
            .min_by_key(|(total, _)| *total)
            .expect("a bin with room exists");
        *total += leaf.count;
        bin.push(leaf.prefix.clone());
    }
    for (_, values) in &mut out {
        values.sort();
    }
    out.into_iter()
        .map(|(_, values)| values)
        .filter(|v| !v.is_empty())
        .collect()
}

#[cfg(test)]
mod name_tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// SplitMix64, enough randomness for choosing test names.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    fn random_name(rng: &mut Rng, chars: &[char], max_len: usize) -> String {
        // Skew toward a few leading characters so some prefixes are heavy.
        let len = 1 + rng.below(max_len);
        (0..len)
            .map(|i| {
                let span = if i < 2 {
                    chars.len().min(3)
                } else {
                    chars.len()
                };
                chars[rng.below(span)]
            })
            .collect()
    }

    fn histogram(names: &[String]) -> Vec<(String, u64)> {
        let mut map: BTreeMap<String, u64> = BTreeMap::new();
        for name in names {
            let head: String = name.chars().take(NAME_DEPTH).collect();
            *map.entry(head).or_default() += 1;
        }
        map.into_iter().collect()
    }

    /// Internal nodes: the proper prefixes of leaves that are not leaves themselves.
    fn internal(leaves: &[Leaf]) -> BTreeSet<String> {
        let own: BTreeSet<&str> = leaves.iter().map(|l| l.prefix.as_str()).collect();
        let mut out = BTreeSet::new();
        for leaf in leaves {
            for k in 1..leaf.prefix.len() {
                let p = &leaf.prefix[..k];
                if !own.contains(p) {
                    out.insert(p.to_owned());
                }
            }
        }
        out
    }

    /// The property: prefix-free leaves, and each name matches exactly one leaf unless it equals
    /// an internal node, which matches none.
    fn assert_partition(leaves: &[Leaf], names: &[String]) {
        for (i, a) in leaves.iter().enumerate() {
            for (j, b) in leaves.iter().enumerate() {
                assert!(
                    i == j || !b.prefix.starts_with(&a.prefix),
                    "leaf {} is a prefix of {}",
                    a.prefix,
                    b.prefix
                );
            }
        }
        let internal = internal(leaves);
        for name in names {
            let hits = leaves
                .iter()
                .filter(|l| name.starts_with(&l.prefix))
                .count();
            if internal.contains(name) {
                assert_eq!(hits, 0, "internal node {name} matches a leaf");
            } else {
                assert_eq!(hits, 1, "name {name} matches {hits} leaves");
            }
        }
    }

    #[test]
    fn random_names_match_exactly_one_leaf_for_random_charsets() {
        let mut rng = Rng(7);
        for trial in 0..300 {
            let base = if trial % 3 == 0 {
                PARAMETER_NAME_CHARS
            } else {
                LOG_NAME_CHARS
            };
            let all: Vec<char> = base.chars().collect();
            let chars: Vec<char> = if trial % 5 == 0 {
                (0..2 + rng.below(6))
                    .map(|_| all[rng.below(all.len())])
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect()
            } else {
                all
            };
            let chars_text: String = chars.iter().collect();
            let names: Vec<String> = (0..50 + rng.below(800))
                .map(|_| random_name(&mut rng, &chars, 14))
                .collect();
            let heads = histogram(&names);
            let budget = 400;
            let leaves = name_leaves(&chars_text, &heads, budget).expect("complete alphabet");
            assert_eq!(leaves.len(), chars.len());
            // Every name is probed, plus every short string over the charset.
            let mut probes = names.clone();
            for len in 1..=2 {
                let mut stack = vec![String::new()];
                while let Some(s) = stack.pop() {
                    if s.len() == len {
                        probes.push(s);
                        continue;
                    }
                    for c in &chars {
                        stack.push(format!("{s}{c}"));
                    }
                }
            }
            assert_partition(&leaves, &probes);
            let total: u64 = leaves.iter().map(|l| l.count).sum();
            assert!(total <= names.len() as u64);
        }
    }

    #[test]
    fn each_service_alphabet_covers_parent_names_and_fresh_suffixes() {
        for chars in [LOG_NAME_CHARS, PARAMETER_NAME_CHARS] {
            let names = vec!["ab".to_owned(), "ab-old".to_owned(), "/aws/old".to_owned()];
            let heads = histogram(&names);
            let leaves = name_leaves(chars, &heads, 1024).expect("complete alphabet");
            assert_eq!(leaves.len(), chars.chars().count());
            let mut probes = names;
            for c in chars.chars() {
                probes.push(format!("{c}fresh-name"));
            }
            // A new resource may equal an old interior prefix or have a suffix that the
            // previous histogram never saw; the root lane still includes both.
            probes.push("abz-new".to_owned());
            assert_partition(&leaves, &probes);
            assert!(leaves.iter().any(|leaf| leaf.prefix == "a"));
        }
    }

    #[test]
    fn unsupported_alphabet_and_too_small_budget_fall_back() {
        assert!(name_leaves("abc", &[("^x".into(), 1)], 10).is_none());
        assert!(name_leaves("abc", &[("ax".into(), 1)], 2).is_none());
    }

    #[test]
    fn name_lanes_never_expand_beyond_the_root() {
        let names: Vec<String> = (0..2000).map(|i| format!("/aws/lambda/fn-{i}")).collect();
        let heads = histogram(&names);
        assert!(name_leaves(LOG_NAME_CHARS, &heads, 10).is_none());
        let lanes = name_leaves(LOG_NAME_CHARS, &heads, 300).expect("complete alphabet");
        assert_eq!(lanes.len(), LOG_NAME_CHARS.len());
        assert_partition(&lanes, &names);
    }

    #[test]
    fn packing_covers_each_leaf_once_within_the_value_limit() {
        let mut rng = Rng(99);
        for n in [1usize, 49, 50, 51, 120, 333] {
            let leaves: Vec<Leaf> = (0..n)
                .map(|i| Leaf {
                    prefix: format!("p{i:04}"),
                    count: rng.below(500) as u64,
                })
                .collect();
            let bins = pack_begins_with(&leaves);
            assert!(
                bins.iter()
                    .all(|b| !b.is_empty() && b.len() <= MAX_BEGINS_WITH)
            );
            assert_eq!(bins.len(), n.div_ceil(MAX_BEGINS_WITH));
            let mut seen: Vec<String> = bins.into_iter().flatten().collect();
            seen.sort();
            let mut want: Vec<String> = leaves.iter().map(|l| l.prefix.clone()).collect();
            want.sort();
            assert_eq!(seen, want);
        }
    }
}
