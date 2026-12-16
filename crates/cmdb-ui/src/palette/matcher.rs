use super::{PaletteAction, PaletteItem};
use crate::data::Row;

/// Most results the palette lists at once.
pub(crate) const MAX_ITEMS: usize = 8;

/// Results for `query`: matching actions in declaration order, then matching
/// loaded resources in row order, capped at `MAX_ITEMS`. An empty query lists
/// the first actions and no resources.
pub(crate) fn palette_matches(query: &str, rows: &[Row]) -> Vec<PaletteItem> {
    let needle = query.trim().to_lowercase();
    let mut items = Vec::with_capacity(MAX_ITEMS);
    for action in PaletteAction::ALL {
        if items.len() >= MAX_ITEMS {
            return items;
        }
        if contains(action.label(), &needle) {
            items.push(PaletteItem::Action(action));
        }
    }
    if needle.is_empty() {
        return items;
    }
    for (index, row) in rows.iter().enumerate() {
        if items.len() >= MAX_ITEMS {
            break;
        }
        if contains(&row.name, &needle) || contains(&row.id, &needle) {
            items.push(PaletteItem::Resource {
                index,
                name: row.name.clone(),
                id: row.id.clone(),
            });
        }
    }
    items
}

/// Whether `text` contains the lowercased `needle`. Both sides are lowercased
/// as whole strings, so no byte index is ever sliced.
fn contains(text: &str, needle: &str) -> bool {
    needle.is_empty() || text.to_lowercase().contains(needle)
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
    fn given_an_empty_query_then_the_first_eight_actions_are_listed() {
        let rows = [row("checkout", "i-000001")];
        let expected: Vec<PaletteItem> = PaletteAction::ALL
            .into_iter()
            .take(MAX_ITEMS)
            .map(PaletteItem::Action)
            .collect();
        assert_eq!(palette_matches("", &rows), expected);
    }

    #[test]
    fn given_a_query_matching_actions_and_resources_then_actions_come_first_and_the_list_is_capped_at_eight()
     {
        let rows: Vec<Row> = (0..10)
            .map(|n| row(&format!("overflow {n}"), &format!("i-00000{n}")))
            .collect();
        let items = palette_matches("ov", &rows);
        assert_eq!(items.len(), MAX_ITEMS);
        assert_eq!(
            items.first(),
            Some(&PaletteItem::Action(PaletteAction::GoOverview))
        );
        assert!(matches!(
            items.get(1),
            Some(PaletteItem::Resource { index: 0, .. })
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
                index: 0,
                name: "製品 · Göteborg".to_owned(),
                id: "i-000077".to_owned(),
            }]
        );
        assert_eq!(
            palette_matches("PROD", &rows),
            vec![PaletteItem::Resource {
                index: 1,
                name: "prod-db".to_owned(),
                id: "i-000078".to_owned(),
            }]
        );
    }

    #[test]
    fn given_no_match_then_the_list_is_empty() {
        let rows = [row("checkout", "i-000001")];
        assert!(palette_matches("zzzz-no-such", &rows).is_empty());
    }
}
