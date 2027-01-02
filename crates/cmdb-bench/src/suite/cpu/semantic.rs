use super::{
    Case, Observation, Order, Profile, SuiteResult, ensure, fixtures, iterations, measure,
};
use inventory_core::inventory::{ResourceId, ResourceKey, Tag, TagCoverage, TagObservation};
use serde_json::{Value, json};
use std::{fmt::Write, hint::black_box};

pub(super) fn cases(profile: Profile) -> Vec<Case> {
    let (lengths, counts, widths, statements, principals) = dimensions(profile);
    let mut cases = lengths
        .iter()
        .map(|length| Case::KeyDigest { id_bytes: *length })
        .collect::<Vec<_>>();
    cases.push(Case::Tags {
        count: 0,
        value_chars: 0,
        order: Order::Sorted,
        unicode: false,
    });
    for &count in counts {
        for &value_chars in widths {
            append_tag_cases(&mut cases, count, value_chars);
        }
    }
    let pairs = statements.iter().flat_map(|&current_statements| {
        principals
            .iter()
            .map(move |&current_principals| (current_statements, current_principals))
    });
    for (current_statements, current_principals) in
        pairs.filter(|(statement_count, principal_count)| {
            u32::from(*statement_count).saturating_mul(u32::from(*principal_count)) <= 256
        })
    {
        for encoded in [false, true] {
            cases.push(Case::Trust {
                statements: current_statements,
                principals: current_principals,
                encoded,
            });
        }
    }
    cases
}

fn append_tag_cases(cases: &mut Vec<Case>, count: u16, value_chars: u16) {
    let orders = [Order::Sorted, Order::Reverse, Order::Permuted];
    for order in orders
        .into_iter()
        .filter(|&order| count >= 3 || order == Order::Sorted)
    {
        for unicode in [false, true]
            .into_iter()
            .filter(|&unicode| value_chars != 0 || !unicode)
        {
            cases.push(Case::Tags {
                count,
                value_chars,
                order,
                unicode,
            });
        }
    }
}

type Dimensions = (
    &'static [u16],
    &'static [u16],
    &'static [u16],
    &'static [u16],
    &'static [u16],
);

fn dimensions(profile: Profile) -> Dimensions {
    match profile {
        Profile::Smoke => (&[32], &[10], &[16], &[1], &[1]),
        Profile::Standard => (&[8, 64, 1024], &[1, 10, 100], &[0, 32], &[1, 16], &[1, 4]),
        Profile::Full | Profile::Soak => (
            &[1, 8, 16, 32, 64, 128, 256, 1024, 4096],
            &[1, 10, 50, 100],
            &[0, 16, 128, 256],
            &[1, 4, 16, 64],
            &[1, 2, 4],
        ),
    }
}

pub(super) fn run(case: &Case, seed: u64) -> SuiteResult<Observation> {
    match case {
        Case::KeyDigest { id_bytes } => key_digest(*id_bytes, seed),
        Case::Tags {
            count,
            value_chars,
            order,
            unicode,
        } => tags(*count, *value_chars, *order, *unicode, seed),
        Case::Trust {
            statements,
            principals,
            encoded,
        } => trust(*statements, *principals, *encoded, seed),
        Case::Record { .. }
        | Case::RecordBuilder { .. }
        | Case::Lookup { .. }
        | Case::GraphNode { .. }
        | Case::GraphEdges { .. }
        | Case::Catalog { .. }
        | Case::Hierarchy { .. } => Err("unexpected semantic CPU case".into()),
    }
}

fn key_digest(length: u16, seed: u64) -> SuiteResult<Observation> {
    let key = fixtures::key(length, seed)?;
    let expected = key_digest_oracle(&key)?;
    let mut different = key.clone();
    let alternate = if key.id.as_str() == "other" {
        "different"
    } else {
        "other"
    };
    different.id = ResourceId::parse(alternate)?;
    ensure(
        &expected != different.digest().as_bytes(),
        "resource digest ignored changed identity",
    )?;
    let bytes = [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
    .iter()
    .try_fold(0_usize, |sum, part| {
        sum.checked_add(part.len()).ok_or("key byte overflow")
    })?;
    measure(
        2048,
        bytes,
        || Ok(black_box(&key).digest()),
        |actual| {
            ensure(
                actual.as_bytes() == &expected,
                "resource-key digest differs from independently encoded identity oracle",
            )?;
            Ok(2)
        },
    )
}

fn key_digest_oracle(key: &ResourceKey) -> SuiteResult<[u8; 32]> {
    let mut encoded = Vec::new();
    encoded.try_reserve_exact(8192)?;
    encoded.extend_from_slice(b"aws-inventory/resource-key/v1\0");
    for part in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        encoded.extend_from_slice(part.as_bytes());
        encoded.push(0);
    }
    Ok(*blake3::hash(&encoded).as_bytes())
}

