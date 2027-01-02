#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "aih01/support.rs"]
mod support;

use inventory_assessment::history::{
    h01::{Change, Comparability, Completeness, FieldChange, IdentityMismatch, Snapshot},
    h03::{
        ConfigurationComparison, ConfigurationSnapshot, CoveredFieldChange, TagChange,
        TagComparison, compare_configuration_snapshots, compare_covered_fields,
    },
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        Edge, EdgeSource, EpochMillis, Observation, ScopeOutcome, Tag, TagCoverage, TagObservation,
    },
    record::{
        Exclusions, FieldId, KeyRef, RecordBuilder, Value, ValueKind, ValueRef,
        selected_content_hash,
    },
};
use inventory_fleet_core::Partition;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

fn field(id: u32) -> Result<FieldId, Box<dyn Error>> {
    Ok(FieldId::new(id)?)
}

fn observation(
    size: i64,
    detail: Option<&str>,
    excluded: Option<FieldId>,
) -> Result<Observation, Box<dyn Error>> {
    observation_for("i-current", size, detail, excluded)
}

fn observation_for(
    id: &str,
    size: i64,
    detail: Option<&str>,
    excluded: Option<FieldId>,
) -> Result<Observation, Box<dyn Error>> {
    let mut builder = RecordBuilder::new(4096, 16, 10)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(field(2)?)), ValueRef::Int(size))?;
    if let Some(present_detail) = detail {
        builder.scalar(
            Some(KeyRef::Field(field(3)?)),
            ValueRef::Text(present_detail),
        )?;
    }
    builder.end()?;
    let exclusions = match excluded {
        Some(field) => Exclusions::new([vec![field]])?,
        None => Exclusions::none(),
    };
    Ok(Observation::new(
        support::key(id)?,
        builder.finish()?,
        &exclusions,
        None,
    )?)
}

fn semantic_int(
    value: i64,
) -> Result<inventory_assessment::history::h01::SemanticValue, Box<dyn Error>> {
    let digest = selected_content_hash(ValueRef::Int(value))?;
    Ok(inventory_assessment::history::h01::SemanticValue {
        kind: ValueKind::Int,
        fingerprint: *digest.as_bytes(),
    })
}

fn captured<'snapshot, 'observations, 'catalog>(
    catalog: &'snapshot RuntimeCatalog<'catalog>,
    snapshot: &'snapshot Snapshot<'observations>,
    milliseconds: i64,
) -> Result<ConfigurationSnapshot<'snapshot, 'observations, 'catalog>, Box<dyn Error>> {
    Ok(ConfigurationSnapshot {
        snapshot,
        captured_at: EpochMillis::new(milliseconds)?,
        tags: &[],
        catalog,
    })
}

fn compare_configuration(
    prior: &ConfigurationSnapshot<'_, '_, '_>,
    current: &ConfigurationSnapshot<'_, '_, '_>,
) -> Result<inventory_assessment::history::h03::ConfigurationComparison, Box<dyn Error>> {
    Ok(compare_configuration_snapshots(
        prior,
        current,
        &BTreeSet::new(),
    )?)
}

fn snapshot<'a>(
    catalog: &RuntimeCatalog<'_>,
    observations: &'a [Observation],
    detail_coverage: Completeness,
) -> Result<Snapshot<'a>, Box<dyn Error>> {
    let fields = BTreeMap::from([
        (field(2)?, Completeness::Complete),
        (field(3)?, detail_coverage),
    ]);
    Ok(support::snapshot(
        Partition::Aws,
        catalog,
        BTreeSet::from([support::scope()?]),
        ScopeOutcome::Complete,
        observations,
        &[],
        Completeness::Complete,
        fields,
        Completeness::Complete,
    )?)
}

