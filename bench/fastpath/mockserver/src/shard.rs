//! Sharded listing for the mock. An EC2 operation that the sweep splits by resource ID
//! (`OpMeta::shard`) gets IDs from each item's index, so every request sees the same IDs.
//! A filtered request keeps the items whose IDs match one of its filter values, and pages
//! over those. The unfiltered list is the same items with the same IDs.

use crate::request;

/// The item member that holds the ID a filter selects.
pub fn id_member(filter: &str) -> Option<&'static str> {
    Some(match filter {
        "reservation-id" => "ReservationId",
        "volume-id" => "VolumeId",
        "snapshot-id" => "SnapshotId",
        "network-interface-id" => "NetworkInterfaceId",
        "group-id" => "GroupId",
        "subnet-id" => "SubnetId",
        "image-id" => "ImageId",
        _ => return None,
    })
}

/// The ID of an item, derived from the hash `h` of its region, operation and index.
/// One in 64 is a legacy ID, with 8 hex digits after the dash; the rest are new-format
/// IDs, with 17 digits whose first digit is 0. Both forms match the shard partition.
pub fn item_id(prefix: &str, h: u64) -> String {
    if h % 64 == 0 {
        let first = 1 + (h >> 16) % 15;
        let rest = (h >> 20) & 0x0fff_ffff;
        format!("{prefix}-{first:x}{rest:07x}")
    } else {
        let second = (h >> 8) % 16;
        format!("{prefix}-0{second:x}{:015x}", h >> 4)
    }
}

/// The values of the filter called `name`, decoded, in order. Filters are numbered
/// (`Filter.N.Name`, `Filter.N.Value.M`), and every filter with that name contributes.
pub fn filter_values(body: &[u8], name: &str) -> Vec<String> {
    let pairs: Vec<(String, String)> = body
        .split(|&c| c == b'&')
        .filter_map(|pair| {
            let eq = pair.iter().position(|&c| c == b'=')?;
            let key = request::percent_decode(&pair[..eq], true)?;
            let value = request::percent_decode(&pair[eq + 1..], true)?;
            Some((key, value))
        })
        .collect();
    let numbers: Vec<&str> = pairs
        .iter()
        .filter(|(k, v)| v == name && k.starts_with("Filter.") && k.ends_with(".Name"))
        .filter_map(|(k, _)| k.strip_prefix("Filter.")?.strip_suffix(".Name"))
        .collect();
    let mut values: Vec<(u64, String)> = Vec::new();
    for (k, v) in &pairs {
        let Some(rest) = k.strip_prefix("Filter.") else {
            continue;
        };
        let Some((n, m)) = rest.split_once(".Value.") else {
            continue;
        };
        if numbers.contains(&n)
            && let Ok(m) = m.parse::<u64>()
        {
            values.push((m, v.clone()));
        }
    }
    values.sort_by_key(|(m, _)| *m);
    values.into_iter().map(|(_, v)| v).collect()
}

/// Whether `text` matches an EC2 filter pattern: `*` is any run of characters and `?` any one.
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut pi, mut ti) = (0_usize, 0_usize);
    let (mut star, mut mark) = (None, 0_usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == t[ti]) && p[pi] != b'*' {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == b'*')
}

/// The shard whose filter values are exactly `values`, when they are one shard's values of
/// the `count`-way partition of `prefix`.
pub fn shard_of(values: &[String], prefix: &str, count: usize) -> Option<usize> {
    if values.is_empty() {
        return None;
    }
    let parts = fastpath::shard::partition(prefix, count)?;
    parts.iter().position(|part| part == values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(i: u64) -> u64 {
        // SplitMix64, to spread the test IDs over both forms and every digit.
        let mut z = i.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn item_ids_have_the_two_lengths_and_match_their_shard() {
        let parts = fastpath::shard::partition("r", 16).expect("count");
        let mut legacy = 0;
        for i in 0..5000 {
            let id = item_id("r", hash(i));
            let after = id.strip_prefix("r-").expect("prefix");
            assert!(
                after
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
            if after.len() == 8 {
                legacy += 1;
                assert!(!after.starts_with('0'), "{id}");
            } else {
                assert_eq!(after.len(), 17, "{id}");
                assert!(after.starts_with('0'), "{id}");
            }
            let hits = parts
                .iter()
                .filter(|part| part.iter().any(|v| glob(v, &id)))
                .count();
            assert_eq!(hits, 1, "{id} must be in exactly one shard");
        }
        assert!(
            legacy > 0 && legacy < 500,
            "about one in 64 IDs is legacy: {legacy}"
        );
    }

    #[test]
    fn globs_follow_ec2_filter_patterns() {
        assert!(glob("i-0a*", "i-0a1234"));
        assert!(glob("i-0a*", "i-0a"));
        assert!(!glob("i-0a*", "i-0b1234"));
        assert!(glob("i-?1", "i-01"));
        assert!(!glob("i-?1", "i-011"));
        assert!(glob("*", ""));
        assert!(glob("a*b*c", "axxbyyc"));
        assert!(!glob("a*b*c", "axxbyy"));
        assert!(glob("exact", "exact"));
        assert!(!glob("exact", "exact2"));
    }

    #[test]
    fn filter_values_are_collected_by_name() {
        let body = b"Action=DescribeInstances&Filter.1.Name=tag%3Ax&Filter.1.Value.1=y\
            &Filter.2.Name=reservation-id&Filter.2.Value.2=r-0b*&Filter.2.Value.1=r-00%2A\
            &Filter.3.Name=reservation-id&Filter.3.Value.1=r-01%2A";
        // Every filter with the name contributes its values; they match as one list.
        assert_eq!(
            filter_values(body, "reservation-id"),
            vec!["r-00*".to_owned(), "r-01*".to_owned(), "r-0b*".to_owned()]
        );
        assert!(filter_values(body, "volume-id").is_empty());
    }

    #[test]
    fn a_shard_is_recognised_by_its_exact_values() {
        let parts = fastpath::shard::partition("vol", 16).expect("count");
        assert_eq!(shard_of(&parts[3], "vol", 16), Some(3));
        assert_eq!(shard_of(&parts[15], "vol", 16), Some(15));
        assert_eq!(
            shard_of(&parts[15][..14], "vol", 16),
            None,
            "a part of a shard is not one"
        );
        assert_eq!(shard_of(&[], "vol", 16), None);
    }
}
