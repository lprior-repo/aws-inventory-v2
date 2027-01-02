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

use inventory_assessment::query::q01::{
    self, Confidence, InventoryPage, InventoryPageCursor, InventoryPageRequest, KindState,
    Provenance, QueryError, RelationError, Scope, ScopeCoverageState,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s02::SweepCompletion;
use inventory_assessment::snapshot::snap::open;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::ScopeOutcome;
use inventory_fleet_core::Partition;
use std::error::Error;
use tokio_util::sync::CancellationToken;

#[path = "aiq03_sql_defects.rs"]
mod aiq03_sql_defects;
#[path = "aiq01/fixture.rs"]
mod fixture;
#[path = "aiq01/page.rs"]
mod page_tests;
#[path = "aiq01/fixture_q01.rs"]
mod q01_fixture;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(fixture::CATALOG)?)
}

fn scope() -> Scope<'static> {
    Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("global"),
    }
}

fn page<'a>(
    snapshot: &'a inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &'a RuntimeCatalog<'_>,
    scope: Scope<'a>,
    after: Option<InventoryPageCursor<'a>>,
    limit: usize,
    cancel: &CancellationToken,
) -> Result<InventoryPage<'a>, RelationError> {
    InventoryPage::query(
        snapshot,
        catalog,
        InventoryPageRequest {
            scope,
            after,
            limit,
        },
        cancel,
    )
}