#[test]
fn covered_field_consumer_returns_typed_instance_size_change() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let prior_rows = [observation(4, Some("m7i.large"), None)?];
    let current_rows = [observation(8, Some("m7i.large"), None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;

    let prior_envelope = ConfigurationSnapshot {
        snapshot: &prior,
        captured_at: EpochMillis::new(100)?,
        tags: &[],
        catalog: &catalog,
    };
    let current_envelope = ConfigurationSnapshot {
        snapshot: &current,
        captured_at: EpochMillis::new(200)?,
        tags: &[],
        catalog: &catalog,
    };
    let result =
        compare_configuration_snapshots(&prior_envelope, &current_envelope, &BTreeSet::new())?;
    assert_eq!(
        result.fields,
        vec![CoveredFieldChange::Changed {
            subject: support::key("i-current")?,
            field: field(2)?,
            prior: Value::Int(4),
            current: Value::Int(8),
        }]
    );
    assert_eq!(
        result.history.fields,
        vec![inventory_assessment::history::h01::FieldChange {
            resource: support::key("i-current")?,
            field: field(2)?,
            change: Change::Changed(semantic_int(4)?, semantic_int(8)?),
        }]
    );
    Ok(())
}

fn assert_adverse_result(
    result: &ConfigurationComparison,
    detail: FieldId,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(result.tags, TagComparison::Unknown);
    assert_eq!(
        result.fields,
        vec![
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: field(2)?,
                prior: Value::Int(4),
                current: Value::Int(8),
            },
            CoveredFieldChange::Unknown {
                subject: support::key("i-current")?,
                field: detail,
            },
        ]
    );
    assert_eq!(result.history.fields.len(), 1);
    assert_eq!(
        result.history.fields.first().map(|change| change.field),
        Some(field(2)?),
    );
    assert_eq!(
        result.history.comparability,
        inventory_assessment::history::h01::Comparability::Comparable,
    );
    assert!(!result.history.fields.iter().any(|change| {
        change.field == detail
            && matches!(
                change.change,
                Change::Removed(_) | Change::UncertainRemoval(_),
            )
    }));
    Ok(())
}

#[test]
fn missing_details_are_unknown_after_a_valid_consumer_result() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let detail = field(3)?;
    let prior_rows = [observation(4, Some("m7i.large"), None)?];
    let current_rows = [observation(8, Some("m7i.xlarge"), None)?];
    let missing_rows = [observation(8, None, None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;
    let missing = snapshot(&catalog, &missing_rows, Completeness::Partial)?;
    let prior_envelope = captured(&catalog, &prior, 100)?;
    let current_envelope = captured(&catalog, &current, 200)?;
    let successful = compare_configuration(&prior_envelope, &current_envelope)?;
    assert_eq!(successful.tags, TagComparison::Unknown);
    assert_eq!(
        successful.fields,
        vec![
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: field(2)?,
                prior: Value::Int(4),
                current: Value::Int(8),
            },
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: detail,
                prior: Value::Text("m7i.large".to_owned()),
                current: Value::Text("m7i.xlarge".to_owned()),
            },
        ]
    );
    let missing_envelope = captured(&catalog, &missing, 300)?;
    let adverse = compare_configuration(&prior_envelope, &missing_envelope)?;
    assert_adverse_result(&adverse, detail)?;
    Ok(())
}

#[test]
fn recovered_detail_produces_fresh_configuration_result() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let prior_rows = [observation(4, Some("m7i.large"), None)?];
    let recovered_rows = [observation(8, Some("m7i.xlarge"), None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let recovered = snapshot(&catalog, &recovered_rows, Completeness::Complete)?;
    let prior_envelope = captured(&catalog, &prior, 100)?;
    let recovered_envelope = captured(&catalog, &recovered, 200)?;
    let result = compare_configuration(&prior_envelope, &recovered_envelope)?;
    assert_eq!(
        result.fields,
        vec![
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: field(2)?,
                prior: Value::Int(4),
                current: Value::Int(8),
            },
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: field(3)?,
                prior: Value::Text("m7i.large".to_owned()),
                current: Value::Text("m7i.xlarge".to_owned()),
            },
        ]
    );
    Ok(())
}

#[test]
fn unavailable_absent_detail_is_unknown_not_unchanged() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let prior_rows = [observation(4, None, None)?];
    let current_rows = [observation(8, None, None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Partial)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Partial)?;

    let result = compare_covered_fields(&prior, &current, &catalog, &catalog)?;
    assert_eq!(
        result.fields,
        vec![
            CoveredFieldChange::Changed {
                subject: support::key("i-current")?,
                field: field(2)?,
                prior: Value::Int(4),
                current: Value::Int(8),
            },
            CoveredFieldChange::Unknown {
                subject: support::key("i-current")?,
                field: field(3)?,
            },
        ],
    );
    assert_eq!(
        result.history.fields,
        vec![inventory_assessment::history::h01::FieldChange {
            resource: support::key("i-current")?,
            field: field(2)?,
            change: Change::Changed(semantic_int(4)?, semantic_int(8)?),
        }]
    );
    assert_eq!(
        result.history.comparability,
        inventory_assessment::history::h01::Comparability::Comparable,
    );
    Ok(())
}

