use crate::data::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortKey {
    Name,
    Id,
    Kind,
    Region,
    Account,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortDir {
    Asc,
    Desc,
}

pub(crate) fn next_sort(
    current: Option<(SortKey, SortDir)>,
    key: SortKey,
) -> Option<(SortKey, SortDir)> {
    match current {
        Some((active, SortDir::Asc)) if active == key => Some((key, SortDir::Desc)),
        Some((active, SortDir::Desc)) if active == key => None,
        _ => Some((key, SortDir::Asc)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CaretPose {
    pub(crate) shown: bool,
    pub(crate) turn: f32,
}

pub(crate) fn caret_pose(key: SortKey, sort: Option<(SortKey, SortDir)>) -> CaretPose {
    match sort {
        Some((active, SortDir::Asc)) if active == key => CaretPose {
            shown: true,
            turn: std::f32::consts::PI,
        },
        Some((active, SortDir::Desc)) if active == key => CaretPose {
            shown: true,
            turn: 0.0,
        },
        _ => CaretPose {
            shown: false,
            turn: 0.0,
        },
    }
}

pub(crate) fn sorted_order(
    rows: &[Row],
    mut order: Vec<usize>,
    sort: Option<(SortKey, SortDir)>,
) -> Vec<usize> {
    let Some((key, dir)) = sort else {
        return order;
    };
    let mut kind_label = String::new();
    let keys: Vec<String> = rows
        .iter()
        .map(|row| {
            if key == SortKey::Kind {
                cmdb_ui::naming::write_friendly_kind(&row.kind, &mut kind_label);
                kind_label.to_lowercase()
            } else {
                sort_text(row, key).to_lowercase()
            }
        })
        .collect();
    let text = |index: usize| keys.get(index).map_or("", String::as_str);
    order.sort_by(|&a, &b| match dir {
        SortDir::Asc => text(a).cmp(text(b)),
        SortDir::Desc => text(b).cmp(text(a)),
    });
    order
}

fn sort_text(row: &Row, key: SortKey) -> &str {
    match key {
        SortKey::Name => cmdb_ui::naming::short_name(&row.name, &row.id),
        SortKey::Id => &row.id,
        SortKey::Kind => &row.kind,
        SortKey::Region => &row.region,
        SortKey::Account => &row.account,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, id: &str) -> Row {
        Row {
            name: name.to_owned(),
            id: id.to_owned(),
            ..Row::default()
        }
    }

    #[test]
    fn given_rows_when_sorted_by_name_descending_then_order_is_reversed_and_stable() {
        let rows = vec![
            named("b", "i0"),
            named("a", "i1"),
            named("c", "i2"),
            named("a", "i3"),
        ];
        let order = sorted_order(
            &rows,
            (0..rows.len()).collect(),
            Some((SortKey::Name, SortDir::Desc)),
        );
        assert_eq!(order, vec![2, 0, 1, 3]);
        let ascending = sorted_order(
            &rows,
            (0..rows.len()).collect(),
            Some((SortKey::Name, SortDir::Asc)),
        );
        assert_eq!(ascending, vec![1, 3, 0, 2]);
    }

    #[test]
    fn kind_sort_uses_visible_labels_and_preserves_equal_row_order() {
        let rows = [
            "AWS::ApiOnly::ServiceQuotas",
            "AWS::S3::Bucket",
            "AWS::S3::Bucket",
        ]
        .map(|kind| Row {
            kind: kind.to_owned(),
            ..Row::default()
        });
        assert_eq!(
            sorted_order(&rows, vec![0, 1, 2], Some((SortKey::Kind, SortDir::Asc))),
            vec![1, 2, 0]
        );
        assert_eq!(
            sorted_order(&rows, vec![0, 1, 2], Some((SortKey::Kind, SortDir::Desc))),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn given_no_sort_then_order_is_identity() {
        let rows = vec![named("b", "i0"), named("a", "i1"), named("c", "i2")];
        assert_eq!(
            sorted_order(&rows, (0..rows.len()).collect(), None),
            vec![0, 1, 2]
        );
        assert!(sorted_order(&[], Vec::new(), None).is_empty());
    }

    #[test]
    fn given_the_same_column_clicked_then_sort_cycles_asc_desc_off() {
        let first = next_sort(None, SortKey::Id);
        assert_eq!(first, Some((SortKey::Id, SortDir::Asc)));
        let second = next_sort(first, SortKey::Id);
        assert_eq!(second, Some((SortKey::Id, SortDir::Desc)));
        assert_eq!(next_sort(second, SortKey::Id), None);
        assert_eq!(
            next_sort(second, SortKey::Region),
            Some((SortKey::Region, SortDir::Asc))
        );
    }

    #[test]
    fn given_an_active_sort_then_only_its_header_shows_a_caret_pointing_its_way() {
        let asc = Some((SortKey::Name, SortDir::Asc));
        let up = caret_pose(SortKey::Name, asc);
        assert!(up.shown);
        assert_eq!(up.turn, std::f32::consts::PI);
        assert!(!caret_pose(SortKey::Id, asc).shown);
        let desc = Some((SortKey::Name, SortDir::Desc));
        assert_eq!(
            caret_pose(SortKey::Name, desc),
            CaretPose {
                shown: true,
                turn: 0.0
            }
        );
        assert!(!caret_pose(SortKey::Name, None).shown);
    }

    #[test]
    fn given_a_filtered_subset_when_sorted_then_only_the_kept_rows_appear_in_sort_order() {
        let rows = vec![
            named("b", "i0"),
            named("a", "i1"),
            named("c", "i2"),
            named("a", "i3"),
        ];
        let kept = vec![0, 1, 3];
        let order = sorted_order(&rows, kept, Some((SortKey::Name, SortDir::Asc)));
        assert_eq!(order, vec![1, 3, 0]);
    }
}