#[test]
fn empty_results_expose_scope_coverage_and_successful_replay() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let cancel = CancellationToken::new();

    let complete_bytes = q01_fixture::snapshot(&catalog, 200, &[], &[], &[])?;
    let complete_snapshot = open(&identity, &complete_bytes)?;
    let complete = q01::query(&complete_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert!(complete.resources().is_empty());
    assert_eq!(complete.coverage(), ScopeCoverageState::Complete);
    let complete_page = page(&complete_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert_eq!(complete_page.rows().count(), 0);
    assert_eq!(complete_page.coverage(), ScopeCoverageState::Complete);

    let partial_bytes =
        q01_fixture::snapshot_with_records_complete(&catalog, 200, &[], &[], &[], false)?;
    let partial_snapshot = open(&identity, &partial_bytes)?;
    let partial = q01::query(&partial_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert!(partial.resources().is_empty());
    assert_eq!(partial.coverage(), ScopeCoverageState::Partial);
    let partial_page = page(&partial_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert_eq!(partial_page.rows().count(), 0);
    assert_eq!(partial_page.coverage(), ScopeCoverageState::Partial);

    let partial_scope_bytes = q01_fixture::snapshot_with_scope_coverage(
        &catalog,
        200,
        &[],
        &[],
        &[],
        true,
        SweepCompletion::Incomplete,
        Some(ScopeOutcome::Partial),
    )?;
    let partial_scope_snapshot = open(&identity, &partial_scope_bytes)?;
    let partial_scope = q01::query(
        &partial_scope_snapshot,
        &catalog,
        scope(),
        None,
        10,
        &cancel,
    )?;
    assert!(partial_scope.resources().is_empty());
    assert_eq!(partial_scope.coverage(), ScopeCoverageState::Partial);

    let interrupted_bytes = q01_fixture::snapshot_with_scope_coverage(
        &catalog,
        200,
        &[],
        &[],
        &[],
        true,
        SweepCompletion::Incomplete,
        Some(ScopeOutcome::Complete),
    )?;
    let interrupted = open(&identity, &interrupted_bytes)?;
    let relation = q01::query(&interrupted, &catalog, scope(), None, 10, &cancel)?;
    assert!(relation.resources().is_empty());
    assert_eq!(relation.coverage(), ScopeCoverageState::Partial);

    let missing_bytes = q01_fixture::snapshot_with_scope_coverage(
        &catalog,
        200,
        &[],
        &[],
        &[],
        true,
        SweepCompletion::Incomplete,
        None,
    )?;
    let missing_snapshot = open(&identity, &missing_bytes)?;
    let missing = q01::query(&missing_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert!(missing.resources().is_empty());
    assert_eq!(missing.coverage(), ScopeCoverageState::Uncovered);

    let replay_bytes = q01_fixture::snapshot(&catalog, 201, &[], &[], &[])?;
    let replay_snapshot = open(&identity, &replay_bytes)?;
    let replay = q01::query(&replay_snapshot, &catalog, scope(), None, 10, &cancel)?;
    assert!(replay.resources().is_empty());
    assert_eq!(replay.coverage(), ScopeCoverageState::Complete);

    let outside_scope = Scope {
        account: Some("210987654321"),
        ..scope()
    };
    let uncovered = q01::query(
        &complete_snapshot,
        &catalog,
        outside_scope,
        None,
        10,
        &cancel,
    )?;
    assert!(uncovered.resources().is_empty());
    assert_eq!(uncovered.coverage(), ScopeCoverageState::Uncovered);
    Ok(())
}

#[test]
fn same_name_rows_keep_distinct_identities_and_future_evidence_is_not_current() -> TestResult {
    let catalog = catalog()?;
    let name = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-a",
            record: &name,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-b",
            record: &name,
        },
    ];
    let histories = [
        fixture::HistorySpec {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-a",
            first_seen: 100,
            last_changed: 150,
            provenance: "fixture-observation",
            content_hash: None,
        },
        fixture::HistorySpec {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-b",
            first_seen: 100,
            last_changed: 201,
            provenance: "future-observation",
            content_hash: None,
        },
    ];
    let tags = [
        fixture::TagSpec {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-a",
            observed_at_ms: 150,
            key: "owner",
            value: "team-a",
        },
        fixture::TagSpec {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-b",
            observed_at_ms: 201,
            key: "owner",
            value: "team-b",
        },
    ];
    let bytes = q01_fixture::snapshot(&catalog, 200, &rows, &histories, &tags)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let relation = q01::query(
        &snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;

    assert_eq!(relation.as_of_ms, 200);
    assert_eq!(relation.scope, scope());
    assert!(relation.tags().iter().all(|tag| tag.key == "owner"));
    assert_eq!(relation.resources().len(), 2);
    assert_eq!(relation.scope.partition, "aws");
    assert_eq!(relation.scope.account, Some("123456789012"));
    assert_eq!(relation.scope.region, Some("global"));
    let first = relation
        .resources()
        .first()
        .ok_or("first resource missing")?;
    let second = relation
        .resources()
        .get(1)
        .ok_or("second resource missing")?;
    assert_eq!(first.scope.partition, "aws");
    assert_eq!(first.scope.account, Some("123456789012"));
    assert_eq!(first.scope.region, Some("global"));
    assert_eq!(first.display_name, Some("shared-name"));
    assert_eq!(first.identity.account, "123456789012");
    assert_eq!(first.identity.region, "global");
    assert_eq!(
        first.identity.kind,
        KindState::Known(q01_fixture::KNOWN_KIND)
    );
    assert_eq!(first.identity.id, "i-a");
    assert_eq!(first.confidence, Confidence::Verified);
    assert_eq!(second.scope.partition, "aws");
    assert_eq!(second.scope.account, Some("123456789012"));
    assert_eq!(second.scope.region, Some("global"));
    assert_eq!(second.display_name, Some("shared-name"));
    assert_eq!(second.identity.account, "123456789012");
    assert_eq!(second.identity.region, "global");
    assert_eq!(
        second.identity.kind,
        KindState::Known(q01_fixture::KNOWN_KIND)
    );
    assert_eq!(second.identity.id, "i-b");
    assert_ne!(first.identity, second.identity);
    assert_eq!(
        relation.tags_for(first),
        Some(
            &[q01::Tag {
                key: "owner",
                value: "team-a"
            }][..]
        )
    );
    assert!(
        relation
            .tags_for(second)
            .ok_or("second resource tags missing")?
            .is_empty()
    );
    assert_eq!(relation.tags().len(), 1);
    assert_eq!(relation.provenance().len(), 2);
    assert_eq!(
        relation
            .provenance_for(first)
            .ok_or("first resource provenance missing")?
            .len(),
        2
    );
    assert_eq!(
        relation
            .provenance_for(second)
            .ok_or("second resource provenance missing")?
            .len(),
        0
    );
    let expected_hash = name.content_hash(&inventory_core::record::Exclusions::none())?;
    assert!(
        relation
            .provenance_for(first)
            .ok_or("first resource provenance missing")?
            .iter()
            .any(|provenance| matches!(
                provenance,
                Provenance::ObservationHistory {
                    source: "fixture-observation",
                    content_hash,
                    first_seen: 100,
                    last_changed: 150,
                } if **content_hash == *expected_hash.as_bytes()
            ))
    );
    assert_eq!(
        relation
            .provenance_for(first)
            .ok_or("first resource provenance missing")?
            .len(),
        2
    );
    let detached = first.clone();
    assert!(relation.tags_for(&detached).is_none());
    assert!(relation.provenance_for(&detached).is_none());
    let repeated = q01::query(
        &snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;
    let repeated_first = repeated
        .resources()
        .first()
        .ok_or("repeated resource missing")?;
    assert!(relation.tags_for(repeated_first).is_none());
    assert!(relation.provenance_for(repeated_first).is_none());
    assert!(
        relation
            .provenance_for(first)
            .ok_or("first resource tag provenance missing")?
            .iter()
            .any(|provenance| matches!(
                provenance,
                Provenance::TagHistory {
                    observed_at_ms: 150,
                    ..
                }
            ))
    );
    Ok(())
}

#[test]
fn unknown_kind_after_a_valid_query_keeps_provenance_without_invented_fields() -> TestResult {
    let catalog = catalog()?;
    let known_record =
        q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let valid_rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-valid",
        record: &known_record,
    }];
    let valid_bytes = q01_fixture::snapshot(&catalog, 200, &valid_rows, &[], &[])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let valid_snapshot = open(&identity, &valid_bytes)?;
    let valid = q01::query(
        &valid_snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;
    assert_eq!(valid.resources().len(), 1);
    assert_eq!(valid.resources()[0].confidence, Confidence::Unknown);
    assert_eq!(valid.scope, scope());
    assert_eq!(valid.resources()[0].scope, scope());

    let unknown_rows = [fixture::InventoryRow {
        kind: "vendor::new::resource",
        id: "opaque-1",
        record: &known_record,
    }];
    let unknown_history = [fixture::HistorySpec {
        kind: "vendor::new::resource",
        id: "opaque-1",
        first_seen: 100,
        last_changed: 150,
        provenance: "opaque-observation",
        content_hash: None,
    }];
    let unknown_bytes = q01_fixture::snapshot(&catalog, 200, &unknown_rows, &unknown_history, &[])?;
    let unknown_snapshot = open(&identity, &unknown_bytes)?;
    let unknown = q01::query(
        &unknown_snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;

    assert_eq!(unknown.resources().len(), 1);
    assert_eq!(unknown.scope, scope());

    let row = unknown
        .resources()
        .first()
        .ok_or("unknown resource missing")?;
    assert_eq!(row.scope, scope());
    assert!(matches!(
        row.identity.kind,
        KindState::Unknown("vendor::new::resource")
    ));
    assert_eq!(row.identity.id, "opaque-1");
    assert_eq!(row.identity.account, "123456789012");
    assert_eq!(row.identity.region, "global");
    assert_eq!(row.display_name, None);
    assert_eq!(row.schema, None);
    assert_eq!(row.confidence, Confidence::Unknown);
    assert!(
        unknown
            .tags_for(row)
            .ok_or("unknown resource tags missing")?
            .is_empty()
    );
    assert_eq!(row.tag_coverage, None);
    assert_eq!(row.tag_source, None);
    assert_eq!(row.tag_observed_at_ms, None);
    assert_eq!(row.tag_last_complete_at_ms, None);
    assert!(
        unknown
            .provenance_for(row)
            .ok_or("unknown resource provenance missing")?
            .iter()
            .any(|provenance| matches!(
                provenance,
                Provenance::ObservationHistory {
                    source: "opaque-observation",
                    first_seen: 100,
                    last_changed: 150,
                    ..
                }
            ))
    );
    Ok(())
}

#[test]
fn incomplete_records_remain_partial_until_a_complete_snapshot_recovers() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-partial",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-partial",
        first_seen: 100,
        last_changed: 150,
        provenance: "matching-observation",
        content_hash: None,
    }];
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let incomplete_bytes =
        q01_fixture::snapshot_with_records_complete(&catalog, 200, &rows, &history, &[], false)?;
    let incomplete_snapshot = open(&identity, &incomplete_bytes)?;
    let incomplete = q01::query(
        &incomplete_snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;
    let partial = incomplete
        .resources()
        .first()
        .ok_or("partial resource missing")?;
    assert_eq!(partial.confidence, Confidence::Partial);
    assert_eq!(incomplete.coverage(), ScopeCoverageState::Partial);
    assert!(
        incomplete
            .provenance_for(partial)
            .ok_or("partial resource provenance missing")?
            .iter()
            .any(|provenance| matches!(
                provenance,
                Provenance::ObservationHistory {
                    source: "matching-observation",
                    first_seen: 100,
                    last_changed: 150,
                    ..
                }
            ))
    );

    let recovered_bytes = q01_fixture::snapshot(&catalog, 200, &rows, &history, &[])?;
    let recovered_snapshot = open(&identity, &recovered_bytes)?;
    let recovered = q01::query(
        &recovered_snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;
    let verified = recovered
        .resources()
        .first()
        .ok_or("recovered resource missing")?;
    assert_eq!(verified.confidence, Confidence::Verified);
    assert_eq!(recovered.coverage(), ScopeCoverageState::Complete);
    assert!(
        recovered
            .provenance_for(verified)
            .ok_or("recovered resource provenance missing")?
            .iter()
            .any(|provenance| matches!(
                provenance,
                Provenance::ObservationHistory {
                    source: "matching-observation",
                    first_seen: 100,
                    last_changed: 150,
                    ..
                }
            ))
    );
    Ok(())
}

#[test]
fn mismatched_observation_hash_is_not_projected_as_verified_evidence() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-stale",
        record: &record,
    }];
    let mut stale_hash = *record
        .content_hash(&inventory_core::record::Exclusions::none())?
        .as_bytes();
    stale_hash[0] ^= 1;
    let histories = [fixture::HistorySpec {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-stale",
        first_seen: 100,
        last_changed: 150,
        provenance: "stale-observation",
        content_hash: Some(&stale_hash),
    }];
    let bytes = q01_fixture::snapshot(&catalog, 200, &rows, &histories, &[])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let relation = q01::query(
        &snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;

    let row = relation.resources().first().ok_or("resource missing")?;
    assert_eq!(row.confidence, Confidence::Unknown);
    assert!(
        relation
            .provenance_for(row)
            .ok_or("resource provenance missing")?
            .iter()
            .all(|provenance| !matches!(provenance, Provenance::ObservationHistory { .. }))
    );
    assert_eq!(relation.scope, scope());
    assert_eq!(row.scope, scope());
    Ok(())
}

#[test]
fn unknown_kind_without_a_matching_observation_hash_has_no_provenance() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: "vendor::new::resource",
        id: "opaque-stale",
        record: &record,
    }];
    let mut stale_hash = *record
        .content_hash(&inventory_core::record::Exclusions::none())?
        .as_bytes();
    stale_hash[0] ^= 1;
    let histories = [fixture::HistorySpec {
        kind: "vendor::new::resource",
        id: "opaque-stale",
        first_seen: 100,
        last_changed: 150,
        provenance: "stale-opaque-observation",
        content_hash: Some(&stale_hash),
    }];
    let bytes = q01_fixture::snapshot(&catalog, 200, &rows, &histories, &[])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let relation = q01::query(
        &snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;

    let row = relation.resources().first().ok_or("resource missing")?;
    assert!(matches!(
        row.identity.kind,
        KindState::Unknown("vendor::new::resource")
    ));
    assert_eq!(row.confidence, Confidence::Unknown);
    assert!(
        relation
            .provenance_for(row)
            .ok_or("resource provenance missing")?
            .is_empty()
    );
    Ok(())
}