#[test]
fn fully_covered_field_presence_changes_are_typed_and_canonical() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let size = field(2)?;
    let prior_rows = [observation(4, None, Some(size))?];
    let current_rows = [observation(4, Some("new-detail"), Some(size))?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;

    let added = compare_covered_fields(&prior, &current, &catalog, &catalog)?;
    assert_eq!(
        added.fields,
        vec![CoveredFieldChange::Added {
            subject: support::key("i-current")?,
            field: field(3)?,
            current: Value::Text("new-detail".to_owned()),
        }]
    );
    let removed = compare_covered_fields(&current, &prior, &catalog, &catalog)?;
    assert_eq!(
        removed.fields,
        vec![CoveredFieldChange::Removed {
            subject: support::key("i-current")?,
            field: field(3)?,
            prior: Value::Text("new-detail".to_owned()),
        }]
    );
    let prior_envelope = captured(&catalog, &prior, 100)?;
    let current_envelope = captured(&catalog, &current, 200)?;
    let aggregate_added = compare_configuration(&prior_envelope, &current_envelope)?;
    assert_eq!(aggregate_added.fields, added.fields);
    assert_eq!(aggregate_added.history.fields.len(), 1);
    assert_eq!(
        aggregate_added
            .history
            .fields
            .first()
            .map(|change| change.field),
        Some(field(3)?),
    );
    let removal_prior_envelope = captured(&catalog, &current, 100)?;
    let removal_current_envelope = captured(&catalog, &prior, 200)?;
    let aggregate_removed =
        compare_configuration(&removal_prior_envelope, &removal_current_envelope)?;
    assert_eq!(aggregate_removed.fields, removed.fields);
    assert_eq!(aggregate_removed.history.fields.len(), 1);
    assert_eq!(
        aggregate_removed
            .history
            .fields
            .first()
            .map(|change| change.field),
        Some(field(3)?),
    );
    Ok(())
}

#[test]
fn observation_reordering_preserves_canonical_field_deltas() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let excluded = None;
    let prior_rows = [
        observation_for("i-a", 4, Some("small"), excluded)?,
        observation_for("i-b", 8, Some("medium"), excluded)?,
    ];
    let current_rows = [
        observation_for("i-a", 16, Some("large"), excluded)?,
        observation_for("i-b", 32, Some("xlarge"), excluded)?,
    ];
    let reversed_prior = [
        observation_for("i-b", 8, Some("medium"), excluded)?,
        observation_for("i-a", 4, Some("small"), excluded)?,
    ];
    let reversed_current = [
        observation_for("i-b", 32, Some("xlarge"), excluded)?,
        observation_for("i-a", 16, Some("large"), excluded)?,
    ];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;
    let reversed_prior_snapshot = snapshot(&catalog, &reversed_prior, Completeness::Complete)?;
    let reversed_current_snapshot = snapshot(&catalog, &reversed_current, Completeness::Complete)?;

    let ordered = compare_covered_fields(&prior, &current, &catalog, &catalog)?;
    let reordered = compare_covered_fields(
        &reversed_prior_snapshot,
        &reversed_current_snapshot,
        &catalog,
        &catalog,
    )?;
    assert_eq!(ordered.fields, reordered.fields);
    assert_eq!(
        ordered
            .fields
            .iter()
            .map(|change| match change {
                CoveredFieldChange::Changed { subject, field, .. } => {
                    (subject.id.as_str(), field.value())
                }
                _ => ("", 0),
            })
            .collect::<Vec<_>>(),
        vec![("i-a", 2), ("i-a", 3), ("i-b", 2), ("i-b", 3)]
    );
    Ok(())
}

