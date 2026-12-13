use super::*;

fn rule(id: &str, description: &str) -> SecurityGroupRule {
    SecurityGroupRule::builder()
        .security_group_rule_id(id)
        .group_id("sg-0123456789abcdef0")
        .is_egress(false)
        .ip_protocol("tcp")
        .from_port(443)
        .to_port(443)
        .description(description)
        .build()
}

fn inventory(
    region: &str,
    rules: impl IntoIterator<Item = (&'static str, SecurityGroupRule)>,
) -> Inventory {
    let mut walk = Walk::default();
    walk.rules
        .extend(rules.into_iter().map(|(id, row)| (id.to_owned(), row)));
    BTreeMap::from([(region.to_owned(), walk)])
}

#[test]
fn verify_rejects_wrong_and_missing_rule_identities() {
    let baseline = inventory("us-east-1", [("sgr-1", rule("sgr-1", "https"))]);
    let wrong = inventory("us-east-1", [("sgr-2", rule("sgr-2", "https"))]);
    let missing = inventory("us-east-1", []);

    assert_eq!(verify(&baseline, &wrong), Err("rule identities changed"));
    assert_eq!(verify(&baseline, &missing), Err("rule identities changed"));
}

#[test]
fn verify_rejects_payload_changes_for_the_same_rule_id() {
    let baseline = inventory("us-east-1", [("sgr-1", rule("sgr-1", "https"))]);
    let changed = inventory("us-east-1", [("sgr-1", rule("sgr-1", "changed"))]);

    assert_eq!(verify(&baseline, &changed), Err("rule payloads changed"));
}

#[test]
fn merge_rejects_a_rule_returned_by_multiple_shards() {
    let mut first = Walk::default();
    first
        .rules
        .insert("sgr-1".to_owned(), rule("sgr-1", "https"));
    let mut second = Walk::default();
    second
        .rules
        .insert("sgr-1".to_owned(), rule("sgr-1", "https"));

    assert_eq!(first.merge(second), Err("rule appeared in multiple shards"));
}

#[test]
fn page_counts_empty_continuations_and_rejects_a_token_cycle() {
    let mut walk = Walk::default();
    let mut seen = HashSet::new();

    assert_eq!(
        walk.page(&mut seen, Some("next".to_owned()), true),
        Ok(Some("next".to_owned()))
    );
    assert_eq!(walk.empty_continuations, 1);
    assert_eq!(walk.requests, 1);
    assert_eq!(
        walk.page(&mut seen, Some("next".to_owned()), false),
        Err("invalid or repeated continuation token")
    );
}

#[test]
fn verify_accepts_identical_modeled_inventory() {
    let baseline = inventory("us-east-1", [("sgr-1", rule("sgr-1", "https"))]);
    let identical = inventory("us-east-1", [("sgr-1", rule("sgr-1", "https"))]);

    assert_eq!(verify(&baseline, &identical), Ok(()));
}

#[test]
fn verify_rejects_a_changed_region_set() {
    let baseline = inventory("us-east-1", [("sgr-1", rule("sgr-1", "https"))]);
    let changed = inventory("us-west-2", [("sgr-1", rule("sgr-1", "https"))]);

    assert_eq!(verify(&baseline, &changed), Err("region set changed"));
}

#[test]
fn partitions_keep_exact_coverage_and_sorted_filter_values_at_request_boundaries() {
    for size in [0, 1, 4, 199, 200, 201, 400, 401, 3201] {
        let ids: Vec<_> = (0..size).map(|i| format!("sg-{i:017x}")).collect();
        for requested in [1, 2, 4, 8, 16] {
            let parts: Vec<_> = partitions(&ids, requested).collect();
            assert_eq!(
                parts.len(),
                requested.max(ids.len().div_ceil(200)).min(ids.len())
            );
            assert!(
                parts
                    .iter()
                    .all(|p| (1..=200).contains(&p.len()) && p.is_sorted())
            );
            let mut all: Vec<_> = parts.into_iter().flatten().collect();
            all.sort_unstable();
            assert_eq!(all, ids);
        }
    }
}