fn assert_inventory_page_rejection_recovery(
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    cancel: &CancellationToken,
) -> TestResult {
    let first = page(snapshot, catalog, scope(), None, 1, cancel)?;
    let row = first.rows().next().ok_or("page row missing")??;
    assert_eq!(row.identity.id, "i-a");
    assert_eq!(row.display_name, Some("shared-name"));
    assert_eq!(first.as_of_ms(), 200);
    assert_eq!(first.coverage(), ScopeCoverageState::Complete);
    assert_invalid_inventory_page_requests(snapshot, catalog, cancel)?;
    let recovered = page(snapshot, catalog, scope(), None, 1, cancel)?;
    let next_row = recovered
        .rows()
        .next()
        .ok_or("recovered page row missing")??;
    assert_eq!(next_row.identity.id, "i-a");
    assert_eq!(next_row.display_name, Some("shared-name"));
    assert_eq!(recovered.as_of_ms(), 200);
    Ok(())
}

fn assert_invalid_inventory_page_requests(
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    cancel: &CancellationToken,
) -> TestResult {
    assert_eq!(
        page(snapshot, catalog, scope(), None, 0, cancel).map(|_| ()),
        Err(RelationError::Query(QueryError::InvalidLimit))
    );
    let invalid_scope = Scope {
        region: Some("invalid-region"),
        ..scope()
    };
    assert_eq!(
        page(snapshot, catalog, invalid_scope, None, 1, cancel).map(|_| ()),
        Err(RelationError::Query(QueryError::InvalidScope))
    );
    Ok(())
}

