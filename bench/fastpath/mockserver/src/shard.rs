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
        "route-table-id" => "RouteTableId",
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

/// Which name family a name-split operation lists: CloudWatch Logs log groups, or SSM
/// parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    LogGroups,
    Parameters,
}

const APPS: [&str; 12] = [
    "checkout", "billing", "ingest", "search", "auth", "orders", "reports", "etl", "api", "worker",
    "notify", "render",
];
const ENVS: [&str; 3] = ["prod", "staging", "dev"];
const KEYS: [&str; 5] = ["db_host", "api_key", "timeout", "feature.flag", "endpoint"];

/// The name of an item, derived from the hash `h` of its region, operation and index. The
/// families are realistic: most log groups sit under `/aws/lambda/`, and most parameters under
/// `/app/<env>/`. The unique hex suffix keeps every name distinct. Names use only characters
/// the sweep's name charsets allow.
pub fn item_name(kind: NameKind, h: u64) -> String {
    let app = APPS[((h >> 4) % APPS.len() as u64) as usize];
    let env = ENVS[((h >> 12) % ENVS.len() as u64) as usize];
    let key = KEYS[((h >> 20) % KEYS.len() as u64) as usize];
    let x = (h >> 32) as u32;
    let family = (h >> 8) % 100;
    match kind {
        NameKind::LogGroups => match family {
            0..=59 => format!("/aws/lambda/{app}-{env}-{x:08x}"),
            60..=74 => format!("/aws/ecs/{app}-{x:08x}"),
            75..=84 => format!("/ecs/{app}-{x:08x}"),
            85..=92 => format!("/app/{env}/{app}/{x:08x}"),
            _ => format!("{app}-{env}-{x:08x}"),
        },
        NameKind::Parameters => match family {
            0..=69 => format!("/app/{env}/{app}/{key}-{x:08x}"),
            70..=89 => format!("/{app}/{env}/{x:08x}"),
            _ => format!("{app}-{x:08x}.{env}"),
        },
    }
}

/// The string member `key` of a JSON request body, if present.
pub fn json_string_member(body: &[u8], key: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    value.get(key)?.as_str().map(str::to_owned)
}

/// The `Values` of the `Name` parameter filters with `option` (`BeginsWith` or `Equals`) of a
/// JSON request body. Empty when the body has none.
pub fn parameter_values(body: &[u8], option: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(filters) = value.get("ParameterFilters").and_then(|f| f.as_array()) else {
        return Vec::new();
    };
    filters
        .iter()
        .filter(|f| {
            f.get("Key").and_then(|k| k.as_str()) == Some("Name")
                && f.get("Option").and_then(|o| o.as_str()) == Some(option)
        })
        .filter_map(|f| f.get("Values")?.as_array())
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// Whether `name` starts with one of `prefixes`. No prefixes match every name.
pub fn begins_with_any(prefixes: &[String], name: &str) -> bool {
    prefixes.is_empty() || prefixes.iter().any(|p| name.starts_with(p.as_str()))
}

/// Like [`begins_with_any`], but comparing ASCII case-insensitively (`--ci-prefix`).
pub fn begins_with_any_ci(prefixes: &[String], name: &str) -> bool {
    prefixes.is_empty()
        || prefixes.iter().any(|p| {
            name.len() >= p.len() && name.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes())
        })
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn names_use_the_charsets_the_sweep_splits_by() {
        for h in (0..5000_u64).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)) {
            let log = item_name(NameKind::LogGroups, h);
            assert!(
                log.chars()
                    .all(|c| fastpath::shard::LOG_NAME_CHARS.contains(c)),
                "{log}"
            );
            let param = item_name(NameKind::Parameters, h);
            assert!(
                param
                    .chars()
                    .all(|c| fastpath::shard::PARAMETER_NAME_CHARS.contains(c)),
                "{param}"
            );
        }
    }

    #[test]
    fn log_groups_are_mostly_lambda_and_parameters_are_mostly_app() {
        let n = 4000_u64;
        let lambda = (0..n)
            .filter(|i| {
                item_name(NameKind::LogGroups, i.wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    .starts_with("/aws/lambda/")
            })
            .count();
        let app = (0..n)
            .filter(|i| {
                item_name(NameKind::Parameters, i.wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    .starts_with("/app/")
            })
            .count();
        assert!(lambda > 2000 && lambda < 2600, "{lambda}");
        assert!(app > 2400 && app < 3200, "{app}");
    }

    #[test]
    fn the_case_insensitive_mode_matches_prefixes_in_any_case_and_the_default_does_not() {
        let prefixes = vec!["/aws/la".to_owned()];
        assert!(begins_with_any_ci(&prefixes, "/AWS/LAMBDA/x"));
        assert!(!begins_with_any(&prefixes, "/AWS/LAMBDA/x"));
        assert!(begins_with_any(&prefixes, "/aws/lambda/x"));
        assert!(
            !begins_with_any_ci(&prefixes, "/aws"),
            "shorter than the prefix"
        );
        assert!(
            begins_with_any_ci(&[], "anything"),
            "no prefixes match every name"
        );
    }

    #[test]
    fn json_requests_yield_their_prefix_and_filter_values() {
        assert_eq!(
            json_string_member(
                br#"{"logGroupNamePrefix":"/aws/la","limit":50}"#,
                "logGroupNamePrefix"
            )
            .as_deref(),
            Some("/aws/la")
        );
        assert!(json_string_member(b"{}", "logGroupNamePrefix").is_none());
        let body = br#"{"ParameterFilters":[{"Key":"Name","Option":"BeginsWith","Values":["/app/","tools-"]}]}"#;
        assert_eq!(
            parameter_values(body, "BeginsWith"),
            vec!["/app/".to_owned(), "tools-".to_owned()]
        );
        assert!(parameter_values(body, "Equals").is_empty());
        let exact =
            br#"{"ParameterFilters":[{"Key":"Name","Option":"Equals","Values":["/app/"]}]}"#;
        assert_eq!(parameter_values(exact, "Equals"), vec!["/app/".to_owned()]);
        assert!(parameter_values(exact, "BeginsWith").is_empty());
        assert!(parameter_values(b"{}", "Equals").is_empty());
        assert!(begins_with_any(&[], "anything"));
        assert!(!begins_with_any(&["/x".to_owned()], "/aws"));
    }
}