#[test]
fn backward_capture_time_is_rejected() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let rows = [observation(8, Some("m7i.large"), None)?];
    let prior = snapshot(&catalog, &rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &rows, Completeness::Complete)?;
    let prior_envelope = ConfigurationSnapshot {
        snapshot: &prior,
        captured_at: EpochMillis::new(200)?,
        tags: &[],
        catalog: &catalog,
    };
    let current_envelope = ConfigurationSnapshot {
        snapshot: &current,
        captured_at: EpochMillis::new(199)?,
        tags: &[],
        catalog: &catalog,
    };

    assert!(matches!(
        compare_configuration_snapshots(&prior_envelope, &current_envelope, &BTreeSet::new()),
        Err(inventory_assessment::history::h03::ConfigurationComparisonError::CaptureTimeOrder)
    ));
    Ok(())
}

#[test]
fn tag_order_only_change_preserves_configuration_and_tag_results() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let prior_rows = [observation(8, Some("m7i.large"), None)?];
    let current_rows = [observation(8, Some("m7i.large"), None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;
    let resource = support::key("i-current")?;
    let prior_tags = [TagObservation::new(
        resource.clone(),
        TagCoverage::Complete,
        vec![Tag::new("Name", "web")?, Tag::new("Owner", "ops")?],
    )?];
    let current_tags = [TagObservation::new(
        resource,
        TagCoverage::Complete,
        vec![Tag::new("Owner", "ops")?, Tag::new("Name", "web")?],
    )?];
    let prior_envelope = ConfigurationSnapshot {
        snapshot: &prior,
        captured_at: EpochMillis::new(100)?,
        tags: &prior_tags,
        catalog: &catalog,
    };
    let current_envelope = ConfigurationSnapshot {
        snapshot: &current,
        captured_at: EpochMillis::new(100)?,
        tags: &current_tags,
        catalog: &catalog,
    };

    let result =
        compare_configuration_snapshots(&prior_envelope, &current_envelope, &BTreeSet::new())?;

    assert!(result.fields.is_empty());
    assert_eq!(result.tags, TagComparison::Comparable(Vec::new()));
    assert_eq!(
        result.history.comparability,
        inventory_assessment::history::h01::Comparability::Comparable
    );

    let partial_tags = [TagObservation::new(
        support::key("i-current")?,
        TagCoverage::Partial,
        Vec::new(),
    )?];
    let incomplete = compare_configuration_snapshots(
        &prior_envelope,
        &ConfigurationSnapshot {
            tags: &partial_tags,
            ..current_envelope
        },
        &BTreeSet::new(),
    )?;
    assert_eq!(incomplete.fields, result.fields);
    assert_eq!(incomplete.tags, TagComparison::Unknown);
    Ok(())
}

#[test]
fn missing_tag_observation_is_unknown_not_removal() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let rows = [observation(8, Some("m7i.large"), None)?];
    let prior = snapshot(&catalog, &rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &rows, Completeness::Complete)?;
    let resource = support::key("i-current")?;
    let prior_tags = [TagObservation::new(
        resource,
        TagCoverage::Complete,
        vec![Tag::new("Name", "web")?],
    )?];
    let prior_envelope = captured(&catalog, &prior, 100)?;
    let current_envelope = captured(&catalog, &current, 200)?;

    let result = compare_configuration_snapshots(
        &ConfigurationSnapshot {
            tags: &prior_tags,
            ..prior_envelope
        },
        &current_envelope,
        &BTreeSet::new(),
    )?;

    assert!(result.fields.is_empty());
    assert_eq!(result.tags, TagComparison::Unknown);
    assert!(result.history.fields.is_empty());
    Ok(())
}

#[test]
fn capture_time_only_change_preserves_typed_configuration_result() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let rows = [observation(8, Some("m7i.large"), None)?];
    let prior = snapshot(&catalog, &rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &rows, Completeness::Complete)?;
    let prior_envelope = ConfigurationSnapshot {
        snapshot: &prior,
        captured_at: EpochMillis::new(100)?,
        tags: &[],
        catalog: &catalog,
    };
    let current_envelope = ConfigurationSnapshot {
        snapshot: &current,
        captured_at: EpochMillis::new(200)?,
        tags: &[],
        catalog: &catalog,
    };
    let result =
        compare_configuration_snapshots(&prior_envelope, &current_envelope, &BTreeSet::new())?;

    assert!(result.fields.is_empty());
    assert!(result.history.fields.is_empty());
    assert_eq!(result.tags, TagComparison::Unknown);
    let equal_time = ConfigurationSnapshot {
        snapshot: &current,
        captured_at: EpochMillis::new(200)?,
        tags: &[],
        catalog: &catalog,
    };
    let earlier_time = ConfigurationSnapshot {
        snapshot: &prior,
        captured_at: EpochMillis::new(150)?,
        tags: &[],
        catalog: &catalog,
    };
    assert!(
        compare_configuration_snapshots(&current_envelope, &equal_time, &BTreeSet::new()).is_ok()
    );
    assert!(matches!(
        compare_configuration_snapshots(&equal_time, &earlier_time, &BTreeSet::new()),
        Err(inventory_assessment::history::h03::ConfigurationComparisonError::CaptureTimeOrder)
    ));
    Ok(())
}

