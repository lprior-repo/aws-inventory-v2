use super::fixture;
use super::q01_fixture;
use super::{TestResult, catalog, page, scope};
use inventory_assessment::query::q01::{
    self, Confidence, KindState, Provenance, QueryError, RelationError, Scope, ScopeCoverageState,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_assessment::snapshot::snap::open;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagSource,
};
use inventory_fleet_core::Partition;
use tokio_util::sync::CancellationToken;

fn unknown_evidence_fixture(
    catalog: &RuntimeCatalog<'_>,
) -> TestResult<(Vec<u8>, Vec<u8>, [u8; 32])> {
    let record = q01_fixture::record_with_name(catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [fixture::InventoryRow {
        kind: "vendor::new::resource",
        id: "opaque-page",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: "vendor::new::resource",
        id: "opaque-page",
        first_seen: 100,
        last_changed: 150,
        provenance: "unknown-observation",
        content_hash: None,
    }];
    let tags = [fixture::TagSpec {
        kind: "vendor::new::resource",
        id: "opaque-page",
        observed_at_ms: 200,
        key: "owner",
        value: "team-a",
    }];
    let bytes = fixture::snapshot_scoped_with_evidence(
        catalog,
        200,
        &rows,
        &[("123456789012", "global")],
        &history,
        &tags,
    )?;
    let record_bytes = record.as_bytes().to_vec();
    let hash = *record
        .content_hash(&inventory_core::record::Exclusions::none())?
        .as_bytes();
    Ok((bytes, record_bytes, hash))
}

#[test]
fn page_consumer_preserves_unknown_tag_evidence_and_as_of() -> TestResult {
    use inventory_core::inventory::{TagCoverage, TagSource};

    let catalog = catalog()?;
    let (bytes, record, expected_hash) = unknown_evidence_fixture(&catalog)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let page = page(
        &snapshot,
        &catalog,
        scope(),
        None,
        10,
        &CancellationToken::new(),
    )?;
    assert_eq!(page.as_of_ms(), 200);
    assert_eq!(page.scope(), scope());
    assert_eq!(page.coverage(), ScopeCoverageState::Complete);
    let mut rows = page.rows();
    let row = rows.next().ok_or("inventory page row missing")??;
    assert!(rows.next().is_none());
    assert_eq!(row.schema.map(|schema| schema.kind().as_str()), None);
    assert_eq!(row.identity.account, "123456789012");
    assert_eq!(row.identity.region, "global");
    assert_eq!(
        row.identity.kind,
        KindState::Unknown("vendor::new::resource")
    );
    assert_eq!(row.identity.id, "opaque-page");
    assert_eq!(row.scope, scope());
    assert_eq!(row.as_of_ms, 200);
    assert_eq!(row.record, record);
    assert_eq!(row.display_name, None);
    assert_eq!(row.confidence, Confidence::Unknown);
    assert_eq!(
        row.tags,
        &[q01::Tag {
            key: "owner",
            value: "team-a"
        }]
    );
    assert_eq!(row.tag_coverage, Some(TagCoverage::Complete));
    assert_eq!(row.tag_source, Some(TagSource::Dedicated));
    assert_eq!(row.tag_observed_at_ms, Some(200));
    assert_eq!(row.tag_last_complete_at_ms, Some(200));
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
            observed_at_ms: 200,
            last_complete_at_ms: Some(200),
        }
    )));
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::ObservationHistory {
            source: "unknown-observation",
            content_hash,
            first_seen: 100,
            last_changed: 150,
        } if **content_hash == expected_hash
    )));
    Ok(())
}

fn assert_invalid_cursor(
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    scope: Scope<'_>,
    cursor: q01::InventoryPageCursor<'_>,
    cancel: &CancellationToken,
) {
    assert_eq!(
        page(snapshot, catalog, scope, Some(cursor), 1, cancel).map(|_| ()),
        Err(RelationError::Query(QueryError::InvalidCursor))
    );
}