#[test]
fn rejects_public_invalid_limit_and_scope() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-a",
        record: &record,
    }];
    let bytes = q01_fixture::snapshot(&catalog, 200, &rows, &[], &[])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    assert_inventory_page_rejection_recovery(&snapshot, &catalog, &cancel)?;

    let before_rejection = q01::query(&snapshot, &catalog, scope(), None, 1, &cancel)?;
    assert_eq!(before_rejection.resources().len(), 1);
    assert_eq!(before_rejection.resources()[0].identity.id, "i-a");
    assert_eq!(
        before_rejection.resources()[0].display_name,
        Some("shared-name")
    );
    assert_eq!(
        q01::query(&snapshot, &catalog, scope(), None, 0, &cancel),
        Err(RelationError::Query(QueryError::InvalidLimit))
    );
    assert_eq!(
        q01::query(
            &snapshot,
            &catalog,
            scope(),
            None,
            q01::MAX_PAGE_SIZE + 1,
            &cancel
        ),
        Err(RelationError::Query(QueryError::InvalidLimit))
    );
    assert_eq!(
        q01::query(
            &snapshot,
            &catalog,
            Scope {
                region: Some("invalid-region"),
                ..scope()
            },
            None,
            10,
            &cancel,
        ),
        Err(RelationError::Query(QueryError::InvalidScope))
    );
    assert_eq!(before_rejection.resources().len(), 1);
    assert_eq!(before_rejection.resources()[0].identity.id, "i-a");
    let recovered = q01::query(
        &snapshot,
        &catalog,
        scope(),
        None,
        q01::MAX_PAGE_SIZE,
        &cancel,
    )?;
    assert_eq!(recovered.resources().len(), 1);
    assert_eq!(recovered.resources()[0].identity.id, "i-a");
    assert_eq!(recovered.resources()[0].display_name, Some("shared-name"));
    Ok(())
}

