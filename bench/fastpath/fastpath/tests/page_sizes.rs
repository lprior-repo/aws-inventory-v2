//! The page-size parameter each listing sends when the caller names no size. Every value
//! is the operation's documented maximum (sources in the PR), so a page holds as many items as
//! the service allows, and SQS, which returns no NextToken without MaxResults, is never cut
//! short at 1000 queues.

use fastpath::{OpEntry, RequestParts, ops};

fn find(name: &str) -> &'static OpEntry {
    ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.operation == name)
        .unwrap_or_else(|| panic!("{name} is not in the registry"))
}

/// The request for the first page (no token), as its path and body text.
fn first_page(entry: &OpEntry) -> String {
    let mut parts = RequestParts::default();
    (entry.encode_request)(None, &mut parts);
    format!(
        "{}{}",
        String::from_utf8_lossy(&parts.path),
        String::from_utf8_lossy(&parts.body)
    )
}

/// The digits that follow `key` (`limit=` in a query, `"Limit":` in a JSON body).
fn number_after(text: &str, key: &str) -> Option<i64> {
    let at = text.find(key)? + key.len();
    let digits: String = text[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

#[test]
fn api_gateway_get_rest_apis_sends_the_documented_maximum() {
    // API Gateway: limit defaults to 25 and its maximum is 500.
    let text = first_page(find("GetRestApis"));
    assert_eq!(number_after(&text, "limit="), Some(500), "{text}");
}

#[test]
fn sqs_list_queues_sends_max_results_1000() {
    // SQS: MaxResults is 1 to 1000, and NextToken is only returned when MaxResults is set.
    let text = first_page(find("ListQueues"));
    assert_eq!(number_after(&text, "\"MaxResults\":"), Some(1000), "{text}");
}

#[test]
fn kms_list_aliases_sends_limit_100_and_list_keys_1000() {
    // KMS ListAliases: Limit is 1 to 100. ListKeys: Limit is 1 to 1000.
    let aliases = first_page(find("ListAliases"));
    assert_eq!(number_after(&aliases, "\"Limit\":"), Some(100), "{aliases}");
    let keys = first_page(find("ListKeys"));
    assert_eq!(number_after(&keys, "\"Limit\":"), Some(1000), "{keys}");
}

/// Every whole number in `text`, so `100` is not found inside `1000`.
fn numbers_in(text: &str) -> Vec<i64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|run| run.parse().ok())
        .collect()
}

#[test]
fn every_op_with_a_page_size_puts_that_size_in_its_first_request() {
    // Smoke check over the whole registry: the size is in the request, not only in META.
    // The key differs by protocol and is pinned per operation by the tests above, so this
    // checks the exact value as a whole number.
    for entry in ops::ALL {
        let Some(max) = entry.meta.max_page_size else {
            continue;
        };
        let text = first_page(entry);
        assert!(
            numbers_in(&text).contains(&max),
            "{}: page size {max} missing from {text}",
            entry.meta.operation
        );
    }
}