#[test]
fn cancelled_inventory_page_recovery_preserves_scope_and_rows() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "a",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "b",
            record: &record,
        },
    ];
    let scopes = [("123456789012", "global"), ("123456789012", "global")];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    let first = page(&snapshot, &catalog, scope(), None, 1, &cancel)?;
    let first_row = first.rows().next().ok_or("first page row missing")??;
    assert_eq!(first_row.identity.id, "a");
    let cursor = first.next().ok_or("second row cursor missing")?;
    cancel.cancel();
    assert_eq!(
        page(&snapshot, &catalog, scope(), Some(cursor), 1, &cancel).map(|_| ()),
        Err(RelationError::Cancelled)
    );
    let recovered = page(
        &snapshot,
        &catalog,
        scope(),
        Some(cursor),
        1,
        &CancellationToken::new(),
    )?;
    let row = recovered
        .rows()
        .next()
        .ok_or("recovered page row missing")??;
    assert_eq!(row.identity.id, "b");
    assert_eq!(row.scope, scope());
    assert_eq!(row.as_of_ms, 200);
    assert_eq!(recovered.coverage(), ScopeCoverageState::Complete);
    assert_eq!(recovered.next(), None);
    Ok(())
}

fn cursor_fixture(catalog: &RuntimeCatalog<'_>) -> TestResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let record = q01_fixture::record_with_name(catalog, q01_fixture::KNOWN_KIND, "shared-name")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "a",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "b",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "c",
            record: &record,
        },
    ];
    let scopes = [
        ("123456789012", "global"),
        ("123456789012", "global"),
        ("210987654321", "global"),
    ];
    let bytes = fixture::snapshot_scoped(catalog, 200, &rows, &scopes)?;
    let changed_time = fixture::snapshot_scoped(catalog, 201, &rows, &scopes)?;
    let changed_rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "z",
        record: &record,
    }];
    let changed_content =
        fixture::snapshot_scoped(catalog, 200, &changed_rows, &[("123456789012", "global")])?;
    Ok((bytes, changed_time, changed_content))
}

#[test]
fn scoped_page_cursor_resumes_and_rejects_foreign_scope() -> TestResult {
    let catalog = catalog()?;
    let (bytes, _, _) = cursor_fixture(&catalog)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let selected_scope = Scope {
        account: Some("123456789012"),
        region: None,
        ..scope()
    };
    let cancel = CancellationToken::new();
    let first = page(&snapshot, &catalog, selected_scope, None, 1, &cancel)?;
    let first_row = first.rows().next().ok_or("first page row missing")??;
    assert_eq!(first_row.identity.id, "a");
    let cursor = first
        .next()
        .ok_or("second in-scope row should have cursor")?;
    cancel.cancel();
    assert_eq!(
        page(
            &snapshot,
            &catalog,
            selected_scope,
            Some(cursor),
            1,
            &cancel
        )
        .map(|_| ()),
        Err(RelationError::Cancelled)
    );
    assert_eq!(cursor.identity().id, "a");
    assert_eq!(cursor.scope(), selected_scope);
    assert_eq!(cursor.as_of_ms(), 200);
    let recovered = page(
        &snapshot,
        &catalog,
        selected_scope,
        Some(cursor),
        1,
        &CancellationToken::new(),
    )?;
    let recovered_row = recovered
        .rows()
        .next()
        .ok_or("recovered cursor row missing")??;
    assert_eq!(recovered_row.identity.id, "b");
    assert_eq!(recovered_row.scope.account, Some("123456789012"));
    assert_eq!(recovered_row.scope.region, Some("global"));
    assert_eq!(recovered_row.as_of_ms, 200);
    assert_eq!(recovered.coverage(), ScopeCoverageState::Complete);
    assert_eq!(recovered.next(), None);

    let (_, changed_time_bytes, changed_content_bytes) = cursor_fixture(&catalog)?;
    let validation_cancel = CancellationToken::new();
    let changed_time_snapshot = open(&identity, &changed_time_bytes)?;
    assert_invalid_cursor(
        &changed_time_snapshot,
        &catalog,
        selected_scope,
        cursor,
        &validation_cancel,
    );
    let changed_snapshot = open(&identity, &changed_content_bytes)?;
    assert_invalid_cursor(
        &changed_snapshot,
        &catalog,
        selected_scope,
        cursor,
        &validation_cancel,
    );
    let foreign_scope = Scope {
        account: Some("210987654321"),
        ..selected_scope
    };
    assert_invalid_cursor(
        &snapshot,
        &catalog,
        foreign_scope,
        cursor,
        &validation_cancel,
    );
    Ok(())
}