#[test]
fn exclusion_coverage_transition_is_unknown_not_removed() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let prior_rows = [observation(4, Some("m7i.large"), Some(field(3)?))?];
    let current_rows = [observation(4, None, None)?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;

    let result = compare_covered_fields(&prior, &current, &catalog, &catalog)?;
    assert_eq!(
        result.fields,
        vec![CoveredFieldChange::Unknown {
            subject: support::key("i-current")?,
            field: field(3)?,
        }]
    );
    let detail = field(3)?;
    assert!(!result.history.fields.iter().any(|change| {
        change.field == detail
            && matches!(
                change.change,
                Change::Removed(_) | Change::UncertainRemoval(_)
            )
    }));
    Ok(())
}

#[test]
fn excluded_field_changes_do_not_publish_typed_deltas() -> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let size = field(2)?;
    let prior_rows = [observation(4, Some("same"), Some(size))?];
    let current_rows = [observation(8, Some("same"), Some(size))?];
    let prior = snapshot(&catalog, &prior_rows, Completeness::Complete)?;
    let current = snapshot(&catalog, &current_rows, Completeness::Complete)?;

    let result = compare_covered_fields(&prior, &current, &catalog, &catalog)?;
    assert!(result.fields.is_empty());
    Ok(())
}

fn semantic_text(
    value: &str,
) -> Result<inventory_assessment::history::h01::SemanticValue, Box<dyn Error>> {
    let digest = selected_content_hash(ValueRef::Text(value))?;
    Ok(inventory_assessment::history::h01::SemanticValue {
        kind: ValueKind::Text,
        fingerprint: *digest.as_bytes(),
    })
}

fn snapshot_with_edges<'a>(
    catalog: &RuntimeCatalog<'_>,
    observations: &'a [Observation],
    edges: &'a [Edge],
    edge_completeness: Completeness,
) -> Result<Snapshot<'a>, Box<dyn Error>> {
    Ok(support::snapshot(
        Partition::Aws,
        catalog,
        BTreeSet::from([support::scope()?]),
        ScopeOutcome::Complete,
        observations,
        edges,
        Completeness::Complete,
        BTreeMap::from([(field(2)?, Completeness::Complete)]),
        edge_completeness,
    )?)
}

