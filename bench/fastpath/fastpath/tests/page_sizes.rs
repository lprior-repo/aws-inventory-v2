//! The page-size parameter each listing sends when the caller names no size. Every value
//! is the operation's documented maximum (sources in the PR), so a page holds as many items as
//! the service allows, and SQS, which returns no NextToken without MaxResults, is never cut
//! short at 1000 queues.

use fastpath::{ops, OpEntry, RequestParts};
use serde_json::Value;

fn find(name: &str) -> &'static OpEntry {
    ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.operation == name)
        .unwrap_or_else(|| panic!("{name} is not in the registry"))
}

struct Wire {
    path: String,
    body: String,
}

/// The request path (including its finalized query) and body, with an optional continuation token.
fn page(entry: &OpEntry, token: Option<&[u8]>) -> Wire {
    let mut parts = RequestParts::default();
    (entry.encode_request)(token, &mut parts);
    Wire {
        path: String::from_utf8_lossy(&parts.path).into_owned(),
        body: String::from_utf8_lossy(&parts.body).into_owned(),
    }
}

fn continuation(entry: &OpEntry) -> Wire {
    page(entry, Some(b"fixture/next-token"))
}

fn assert_query(path: &str, key: &str, value: &str) {
    let pair = format!("{key}={value}");
    let query = path.split_once('?').map_or("", |(_, query)| query);
    let keys = query
        .split('&')
        .filter(|part| part.split_once('=').is_some_and(|(name, _)| name == key))
        .count();
    assert_eq!(
        keys, 1,
        "query key {key} is duplicated or missing in {path}"
    );
    assert_eq!(
        query.split('&').filter(|part| *part == pair).count(),
        1,
        "missing exact query pair {pair} in {path}"
    );
}

fn assert_no_query(path: &str, key: &str) {
    let query = path.split_once('?').map_or("", |(_, query)| query);
    assert!(!query
        .split('&')
        .any(|part| part.starts_with(&format!("{key}="))));
}

fn assert_json(body: &str, key: &str, expected: Value) {
    let value: Value = serde_json::from_str(body)
        .unwrap_or_else(|error| panic!("invalid JSON body ({error}): {body}"));
    assert_eq!(value.get(key), Some(&expected), "{key} in {body}");
}

fn assert_no_json(body: &str, key: &str) {
    let value: Value = serde_json::from_str(body)
        .unwrap_or_else(|error| panic!("invalid JSON body ({error}): {body}"));
    assert!(value.get(key).is_none(), "unexpected {key} in {body}");
}

#[test]
fn api_gateway_get_rest_apis_sends_the_documented_maximum() {
    // API Gateway: limit defaults to 25 and its maximum is 500.
    let entry = find("GetRestApis");
    let first = page(entry, None);
    assert_query(&first.path, "limit", "500");
    assert_no_query(&first.path, "position");
    let next = continuation(entry);
    assert_query(&next.path, "limit", "500");
    assert_query(&next.path, "position", "fixture%2Fnext-token");
}

#[test]
fn sqs_list_queues_sends_max_results_1000() {
    // SQS: MaxResults is 1 to 1000, and NextToken is only returned when MaxResults is set.
    let entry = find("ListQueues");
    let first = page(entry, None);
    assert_json(&first.body, "MaxResults", serde_json::json!(1000));
    assert_no_json(&first.body, "NextToken");
    let next = continuation(entry);
    assert_json(&next.body, "MaxResults", serde_json::json!(1000));
    assert_json(
        &next.body,
        "NextToken",
        serde_json::json!("fixture/next-token"),
    );
}

#[test]
fn kms_list_aliases_sends_limit_100_and_list_keys_1000() {
    // KMS ListAliases: Limit is 1 to 100. ListKeys: Limit is 1 to 1000.
    for (operation, size) in [("ListAliases", 100_i64), ("ListKeys", 1000_i64)] {
        let entry = find(operation);
        let first = page(entry, None);
        assert_json(&first.body, "Limit", serde_json::json!(size));
        assert_no_json(&first.body, "Marker");
        let next = continuation(entry);
        assert_json(&next.body, "Limit", serde_json::json!(size));
        assert_json(
            &next.body,
            "Marker",
            serde_json::json!("fixture/next-token"),
        );
    }
}

/// Every whole number in `text`, so `100` is not found inside `1000`.
fn numbers_in(text: &str) -> Vec<i64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|run| run.parse().ok())
        .collect()
}

#[test]
fn every_op_with_a_page_size_puts_that_size_in_its_first_request() {
    // Heuristic smoke coverage for the rest of the registry. Exact key/value and continuation
    // assertions for changed operations are provided by the focused tests above.
    for entry in ops::ALL {
        let Some(max) = entry.meta.max_page_size else {
            continue;
        };
        let wire = page(entry, None);
        let text = format!("{}{}", wire.path, wire.body);
        assert!(
            numbers_in(&text).contains(&max),
            "{}: page size {max} missing from {text}",
            entry.meta.operation
        );
    }
}