#[test]
fn catalog_mismatch_rejection_allows_fresh_inventory_page() -> TestResult {
    let catalog = catalog()?;
    let foreign_digest = [0x77; 32];
    let mismatched_bytes = q01_fixture::snapshot_with_catalog_digest(&catalog, &foreign_digest)?;
    let mismatched_identity = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &foreign_digest,
    };
    let mismatched_snapshot = open(&mismatched_identity, &mismatched_bytes)?;
    let cancel = CancellationToken::new();
    assert_eq!(
        page(&mismatched_snapshot, &catalog, scope(), None, 10, &cancel).map(|_| ()),
        Err(RelationError::Query(QueryError::CatalogMismatch))
    );

    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "recovered")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "a",
        record: &record,
    }];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", "global")])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let recovered = page(&snapshot, &catalog, scope(), None, 1, &cancel)?;
    let recovered_row = recovered
        .rows()
        .next()
        .ok_or("recovered page row missing")??;
    assert_eq!(recovered_row.identity.id, "a");
    assert_eq!(recovered_row.display_name, Some("recovered"));
    assert_eq!(recovered.as_of_ms(), 200);
    Ok(())
}

fn assert_future_tags_are_excluded(row: &q01::InventoryPageRow<'_, '_>) {
    use inventory_core::inventory::{TagCoverage, TagSource};

    assert_eq!(
        row.identity.kind,
        KindState::Unknown("vendor::future::resource")
    );
    assert_eq!(row.identity.id, "future-tag-item");
    assert_eq!(row.as_of_ms, 200);
    assert_eq!(row.confidence, Confidence::Unknown);
    assert!(row.tags.is_empty());
    assert_eq!(row.tag_coverage, None);
    assert_eq!(row.tag_source, None);
    assert_eq!(row.tag_observed_at_ms, None);
    assert_eq!(row.tag_last_complete_at_ms, None);
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::ObservationHistory {
            source: "prior-observation",
            first_seen: 100,
            last_changed: 150,
            ..
        }
    )));
    assert!(!row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
            observed_at_ms: 201,
            ..
        }
    )));
}

fn retained_tag_histories() -> TestResult<(
    TagHistory<'static>,
    TagHistory<'static>,
    TagHistory<'static>,
    TagHistory<'static>,
)> {
    use inventory_core::inventory::{TagCoverage, TagSource};

    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("global")?,
        kind: Kind::parse(q01_fixture::KNOWN_KIND)?,
        id: ResourceId::parse("retained-tag-row")?,
    };
    let complete = TagHistory::new(
        key,
        TagCoverage::Complete,
        TagSource::Inline,
        100,
        Some(100),
        vec![TagPair {
            key: "owner",
            value: "old-team",
        }],
    )?;
    let failed = complete.failed(TagSource::Dedicated, 200)?;
    let unobserved = TagHistory::new(
        failed.resource().clone(),
        TagCoverage::Unobserved,
        TagSource::Dedicated,
        200,
        Some(100),
        failed.tags().to_vec(),
    )?;
    let empty_recovery = TagHistory::new(
        failed.resource().clone(),
        TagCoverage::Complete,
        TagSource::Dedicated,
        300,
        Some(300),
        Vec::new(),
    )?;
    Ok((complete, failed, unobserved, empty_recovery))
}