#[test]
fn missing_required_detail_clears_success_and_does_not_publish_partial_results()
-> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let size_field = field(2)?;
    let detail_field = field(3)?;
    let base_rows = [observation(4, Some("before"), None)?];
    let valid_rows = [observation(8, Some("after"), None)?];
    let missing_detail_rows = [observation(8, None, None)?];
    let base = snapshot(&catalog, &base_rows, Completeness::Complete)?;
    let valid_head = snapshot(&catalog, &valid_rows, Completeness::Complete)?;
    let missing_detail_head = snapshot(&catalog, &missing_detail_rows, Completeness::Complete)?;
    let base_tags = [TagObservation::new(
        support::key("i-current")?,
        TagCoverage::Complete,
        vec![Tag::new("environment", "before")?],
    )?];
    let valid_tags = [TagObservation::new(
        support::key("i-current")?,
        TagCoverage::Complete,
        vec![Tag::new("environment", "after")?],
    )?];
    let required = BTreeSet::from([size_field, detail_field]);
    let accepted = compare_configuration_snapshots(
        &ConfigurationSnapshot {
            snapshot: &base,
            captured_at: EpochMillis::new(100)?,
            tags: &base_tags,
            catalog: &catalog,
        },
        &ConfigurationSnapshot {
            snapshot: &valid_head,
            captured_at: EpochMillis::new(200)?,
            tags: &valid_tags,
            catalog: &catalog,
        },
        &required,
    )?;
    assert_eq!(accepted.history.comparability, Comparability::Comparable);
    assert_eq!(
        accepted.history.fields,
        vec![
            FieldChange {
                resource: support::key("i-current")?,
                field: size_field,
                change: Change::Changed(semantic_int(4)?, semantic_int(8)?),
            },
            FieldChange {
                resource: support::key("i-current")?,
                field: detail_field,
                change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
            },
        ]
    );
    assert_eq!(
        accepted.tags,
        TagComparison::Comparable(vec![TagChange {
            resource: support::key("i-current")?,
            change: Change::Changed(
                Tag::new("environment", "before")?,
                Tag::new("environment", "after")?,
            ),
        }])
    );

    let rejected = compare_configuration_snapshots(
        &ConfigurationSnapshot {
            snapshot: &base,
            captured_at: EpochMillis::new(100)?,
            tags: &base_tags,
            catalog: &catalog,
        },
        &ConfigurationSnapshot {
            snapshot: &missing_detail_head,
            captured_at: EpochMillis::new(200)?,
            tags: &valid_tags,
            catalog: &catalog,
        },
        &required,
    )?;
    assert_eq!(
        rejected.history.comparability,
        Comparability::Incompatible(IdentityMismatch::SnapshotCompleteness)
    );
    assert!(rejected.history.resources.is_empty());
    assert!(rejected.history.fields.is_empty());
    assert!(rejected.history.edges.is_empty());
    assert!(rejected.fields.is_empty());
    assert_eq!(
        rejected.tags,
        TagComparison::Incompatible(IdentityMismatch::SnapshotCompleteness)
    );
    Ok(())
}

#[test]
fn configuration_history_publishes_edge_deltas_only_with_complete_edge_evidence()
-> Result<(), Box<dyn Error>> {
    let catalog = support::catalog()?;
    let required = BTreeSet::from([field(2)?]);
    let base_rows = [observation(4, None, None)?];
    let head_rows = [observation(8, None, None)?];
    let base_key = support::key("i-current")?;
    let base_edge = Edge {
        from: base_key.clone(),
        to: support::key("i-old")?,
        relation: inventory_core::inventory::Relation::parse("attached-to")?,
        source: EdgeSource::Model,
    };
    let head_edge = Edge {
        from: base_key,
        to: support::key("i-new")?,
        relation: inventory_core::inventory::Relation::parse("attached-to")?,
        source: EdgeSource::Model,
    };
    let base_edges = [base_edge.clone()];
    let head_edges = [head_edge.clone()];
    let empty_edges: [Edge; 0] = [];
    let base = snapshot_with_edges(&catalog, &base_rows, &base_edges, Completeness::Complete)?;
    let head_complete =
        snapshot_with_edges(&catalog, &head_rows, &head_edges, Completeness::Complete)?;
    let head_unavailable = snapshot_with_edges(
        &catalog,
        &head_rows,
        &empty_edges,
        Completeness::Unavailable,
    )?;
    let complete = compare_configuration_snapshots(
        &ConfigurationSnapshot {
            snapshot: &base,
            captured_at: EpochMillis::new(100)?,
            tags: &[],
            catalog: &catalog,
        },
        &ConfigurationSnapshot {
            snapshot: &head_complete,
            captured_at: EpochMillis::new(200)?,
            tags: &[],
            catalog: &catalog,
        },
        &required,
    )?;
    assert_eq!(complete.history.comparability, Comparability::Comparable);
    assert_eq!(
        complete.history.edges,
        vec![Change::Removed(base_edge), Change::Added(head_edge)]
    );

    let unavailable = compare_configuration_snapshots(
        &ConfigurationSnapshot {
            snapshot: &base,
            captured_at: EpochMillis::new(100)?,
            tags: &[],
            catalog: &catalog,
        },
        &ConfigurationSnapshot {
            snapshot: &head_unavailable,
            captured_at: EpochMillis::new(200)?,
            tags: &[],
            catalog: &catalog,
        },
        &required,
    )?;
    assert_eq!(unavailable.history.comparability, Comparability::Comparable);
    assert!(unavailable.history.edges.is_empty());
    Ok(())
}
