use super::{PaletteAction, PaletteItem};
use crate::data::Row;

pub(crate) const MAX_ITEMS: usize = 8;

pub(crate) fn palette_matches(query: &str, rows: &[Row]) -> Vec<PaletteItem> {
    let needle = search_key(query.trim());
    let mut items: Vec<_> = PaletteAction::ALL
        .into_iter()
        .filter(|action| contains(action.label(), &needle))
        .map(PaletteItem::Action)
        .collect();
    if needle.is_empty() {
        return items;
    }
    let mut shared = std::collections::HashMap::with_capacity(rows.len());
    for row in rows {
        shared
            .entry(row.id.as_str())
            .and_modify(|duplicate| *duplicate = true)
            .or_insert(false);
    }
    let mut partial = Vec::new();
    for row in rows {
        let displayed = cmdb_ui::naming::short_name(&row.name, &row.id);
        let name = search_key(&displayed);
        let id = search_key(&row.id);
        if name.contains(&needle) || id.contains(&needle) || contains(&row.name, &needle) {
            let hits = if name == needle || id == needle {
                &mut items
            } else {
                &mut partial
            };
            hits.push(PaletteItem::Resource {
                key: row.key.clone(),
                name: if displayed == row.id {
                    row.name.clone()
                } else {
                    displayed.into_owned()
                },
                id: row.id.clone(),
                account: row.account.clone(),
                region: row.region.clone(),
                kind: row.kind.clone(),
                shared_id: shared
                    .get(row.id.as_str())
                    .is_some_and(|duplicate| *duplicate),
            });
        }
    }
    items.append(&mut partial);
    items
}

pub(crate) fn contains(text: &str, needle: &str) -> bool {
    needle.is_empty() || search_key(text).contains(needle)
}