fn assert_retained_tag_projection(
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
    coverage: TagCoverage,
    source: TagSource,
    as_of_ms: i64,
    last_complete_at_ms: i64,
) -> TestResult {
    let result = page(
        snapshot,
        catalog,
        scope(),
        None,
        1,
        &CancellationToken::new(),
    )?;
    let row = result.rows().next().ok_or("retained-tag row missing")??;
    assert_eq!(row.tag_coverage, Some(coverage));
    assert_eq!(row.tag_source, Some(source));
    assert_eq!(row.as_of_ms, as_of_ms);
    assert_eq!(row.tag_observed_at_ms, Some(as_of_ms));
    assert_eq!(row.tag_last_complete_at_ms, Some(last_complete_at_ms));
    if coverage != TagCoverage::Complete {
        assert!(row.tag_last_complete_at_ms < row.tag_observed_at_ms);
    }
    assert_eq!(
        row.tags,
        &[q01::Tag {
            key: "owner",
            value: "old-team"
        }]
    );
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            source: actual_source,
            coverage: actual_coverage,
            observed_at_ms,
            last_complete_at_ms: Some(actual_last_complete_at_ms),
        } if *actual_source == source
            && *actual_coverage == coverage
            && *observed_at_ms == as_of_ms
            && *actual_last_complete_at_ms == last_complete_at_ms
    )));
    Ok(())
}

fn assert_empty_tag_recovery(
    snapshot: &inventory_assessment::snapshot::snap::Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
) -> TestResult {
    let result = page(
        snapshot,
        catalog,
        scope(),
        None,
        1,
        &CancellationToken::new(),
    )?;
    assert_eq!(result.as_of_ms(), 300);
    let row = result
        .rows()
        .next()
        .ok_or("recovered empty-tag row missing")??;
    assert_eq!(row.as_of_ms, 300);
    assert!(row.tags.is_empty());
    assert_eq!(row.tag_coverage, Some(TagCoverage::Complete));
    assert_eq!(row.tag_source, Some(TagSource::Dedicated));
    assert_eq!(row.tag_observed_at_ms, Some(300));
    assert_eq!(row.tag_last_complete_at_ms, Some(300));
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            source: TagSource::Dedicated,
            coverage: TagCoverage::Complete,
            observed_at_ms: 300,
            last_complete_at_ms: Some(300),
        }
    )));
    assert!(!row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            coverage: TagCoverage::Failed | TagCoverage::Unobserved,
            ..
        }
    )));
    Ok(())
}

#[test]
fn retained_tags_survive_later_failed_then_unobserved_reads() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "retained")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "retained-tag-row",
        record: &record,
    }];
    let (complete, failed, unobserved, empty) = retained_tag_histories()?;
    let scopes = [("123456789012", "global")];
    let complete_bytes =
        fixture::snapshot_scoped_with_tag_histories(&catalog, 100, &rows, &scopes, &[complete])?;
    let failed_bytes =
        fixture::snapshot_scoped_with_tag_histories(&catalog, 200, &rows, &scopes, &[failed])?;
    let unobserved_bytes =
        fixture::snapshot_scoped_with_tag_histories(&catalog, 200, &rows, &scopes, &[unobserved])?;
    let empty_bytes =
        fixture::snapshot_scoped_with_tag_histories(&catalog, 300, &rows, &scopes, &[empty])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let complete_snapshot = open(&identity, &complete_bytes)?;
    let failed_snapshot = open(&identity, &failed_bytes)?;
    let unobserved_snapshot = open(&identity, &unobserved_bytes)?;
    let empty_snapshot = open(&identity, &empty_bytes)?;
    assert_retained_tag_projection(
        &complete_snapshot,
        &catalog,
        TagCoverage::Complete,
        TagSource::Inline,
        100,
        100,
    )?;
    assert_retained_tag_projection(
        &failed_snapshot,
        &catalog,
        TagCoverage::Failed,
        TagSource::Dedicated,
        200,
        100,
    )?;
    assert_retained_tag_projection(
        &unobserved_snapshot,
        &catalog,
        TagCoverage::Unobserved,
        TagSource::Dedicated,
        200,
        100,
    )?;
    assert_empty_tag_recovery(&empty_snapshot, &catalog)
}