#[test]
fn cancellation_returns_no_relation() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "i-a",
        record: &record,
    }];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", "global")])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    cancel.cancel();

    assert_eq!(
        q01::query(&snapshot, &catalog, scope(), None, 10, &cancel),
        Err(RelationError::Cancelled)
    );
    Ok(())
}

#[test]
fn pagination_cursor_distinguishes_resources_with_identical_names() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-a",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "i-b",
            record: &record,
        },
    ];
    let bytes = q01_fixture::snapshot(&catalog, 200, &rows, &[], &[])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    let first_page = q01::query(&snapshot, &catalog, scope(), None, 1, &cancel)?;
    let first = first_page
        .resources()
        .first()
        .ok_or("first page resource missing")?;
    assert_eq!(first.identity.id, "i-a");
    assert_eq!(
        first.key.provider(),
        inventory_assessment::cloud::CloudProvider::Aws
    );
    assert_eq!(first.key.partition(), Partition::Aws);
    let typed_key = inventory_assessment::cloud::key_from_parts(
        Some("aws"),
        first.identity.account,
        first.identity.region,
        match first.identity.kind {
            KindState::Known(kind) | KindState::Unknown(kind) => kind,
        },
        first.identity.id,
    )?;
    assert_eq!(first.key.scope(), typed_key.scope());
    assert_eq!(first.key.location(), typed_key.location());
    assert_eq!(first.key.kind(), typed_key.kind());
    assert_eq!(first.key.id(), typed_key.id());
    assert_eq!(
        typed_key.provider(),
        inventory_assessment::cloud::CloudProvider::Aws
    );
    assert_eq!(typed_key.partition(), Some(Partition::Aws));
    assert_eq!(first.key.location(), first.identity.region);
    assert_eq!(first.key.id(), first.identity.id);
    assert_eq!(first.display_name, Some("shared-name"));
    assert_eq!(first_page.resources().len(), 1);
    assert_eq!(first_page.next.ok_or("next cursor missing")?.id, "i-a");

    let second_page = q01::query(&snapshot, &catalog, scope(), first_page.next, 1, &cancel)?;
    let second = second_page
        .resources()
        .first()
        .ok_or("second page resource missing")?;
    assert_eq!(second.identity.id, "i-b");
    assert_eq!(second.display_name, Some("shared-name"));
    assert_ne!(first.identity, second.identity);
    assert_eq!(second_page.resources().len(), 1);
    assert_eq!(second_page.next, None);
    Ok(())
}
