use super::{apply_graph_data, apply_portable_error_data, apply_snapshot_data};
use crate::data::{Counts, Data, Edge, Estate, Graph, Row};

pub(super) fn row(id: &str) -> Row {
    Row {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::VPC".to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
        key: format!("key-{id}"),
        record_bytes: Some(8),
        content_hash: Some("stored-hash".to_owned()),
        first_seen_ms: None,
        last_changed_ms: None,
        tags: vec![inventory_read::model::ResourceTag {
            key: "Environment".to_owned(),
            value: id.to_owned(),
        }],
        tags_truncated: false,
        tag_observation: None,
    }
}

pub(super) fn graph(root: &Row) -> Graph {
    Graph {
        nodes: vec![root.clone()],
        group_totals: Vec::new(),
        group_totals_partial: false,
        edges: vec![Edge {
            from: root.key.clone(),
            to: "neighbor".to_owned(),
            label: "CONTAINS".to_owned(),
            provenance: "collector".to_owned(),
        }],
        truncated: true,
        postgres_fallback: false,
        tag_root: Some(root.key.clone()),
        tag_affiliations: vec![cmdb_view::TagAffiliation {
            tag: cmdb_view::ScopedTag {
                account: root.account.clone(),
                region: root.region.clone(),
                key: "Environment".to_owned(),
                value: root.id.clone(),
            },
            provenance: "resource-tags".to_owned(),
        }],
        tags_truncated: true,
    }
}

#[test]
fn given_failed_truncated_graph_when_inventory_recovers_then_details_and_graph_state_are_current() {
    let mut data = Data::default();
    let old = row("old");
    data.replace_page(vec![old.clone()], 1, false);
    data.set_graph(graph(&old), Some("connection refused".to_owned()));
    data.set_loading(true);
    data.set_error(Some("old database failure".to_owned()));
    let mut filter = data.filter().clone();
    filter.tag = Some(inventory_read::model::TagFilter {
        key: "Environment".to_owned(),
        value: None,
    });
    data.set_filter(filter);

    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 9,
            ..Counts::default()
        },
        vec![row("new")],
        3,
        true,
        None,
    );

    assert_eq!(data.visible_len(), 1);
    assert_eq!(data.selected_row().map(|row| row.id.as_str()), Some("new"));
    assert_eq!(data.status_line(), "3 of 9 deployed · 1 shown");
    assert_eq!(data.total_len(), Some(9));
    assert!(!data.graph_status().contains("offline"));
    assert!(!data.graph_status().contains("truncated"));
    assert!(data.visual_graph().edges.is_empty());
    assert!(data.visual_graph().tag_affiliations.is_empty());
    assert_eq!(
        data.filter().tag.as_ref().map(|tag| tag.key.as_str()),
        Some("Environment")
    );
}

#[test]
fn given_snapshot_refresh_fails_when_the_retained_estate_is_displayed_then_full_deployed_total_stays_stale()
 {
    let mut data = Data::default();
    let estate_rows = (0..9)
        .map(|index| row(&format!("estate-{index}")))
        .collect();
    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 9,
            ..Counts::default()
        },
        vec![row("page-a"), row("page-b")],
        9,
        true,
        None,
    );
    data.set_estate(
        Estate {
            nodes: std::sync::Arc::new(estate_rows),
            excluded: 2,
            unclassified: 3,
            unreadable: 4,
            ..Estate::default()
        },
        None,
    );

    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 99,
            ..Counts::default()
        },
        vec![row("partial")],
        99,
        true,
        Some("schema unavailable".to_owned()),
    );

    assert_eq!(data.visible_len(), 0);
    assert_eq!(data.total_len(), None);
    assert_eq!(
        data.status_line(),
        "Database error · schema unavailable · Last loaded snapshot: 9 map entries · 2 metadata records · 3 unknown · 4 unreadable"
    );
}

