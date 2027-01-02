#![allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use change_history::diff::diff_snapshots;
use change_history::fixtures::{fixture_current, fixture_history, fixture_previous};
use change_history::model::{ChangeKind, Observation, SnapshotSet};
use change_history::panel::{render_json, render_panel};
use change_history::query::{ChangeHistoryQuery, HistoryStore};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::ContentHash;
use inventory_read::model::{ResourceRow, ResourceTag as ReadTag};

fn key(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::EC2::Instance").unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn obs(id: &str, byte: u8, name: &str) -> Observation {
    Observation {
        key: key(id),
        name: Some(name.to_string()),
        content_hash: ContentHash::from_bytes([byte; 32]),
        first_seen_ms: 100,
        last_changed_ms: 200,
        tags: vec![],
    }
}

#[test]
fn fixture_diff_reports_added_removed_modified_and_unchanged() {
    let report = diff_snapshots(&fixture_previous(), &fixture_current());
    assert_eq!(report.from_revision, 1);
    assert_eq!(report.to_revision, 2);
    assert_eq!(report.added_count(), 1);
    assert_eq!(report.removed_count(), 1);
    assert_eq!(report.modified_count(), 2);
    assert_eq!(report.unchanged, 1);
    assert_eq!(report.change_count(), 4);
}

#[test]
fn diff_is_deterministic_and_sorted_by_key() {
    let report = diff_snapshots(&fixture_previous(), &fixture_current());
    let keys: Vec<_> = report.changes.iter().map(|c| c.key.clone()).collect();
    assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn modified_requires_hash_name_or_tag_change() {
    let previous = SnapshotSet::new(1, 100, vec![obs("i-001", 1, "web")]);
    let same = SnapshotSet::new(2, 200, vec![obs("i-001", 1, "web")]);
    let report = diff_snapshots(&previous, &same);
    assert_eq!(report.modified_count(), 0);
    assert_eq!(report.unchanged, 1);

    let changed = SnapshotSet::new(2, 200, vec![obs("i-001", 2, "web")]);
    let report = diff_snapshots(&previous, &changed);
    assert_eq!(report.modified_count(), 1);
    assert_eq!(report.changes[0].changed_fields.len(), 1);
    assert_eq!(report.changes[0].changed_fields[0].field, "content_hash");
}

#[test]
fn history_store_diff_between_and_latest() {
    let store = fixture_history();
    let report = store.diff_between(0, 1).unwrap();
    assert_eq!(report.added_count(), 1);
    assert!(store.diff_between(0, 0).is_err());
    assert!(store.diff_between(0, 9).is_err());
    assert!(
        HistoryStore::new(vec![fixture_previous()])
            .latest_diff()
            .is_err()
    );
}

#[test]
fn query_filters_by_kind_and_paginates() {
    let report = diff_snapshots(&fixture_previous(), &fixture_current());
    let mut query = ChangeHistoryQuery::new(2);
    query.filter.kinds.insert(ChangeKind::Added);
    let page = query.apply(report);
    assert_eq!(page.report.added_count(), 1);
    assert_eq!(page.report.removed_count(), 0);

    let query = ChangeHistoryQuery::new(1);
    let page = query.apply(diff_snapshots(&fixture_previous(), &fixture_current()));
    assert!(page.next.is_some());
    assert_eq!(page.report.changes.len(), 1);
}

#[test]
fn panel_renders_fixture_dataset() {
    let text = render_panel(&diff_snapshots(&fixture_previous(), &fixture_current()));
    assert!(text.contains("Change History: revision 1 -> 2"));
    assert!(text.contains("added=1 removed=1 modified=2 unchanged=1"));
    assert!(text.contains("[ADDED]"));
    assert!(text.contains("[REMOVED]"));
    assert!(text.contains("[MODIFIED]"));
    assert!(text.contains("i-002"));
    assert!(text.contains("fn-old"));
    let json = render_json(&diff_snapshots(&fixture_previous(), &fixture_current()));
    assert!(json.contains("\"from_revision\""));
    assert!(json.contains("\"added\""));
}

#[test]
fn snapshot_from_resource_rows_preserves_key_hash_and_times() {
    let row = ResourceRow {
        key: key("i-001"),
        name: Some("web".to_string()),
        content_hash: ContentHash::from_bytes([7; 32]),
        record_bytes: 42,
        first_seen_ms: 111,
        last_changed_ms: 222,
        tags: vec![ReadTag {
            key: "env".to_string(),
            value: "prod".to_string(),
        }],
        tags_truncated: false,
        tag_observation: None,
    };
    let snapshot = SnapshotSet::from_rows(3, 333, &[row]);
    assert_eq!(snapshot.revision, 3);
    assert_eq!(snapshot.observations.len(), 1);
    assert_eq!(
        snapshot.observations[0].content_hash,
        ContentHash::from_bytes([7; 32])
    );
    assert_eq!(snapshot.observations[0].first_seen_ms, 111);
    assert_eq!(snapshot.observations[0].last_changed_ms, 222);
    assert_eq!(snapshot.observations[0].tags.len(), 1);
}

#[test]
fn empty_report_renders_no_changes() {
    let report = diff_snapshots(&fixture_previous(), &fixture_previous());
    assert!(report.is_empty());
    assert!(render_panel(&report).contains("No changes between revisions."));
}