fn tags(
    count: u16,
    width: u16,
    order: Order,
    unicode: bool,
    seed: u64,
) -> SuiteResult<Observation> {
    if count > 100 || width > 256 {
        return Err("tag fixture exceeds production limits".into());
    }
    let mut pairs = (0..count)
        .map(|ordinal| {
            let value = if unicode {
                "é".repeat(usize::from(width))
            } else {
                fixtures::text(usize::from(width), seed.wrapping_add(u64::from(ordinal)))?
            };
            Ok((format!("key-{ordinal:03}"), value))
        })
        .collect::<SuiteResult<Vec<_>>>()?;
    let expected = pairs.clone();
    reorder(&mut pairs, order, seed);
    let key = fixtures::key(32, seed)?;
    let bytes = pairs.iter().try_fold(0_usize, |sum, (key_iter, value)| {
        sum.checked_add(key_iter.len())
            .and_then(|item_sum| item_sum.checked_add(value.len()))
            .ok_or("tag byte count overflow")
    })?;
    measure(
        iterations(bytes)?,
        bytes,
        || {
            let tags = black_box(&pairs)
                .iter()
                .map(|(item_key, value)| Tag::new(item_key.clone(), value.clone()))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(TagObservation::new(
                key.clone(),
                TagCoverage::Complete,
                tags,
            )?)
        },
        |actual| {
            ensure(
                actual.tags().len() == expected.len(),
                "normalized tag count mismatch",
            )?;
            ensure(
                actual
                    .tags()
                    .iter()
                    .zip(&expected)
                    .all(|(tag, (item_key, value))| tag.key() == item_key && tag.value() == value),
                "tag normalization order/content mismatch",
            )?;
            Ok(2)
        },
    )
}

fn reorder(pairs: &mut [(String, String)], order: Order, seed: u64) {
    match order {
        Order::Sorted => {}
        Order::Reverse => pairs.reverse(),
        Order::Permuted => pairs.sort_unstable_by_key(|(key, _)| permutation_key(key, seed)),
    }
}

fn permutation_key(key: &str, seed: u64) -> u64 {
    let mut hash = key.bytes().fold(seed, |hash, byte| {
        hash.wrapping_mul(1_099_511_628_211)
            .wrapping_add(u64::from(byte))
    });
    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^ (hash >> 31)
}

fn trust(statements: u16, principals: u16, encoded: bool, seed: u64) -> SuiteResult<Observation> {
    if !(1..=64).contains(&statements)
        || !(1..=4).contains(&principals)
        || u32::from(statements).saturating_mul(u32::from(principals)) > 256
    {
        return Err("IAM fixture exceeds statement/principal budget".into());
    }
    let policy = trust_document(statements, principals, seed)?;
    let document = if encoded {
        percent_encode(&policy)?
    } else {
        policy
    };
    ensure(
        document.len() <= 65_536,
        "encoded IAM fixture exceeds document limit",
    )?;
    measure(
        iterations(document.len())?,
        document.len(),
        || {
            Ok(inventory_core::iam_trust::summarize(Some(black_box(
                &document,
            )))?)
        },
        |actual| verify_trust(actual, statements, principals, seed),
    )
}

fn trust_document(statements: u16, principals: u16, seed: u64) -> SuiteResult<String> {
    let inner_statements = (0..statements).map(|statement| {
        let collected_principals = (0..principals).map(|principal| format!("arn:aws:iam::123456789012:role/bench-{seed:016x}-{statement}-{principal}")).collect::<Vec<_>>();
        json!({ "Effect":"Allow", "Action":["sts:AssumeRole"], "Principal":{"AWS":collected_principals}, "Condition":{"StringEquals":{"sts:ExternalId":"redacted-fixture"}} })
    }).collect::<Vec<_>>();
    Ok(serde_json::to_string(
        &json!({ "Version":"2012-10-17", "Statement":inner_statements }),
    )?)
}

fn percent_encode(text: &str) -> SuiteResult<String> {
    let capacity = text
        .len()
        .checked_mul(3)
        .ok_or("percent encoding size overflow")?;
    let mut encoded = String::new();
    encoded.try_reserve_exact(capacity)?;
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}")?;
        }
    }
    Ok(encoded)
}

fn verify_trust(actual: &[Value], statements: u16, principals: u16, seed: u64) -> SuiteResult<u64> {
    ensure(
        actual.len() == usize::from(statements),
        "IAM summary statement count mismatch",
    )?;
    for (ordinal, statement) in actual.iter().enumerate() {
        let inner_principals = (0..principals)
            .map(|principal| {
                format!("arn:aws:iam::123456789012:role/bench-{seed:016x}-{ordinal}-{principal}")
            })
            .collect::<Vec<_>>();
        let expected = json!({ "effect":"Allow", "actions":["sts:AssumeRole"], "principals":{"AWS":inner_principals}, "has_not_principal":false, "has_not_action":false, "condition_operators":["StringEquals"], "condition_values_omitted":true });
        ensure(
            statement == &expected,
            "IAM summary differs from exact independently constructed policy oracle",
        )?;
    }
    Ok(u64::from(statements)
        .checked_add(1)
        .ok_or("IAM check count overflow")?)
}