#[test]
fn given_unavailable_classification_when_inventory_refresh_fails_then_its_diagnostic_is_preserved()
{
    let mut data = Data::default();
    let no_catalog =
        "Can't tell which resources are deployed · This database has no AWS service catalog.";
    data.set_estate(Estate::default(), Some(no_catalog.to_owned()));

    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 99,
            ..Counts::default()
        },
        vec![row("partial")],
        99,
        true,
        Some("connection lost".to_owned()),
    );

    assert_eq!(data.visible_len(), 0);
    assert_eq!(
        data.status_line(),
        format!("Database error · connection lost · {no_catalog}")
    );
}

#[test]
fn given_visible_inventory_when_database_fails_then_old_rows_are_not_presented_as_current() {
    let mut data = Data::default();
    let old = row("old");
    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 1,
            ..Counts::default()
        },
        vec![old.clone()],
        1,
        false,
        None,
    );
    data.set_graph(graph(&old), None);

    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 99,
            ..Counts::default()
        },
        vec![row("partial")],
        99,
        true,
        Some("schema unavailable".to_owned()),
    );

    assert_eq!(data.visible_len(), 0);
    assert!(data.selected_row().is_none());
    assert_eq!(data.total_len(), None);
    assert_eq!(data.status_line(), "Database error · schema unavailable");
    assert!(data.visual_graph().nodes.is_empty());
    assert!(data.visual_graph().edges.is_empty());

    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 1,
            ..Counts::default()
        },
        vec![row("recovered")],
        1,
        false,
        None,
    );
    assert_eq!(data.status_line(), "1 deployed");
    assert_eq!(
        data.selected_row().map(|row| row.id.as_str()),
        Some("recovered")
    );
}

#[test]
fn given_partial_graph_failure_when_consumed_then_no_dependency_or_tag_fallback_is_rendered() {
    let mut data = Data::default();
    let selected = row("current");
    data.replace_page(vec![selected.clone()], 1, false);

    assert!(apply_graph_data(
        &mut data,
        graph(&selected),
        Some("detail read timed out".to_owned())
    ));

    let visible = data.visual_graph();
    assert_eq!(visible.nodes, vec![selected.clone()]);
    assert!(visible.edges.is_empty());
    assert!(visible.tag_affiliations.is_empty());
    assert!(!visible.truncated && !visible.tags_truncated);
    assert!(data.graph_status().contains("detail read timed out"));

    let recovered = Graph {
        nodes: vec![selected.clone()],
        tag_root: Some(selected.key),
        ..Graph::default()
    };
    assert!(apply_graph_data(&mut data, recovered, None));
    assert!(!data.graph_status().contains("timed out"));
}

#[test]
fn given_newer_selection_when_an_old_root_arrives_then_current_rows_and_graph_are_unchanged() {
    let mut data = Data::default();
    let current = row("current");
    data.replace_page(vec![current.clone()], 1, false);
    assert!(apply_graph_data(&mut data, graph(&current), None));
    let accepted = data.visual_graph();

    assert!(!apply_graph_data(&mut data, graph(&row("old")), None));

    assert_eq!(data.visual_graph(), accepted);
    assert_eq!(data.selected_row(), Some(&current));
    assert_eq!(data.visible_row(0), Some(&current));
}

#[test]
fn given_cleared_selection_when_old_graph_completes_then_the_graph_stays_empty() {
    let mut data = Data::default();
    let selected = row("old");
    data.replace_page(vec![selected.clone()], 1, false);
    assert!(data.clear_selection());

    assert!(!apply_graph_data(&mut data, graph(&selected), None));

    assert!(data.selected_row().is_none());
    assert!(data.visual_graph().nodes.is_empty());
    assert!(data.visual_graph().tag_affiliations.is_empty());
}

fn placeholder(of: &Row) -> Row {
    Row {
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        ..of.clone()
    }
}