#[test]
fn inventory_page_includes_evidence_at_the_snapshot_cutoff() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "cutoff")?;
    let rows = [fixture::InventoryRow {
        kind: q01_fixture::KNOWN_KIND,
        id: "cutoff-row",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: q01_fixture::KNOWN_KIND,
        id: "cutoff-row",
        first_seen: 100,
        last_changed: 200,
        provenance: "at-cutoff",
        content_hash: None,
    }];
    let tags = [fixture::TagSpec {
        kind: q01_fixture::KNOWN_KIND,
        id: "cutoff-row",
        observed_at_ms: 200,
        key: "owner",
        value: "cutoff-team",
    }];
    let bytes = fixture::snapshot_scoped_with_evidence(
        &catalog,
        200,
        &rows,
        &[("123456789012", "global")],
        &history,
        &tags,
    )?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let result = page(
        &snapshot,
        &catalog,
        scope(),
        None,
        1,
        &CancellationToken::new(),
    )?;
    let row = result
        .rows()
        .next()
        .ok_or("cutoff resource row missing")??;
    assert_eq!(row.confidence, Confidence::Verified);
    assert_eq!(row.tag_observed_at_ms, Some(200));
    assert_eq!(
        row.tags,
        &[q01::Tag {
            key: "owner",
            value: "cutoff-team"
        }]
    );
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::ObservationHistory {
            last_changed: 200,
            source: "at-cutoff",
            ..
        }
    )));
    assert!(row.provenance.iter().any(|evidence| matches!(
        evidence,
        Provenance::TagHistory {
            observed_at_ms: 200,
            ..
        }
    )));
    Ok(())
}

#[test]
fn inventory_page_hides_future_unknown_tags_but_keeps_prior_provenance() -> TestResult {
    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "future-tag")?;
    let rows = [fixture::InventoryRow {
        kind: "vendor::future::resource",
        id: "future-tag-item",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: "vendor::future::resource",
        id: "future-tag-item",
        first_seen: 100,
        last_changed: 150,
        provenance: "prior-observation",
        content_hash: None,
    }];
    let tags = [fixture::TagSpec {
        kind: "vendor::future::resource",
        id: "future-tag-item",
        observed_at_ms: 201,
        key: "owner",
        value: "future-team",
    }];
    let bytes = fixture::snapshot_scoped_with_evidence(
        &catalog,
        200,
        &rows,
        &[("123456789012", "global")],
        &history,
        &tags,
    )?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let page = page(
        &snapshot,
        &catalog,
        scope(),
        None,
        1,
        &CancellationToken::new(),
    )?;
    let row = page.rows().next().ok_or("future resource row missing")??;
    assert_future_tags_are_excluded(&row);
    Ok(())
}

#[test]
fn page_rejection_and_recovery_are_visible_through_the_public_page() -> TestResult {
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
    super::assert_inventory_page_rejection_recovery(&snapshot, &catalog, &CancellationToken::new())
}