// Greek final sigma is a context-sensitive lowercase form of the same letter.
pub(crate) fn search_key(text: &str) -> String {
    let lowered = text.to_lowercase();
    if lowered.contains('ς') {
        lowered.replace('ς', "σ")
    } else {
        lowered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, id: &str) -> Row {
        Row {
            account: String::new(),
            region: String::new(),
            kind: String::new(),
            id: id.to_owned(),
            name: name.to_owned(),
            key: id.to_owned(),
            record_bytes: None,
            content_hash: None,
            first_seen_ms: None,
            last_changed_ms: None,
            tags: Vec::new(),
            tags_truncated: false,
            tag_observation: None,
        }
    }

    #[test]
    fn given_an_empty_query_every_action_is_reachable_by_paging() {
        let rows = [row("checkout", "i-000001")];
        let expected: Vec<PaletteItem> = PaletteAction::ALL
            .into_iter()
            .map(PaletteItem::Action)
            .collect();
        assert_eq!(palette_matches("", &rows), expected);
    }

    #[test]
    fn matching_actions_come_first_and_all_hits_are_available_across_pages() {
        let rows: Vec<Row> = (0..10)
            .map(|n| row(&format!("overflow {n}"), &format!("i-00000{n}")))
            .collect();
        let items = palette_matches("ov", &rows);
        assert_eq!(items.len(), 11);
        assert_eq!(
            items.first(),
            Some(&PaletteItem::Action(PaletteAction::GoOverview))
        );
        assert!(matches!(
            items.get(1),
            Some(PaletteItem::Resource { key, .. }) if key == "i-000000"
        ));
    }

    #[test]
    fn given_a_mixed_case_non_ascii_query_then_matching_is_case_insensitive() {
        let rows = [
            row("製品 · Göteborg", "i-000077"),
            row("prod-db", "i-000078"),
        ];
        assert_eq!(
            palette_matches("GÖTEBORG", &rows),
            vec![PaletteItem::Resource {
                key: "i-000077".to_owned(),
                name: "製品 · Göteborg".to_owned(),
                id: "i-000077".to_owned(),
                account: String::new(),
                region: String::new(),
                kind: String::new(),
                shared_id: false,
            }]
        );
        assert_eq!(
            palette_matches("PROD", &rows),
            vec![PaletteItem::Resource {
                key: "i-000078".to_owned(),
                name: "prod-db".to_owned(),
                id: "i-000078".to_owned(),
                account: String::new(),
                region: String::new(),
                kind: String::new(),
                shared_id: false,
            }]
        );
    }

    #[test]
    fn greek_sigma_matches_both_lowercase_forms() {
        let rows = [row("ΟΣ", "plain-id")];
        for query in ["Σ", "σ", "ς", "ΟΣ", "οσ"] {
            let items = palette_matches(query, &rows);
            assert!(matches!(
                items.as_slice(),
                [PaletteItem::Resource { key, .. }] if key == "plain-id"
            ));
        }
        let next_rows = [row("ΣΧΕΔΙΟ", "other-id")];
        let items = palette_matches("ς", &next_rows);
        assert!(matches!(
            items.as_slice(),
            [PaletteItem::Resource { key, .. }] if key == "other-id"
        ));
    }

    #[test]
    fn given_two_resources_sharing_an_id_then_each_result_is_keyed_and_marked_shared() {
        let mut a = row("ops-role", "arn:role");
        a.key = "A|us-east-1|role|arn:role".to_owned();
        a.account = "111".to_owned();
        a.region = "us-east-1".to_owned();
        let mut b = row("ops-role", "arn:role");
        b.key = "B|us-east-1|role|arn:role".to_owned();
        b.account = "222".to_owned();
        b.region = "us-east-1".to_owned();
        let items = palette_matches("ops", &[a, b]);
        let keys: Vec<(&str, bool)> = items
            .iter()
            .filter_map(|item| match item {
                PaletteItem::Resource { key, shared_id, .. } => Some((key.as_str(), *shared_id)),
                PaletteItem::Action(_) | PaletteItem::Filter { .. } => None,
            })
            .collect();
        assert_eq!(
            keys,
            vec![
                ("A|us-east-1|role|arn:role", true),
                ("B|us-east-1|role|arn:role", true),
            ]
        );
    }

    #[test]
    fn shared_ids_in_distinct_resource_kinds_have_distinct_captions() {
        let mut bucket = row("events", "events");
        bucket.account = "111".to_owned();
        bucket.region = "us-east-1".to_owned();
        bucket.kind = "Bucket".to_owned();
        bucket.key = "111|us-east-1|Bucket|events".to_owned();
        let mut queue = bucket.clone();
        queue.kind = "Queue".to_owned();
        queue.key = "111|us-east-1|Queue|events".to_owned();

        let captions: Vec<_> = palette_matches("events", &[bucket, queue])
            .iter()
            .map(PaletteItem::label)
            .collect();
        assert_eq!(
            captions,
            vec![
                "111 us-east-1  ·  Bucket  ·  events  ·  events".to_owned(),
                "111 us-east-1  ·  Queue  ·  events  ·  events".to_owned(),
            ]
        );
    }

    #[test]
    fn shared_resource_labels_use_visible_kinds_and_skip_missing_fields() {
        let mut first = row("", "common-id");
        first.region = "eu-west-1".into();
        first.kind = "AWS::EC2::SecurityGroup".into();
        let mut second = row("Admin", "common-id");
        second.account = "111".into();
        second.kind = "AWS::ApiOnly::IAMPolicyVersion".into();
        let mut third = row("   ", "common-id");
        third.kind = " ".into();
        let captions: Vec<_> = palette_matches("common-id", &[first, second, third])
            .iter()
            .map(PaletteItem::label)
            .collect();
        assert_eq!(
            captions,
            [
                "eu-west-1  ·  EC2 · Security group  ·  common-id",
                "111  ·  IAM policy version  ·  Admin  ·  common-id",
                "common-id",
            ]
        );
        let items = palette_matches("standalone", &[row("standalone", "")]);
        assert_eq!(
            items.first().map(PaletteItem::label).as_deref(),
            Some("standalone")
        );
    }

    #[test]
    fn shared_resource_scope_precedes_a_name_that_would_fill_the_palette() {
        let mut first = row(&"long-name".repeat(20), "shared");
        first.account = "111111111111".into();
        first.region = "us-east-1".into();
        let mut other = first.clone();
        other.account = "222222222222".into();
        other.key = "other".into();
        let hits = palette_matches("shared", &[first, other]);
        assert!(hits[0].label().starts_with("111111111111 us-east-1"));
        assert!(hits[1].label().starts_with("222222222222 us-east-1"));
    }

    #[test]
    fn an_exact_name_or_id_precedes_longer_matches() {
        let rows = [
            row("basicFunction-logs", "policy/basicFunction-logs"),
            row("basicFunction", "function/basicFunction"),
        ];
        for query in ["basicfunction", "function/basicFunction"] {
            let hits = palette_matches(query, &rows);
            assert!(matches!(
                hits.first(),
                Some(PaletteItem::Resource { key, .. }) if key == "function/basicFunction"
            ));
        }
        assert_eq!(palette_matches("basicfunction", &rows).len(), 2);
    }

    #[test]
    fn an_unnamed_resource_is_found_and_labelled_by_its_displayed_name() {
        let function = "arn:aws:lambda:us-east-1:111111111111:function:basicFunction";
        let rows = [
            row("", "arn:aws:iam::111111111111:policy/basicFunction-logs"),
            row("", function),
        ];
        let hits = palette_matches("basicFunction", &rows);
        assert_eq!(hits.len(), 2);
        assert_eq!(
            hits.first().map(PaletteItem::label),
            Some(format!("basicFunction  ·  {function}"))
        );
    }

    #[test]
    fn given_no_match_then_the_list_is_empty() {
        let rows = [row("checkout", "i-000001")];
        assert!(palette_matches("zzzz-no-such", &rows).is_empty());
    }
}