#[test]
fn given_loaded_selection_when_fresh_graph_arrives_then_name_hash_and_tags_update() {
    let mut data = Data::default();
    let old = row("a");
    data.replace_page(vec![old.clone()], 1, false);
    let mut fresh = old.clone();
    fresh.name = "renamed".to_owned();
    fresh.content_hash = Some("new-hash".to_owned());
    fresh
        .tags
        .iter_mut()
        .for_each(|tag| tag.value = "prod".to_owned());
    assert!(apply_graph_data(&mut data, graph(&fresh), None));
    assert_eq!(data.selected_row(), Some(&fresh));
}

#[test]
fn given_placeholder_selection_when_loaded_graph_arrives_then_selection_becomes_loaded() {
    let mut data = Data::default();
    let loaded = row("a");
    data.replace_page(vec![placeholder(&loaded)], 1, false);
    assert!(apply_graph_data(&mut data, graph(&loaded), None));
    assert_eq!(data.selected_row(), Some(&loaded));
}

#[test]
fn given_loaded_selection_when_placeholder_graph_row_arrives_then_loaded_metadata_is_kept() {
    let mut data = Data::default();
    let loaded = row("a");
    data.replace_page(vec![loaded.clone()], 1, false);
    assert!(apply_graph_data(
        &mut data,
        graph(&placeholder(&loaded)),
        None
    ));
    assert_eq!(data.selected_row(), Some(&loaded));
    assert_eq!(data.row_for_key(&loaded.key), Some(&loaded));
}

fn valid_portable_view() -> Data {
    let mut data = Data::default();
    let row = row("portable");
    apply_snapshot_data(
        &mut data,
        Counts {
            resources: 1,
            ..Counts::default()
        },
        vec![row.clone()],
        1,
        false,
        None,
    );
    data.set_estate(
        Estate {
            nodes: std::sync::Arc::new(vec![row.clone()]),
            ..Estate::default()
        },
        None,
    );
    data.set_graph(graph(&row), None);
    data
}

#[test]
fn failed_tag_refresh_immediately_after_valid_clears_all_stale_success() {
    let mut data = valid_portable_view();
    apply_portable_error_data(
        &mut data,
        "failed tag read visible; portable snapshot rejected".to_owned(),
        false,
    );
    assert!(data.loaded_rows().is_empty());
    assert_eq!(data.counts(), None);
    assert_eq!(data.summary(), "Current inventory counts unavailable");
    assert!(data.estate().nodes.is_empty());
    assert!(data.visual_graph().nodes.is_empty());
    assert!(data.visual_graph().tag_affiliations.is_empty());
    assert_eq!(data.selected_row(), None);
    assert!(
        data.inventory_error()
            .is_some_and(|error| error.contains("failed tag read visible"))
    );
    assert!(
        data.estate_error()
            .is_some_and(|error| error.contains("failed tag read visible"))
    );
}

#[test]
fn rejected_portable_refresh_retires_the_previous_page_request() -> Result<(), &'static str> {
    let mut data = valid_portable_view();
    data.replace_page(vec![row("portable")], 2, true);
    let stale = data.begin_more().ok_or("missing page request")?;
    apply_portable_error_data(&mut data, "empty portable snapshot".to_owned(), true);
    assert_eq!(data.inventory_error(), Some("empty portable snapshot"));
    assert!(!data.apply_more(&stale, vec![row("obsolete")], false, None));
    assert_eq!(data.loaded_rows(), &[row("portable")]);
    assert!(!data.has_more());
    Ok(())
}

#[test]
fn empty_file_rejection_preserves_the_current_valid_view() {
    let mut data = valid_portable_view();
    let selected = data.selected_row().cloned();
    apply_portable_error_data(&mut data, "empty portable snapshot".to_owned(), true);
    assert_eq!(data.loaded_rows().len(), 1);
    assert_eq!(data.counts().map(|counts| counts.resources), Some(1));
    assert_eq!(data.estate().nodes.len(), 1);
    assert_eq!(data.visual_graph().nodes.len(), 1);
    assert_eq!(data.visual_graph().edges.len(), 1);
    assert_eq!(data.selected_row(), selected.as_ref());
    assert_eq!(data.inventory_error(), Some("empty portable snapshot"));
}