#[test]
fn generated_page_limits_resume_after_exactly_the_emitted_identity() -> TestResult {
    use proptest::{
        prelude::any,
        test_runner::{Config, RngSeed, TestCaseError, TestRunner},
    };

    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "shared")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "a",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "b",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "c",
            record: &record,
        },
    ];
    let scopes = [
        ("123456789012", "global"),
        ("123456789012", "global"),
        ("210987654321", "global"),
    ];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    let mut runner = TestRunner::new(Config {
        cases: 32,
        rng_seed: RngSeed::Fixed(0xA1_01),
        ..Config::default()
    });
    runner
        .run(
            &(1usize..=2, any::<bool>()),
            |(limit, select_first_account)| {
                let account = if select_first_account {
                    "123456789012"
                } else {
                    "210987654321"
                };
                let expected = if select_first_account {
                    ["a", "b"].as_slice()
                } else {
                    ["c"].as_slice()
                };
                let requested = Scope {
                    account: Some(account),
                    region: None,
                    ..scope()
                };
                let mut cursor = None;
                let mut observed = Vec::new();
                loop {
                    let result = page(&snapshot, &catalog, requested, cursor, limit, &cancel)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?;
                    proptest::prop_assert_eq!(result.scope(), requested);
                    proptest::prop_assert_eq!(result.as_of_ms(), 200);
                    let mut page_size = 0usize;
                    for row in result.rows() {
                        let owned_row =
                            row.map_err(|error| TestCaseError::fail(error.to_string()))?;
                        proptest::prop_assert_eq!(owned_row.identity.account, account);
                        proptest::prop_assert_eq!(owned_row.scope.account, Some(account));
                        proptest::prop_assert_eq!(owned_row.scope.region, Some("global"));
                        proptest::prop_assert_eq!(owned_row.as_of_ms, 200);
                        observed.push(owned_row.identity.id);
                        page_size += 1;
                    }
                    proptest::prop_assert!(page_size <= limit);
                    cursor = result.next();
                    proptest::prop_assert_eq!(cursor.is_some(), observed.len() < expected.len());
                    if let Some(next) = cursor {
                        proptest::prop_assert_eq!(
                            observed.last().copied(),
                            Some(next.identity().id)
                        );
                        proptest::prop_assert_eq!(next.scope(), requested);
                        proptest::prop_assert_eq!(next.as_of_ms(), 200);
                    } else {
                        break;
                    }
                }
                proptest::prop_assert_eq!(observed, expected.to_vec());
                Ok(())
            },
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

#[test]
fn scoped_page_limits_preserve_identity_and_exclude_decoys() -> TestResult {
    use std::collections::BTreeSet;

    let catalog = catalog()?;
    let record = q01_fixture::record_with_name(&catalog, q01_fixture::KNOWN_KIND, "same")?;
    let rows = [
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "a",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "b",
            record: &record,
        },
        fixture::InventoryRow {
            kind: q01_fixture::KNOWN_KIND,
            id: "c",
            record: &record,
        },
    ];
    let scopes = [
        ("123456789012", "global"),
        ("123456789012", "global"),
        ("210987654321", "global"),
    ];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let cancel = CancellationToken::new();
    for (account, expected_ids) in [
        ("123456789012", ["a", "b"].as_slice()),
        ("210987654321", ["c"].as_slice()),
    ] {
        let requested = Scope {
            account: Some(account),
            region: None,
            ..scope()
        };
        for limit in 1..=2 {
            let mut cursor = None;
            let mut observed = BTreeSet::new();
            loop {
                let result = page(&snapshot, &catalog, requested, cursor, limit, &cancel)?;
                assert_eq!(result.scope(), requested);
                assert_eq!(result.as_of_ms(), 200);
                assert_eq!(result.coverage(), ScopeCoverageState::Complete);
                let mut last_id = None;
                for row in result.rows() {
                    let resolved_row = row?;
                    assert_eq!(resolved_row.scope.account, Some(account));
                    assert_eq!(resolved_row.scope.region, Some("global"));
                    assert_eq!(resolved_row.as_of_ms, 200);
                    last_id = Some(resolved_row.identity.id);
                    assert!(observed.insert(resolved_row.identity.id.to_owned()));
                }
                cursor = result.next();
                if let Some(next) = cursor {
                    assert_eq!(last_id, Some(next.identity().id));
                    assert_eq!(next.scope(), requested);
                    assert_eq!(next.as_of_ms(), 200);
                } else {
                    break;
                }
            }
            assert_eq!(
                observed,
                expected_ids.iter().map(|id| String::from(*id)).collect()
            );
        }
    }
    Ok(())
}
