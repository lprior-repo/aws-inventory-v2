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

use super::*;
use inventory_core::record::{Exclusions, Key, Value};

async fn populated_database() -> TestResult<(TestDatabase, Record)> {
    let database = TestDatabase::create(&admin_url()?)
        .await
        .map_err(|error| format!("batch fixture database creation: {error}"))?;
    let (registry, _) = catalog::registry(3, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await
    .map_err(|error| format!("batch fixture schema creation: {error}"))?;
    store.close().await;
    let writer = PgPool::connect(database.url()).await?;
    let record = Record::encode(&Value::Map(BTreeMap::new()))?;
    let hash = record.content_hash(&Exclusions::default())?;
    for (index, count) in [(0, 167_i32), (1, 167), (2, 166)] {
        let kind = format!("AWS::Example::Kind{index}");
        let table = SqlName::parse(&format!("kind_{index}"))?;
        sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) SELECT '111111111111','us-east-1',$1,'id-'||g::text,'name-'||g::text,$2,1,1 FROM generate_series(1,$3) g")
            .bind(&kind).bind(hash.as_bytes().as_slice()).bind(count).execute(&writer).await?;
        let statement = format!(
            "INSERT INTO inventory.\"{}\"(account,region,id,content_hash,first_seen,last_changed,record) SELECT '111111111111','us-east-1','id-'||g::text,$1,1,1,$2 FROM generate_series(1,$3) g",
            table.as_str()
        );
        sqlx::query(sqlx::AssertSqlSafe(statement.as_str()))
            .bind(hash.as_bytes().as_slice())
            .bind(record.as_bytes())
            .bind(count)
            .execute(&writer)
            .await?;
    }
    writer.close().await;
    Ok((database, record))
}

fn request() -> PageRequest {
    PageRequest {
        limit: 500,
        after: None,
    }
}

fn populated_keys() -> Vec<(&'static str, String)> {
    let mut keys: Vec<(&'static str, String)> = [
        ("AWS::Example::Kind0", 167_usize),
        ("AWS::Example::Kind1", 167),
        ("AWS::Example::Kind2", 166),
    ]
    .into_iter()
    .flat_map(|(kind, count)| (1..=count).map(move |id| (kind, format!("id-{id}"))))
    .collect();
    keys.sort();
    keys
}

fn populated_scan_bytes(record: &Record) -> usize {
    populated_keys()
        .iter()
        .map(|(kind, id)| {
            "111111111111".len()
                + "us-east-1".len()
                + kind.len()
                + id.len()
                + record.as_bytes().len()
        })
        .sum()
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_row_page_includes_a_large_record_and_continues_to_the_next_key() -> TestResult {
    let (database, _) = populated_database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("payload".into()),
        Value::Bytes(vec![0; ROW_PAGE_BYTES + 1]),
    )])))?;
    let hash = record.content_hash(&Exclusions::default())?;
    let mut tx = writer.begin().await?;
    sqlx::query("UPDATE inventory.kind_0 SET record=$1,content_hash=$2 WHERE id='id-1'")
        .bind(record.as_bytes())
        .bind(hash.as_bytes().as_slice())
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=$1 WHERE kind='AWS::Example::Kind0' AND id='id-1'")
        .bind(hash.as_bytes().as_slice())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    writer.close().await;

    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let filter = ResourceFilter::default();
    let first = snapshot
        .page_row_slice(
            &filter,
            PageRequest {
                limit: 1,
                after: None,
            },
        )
        .await?;
    let row = first.rows.first().ok_or("expected large-record metadata")?;
    assert_eq!(row.key.id.as_str(), "id-1");
    assert_eq!(row.record_bytes, record.as_bytes().len());
    let cursor = first
        .next
        .ok_or("expected continuation after large record")?;
    let second = snapshot
        .page_row_slice(
            &filter,
            PageRequest {
                limit: 1,
                after: Some(cursor),
            },
        )
        .await?;
    assert_eq!(
        second
            .rows
            .first()
            .ok_or("expected next row")?
            .key
            .id
            .as_str(),
        "id-10"
    );
    snapshot.finish().await?;
    drop(reader);
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_five_hundred_rows_over_three_kinds_when_paging_then_statement_count_is_bounded()
-> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url())
        .await
        .map_err(|error| format!("batch fixture reader open: {error}"))?;
    let mut snapshot = reader
        .snapshot()
        .await
        .map_err(|error| format!("batch fixture snapshot begin: {error}"))?;
    let filter = ResourceFilter::default();
    probes::reset_queries();
    let page = snapshot.page(&filter, request()).await?;
    assert_eq!(page.resources.len(), 500);
    assert_eq!(page.total_matching, 500);
    assert_eq!(page.next, None);
    assert_eq!(
        probes::query_count(),
        8,
        "count and metadata plus one table lookup and payload read per kind"
    );
    let mut counts = BTreeMap::new();
    for resource in &page.resources {
        assert_eq!(resource.record, record);
        let count = counts.entry(resource.key.kind.as_str()).or_insert(0_usize);
        *count = count.saturating_add(1);
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("AWS::Example::Kind0", 167),
            ("AWS::Example::Kind1", 167),
            ("AWS::Example::Kind2", 166)
        ])
    );
    probes::reset_queries();
    let again = snapshot.page(&filter, request()).await?;
    assert_eq!(again, page);
    assert_eq!(
        probes::query_count(),
        5,
        "kind tables must be cached in the snapshot"
    );
    probes::reset_queries();
    let rows = snapshot.page_rows(&filter, request()).await?;
    assert_eq!(rows.rows.len(), 500);
    assert_eq!(rows.total_matching, 500);
    assert!(
        rows.rows
            .iter()
            .all(|row| row.record_bytes == record.as_bytes().len())
    );
    assert_eq!(
        probes::query_count(),
        2,
        "one metadata query and one bounded length query serve the page"
    );
    let first = snapshot
        .page_rows(
            &filter,
            PageRequest {
                limit: 499,
                after: None,
            },
        )
        .await?;
    assert_eq!(first.total_matching, 500);
    let after = first.next.ok_or("missing keyset continuation")?;
    let last = snapshot
        .page_rows(
            &filter,
            PageRequest {
                limit: 499,
                after: Some(after.clone()),
            },
        )
        .await?;
    assert_eq!(last.rows.len(), 1);
    assert_eq!(last.total_matching, 500);
    assert_eq!(last.next, None);
    probes::reset_queries();
    let tail = snapshot
        .page_row_slice(
            &filter,
            PageRequest {
                limit: 499,
                after: Some(after),
            },
        )
        .await?;
    assert_eq!(
        tail.rows,
        rows.rows.last().into_iter().cloned().collect::<Vec<_>>()
    );
    assert_eq!(tail.next, None);
    assert_eq!(
        probes::query_count(),
        2,
        "continuation reads only metadata and record lengths"
    );
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_mixed_graph_keys_when_reading_headers_then_order_and_metadata_match_details()
-> TestResult {
    let (database, _) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let keys = (1..=200)
        .map(|i| graph_key(i % 3, i.div_ceil(3)))
        .collect::<Vec<_>>();
    let mut requested_keys = keys.into_iter().collect::<Result<Vec<_>, _>>()?;
    let repeated = requested_keys.first().ok_or("missing graph key")?.clone();
    requested_keys.insert(1, graph_key(0, 999)?);
    requested_keys.push(repeated);
    let mut snapshot = reader.snapshot().await?;

    probes::reset_queries();
    let rows = snapshot.rows_for_keys(&requested_keys).await?;
    assert_eq!(probes::query_count(), 7);
    let mut expected = Vec::new();
    for key in requested_keys {
        let node = GraphNode {
            account: key.account.as_str().to_owned(),
            region: key.region.as_str().to_owned(),
            kind: key.kind.as_str().to_owned(),
            id: key.id.as_str().to_owned(),
        };
        if let Some(detail) = snapshot.detail(&node).await? {
            expected.push(ResourceRow {
                key: detail.key,
                name: detail.name,
                content_hash: detail.content_hash,
                record_bytes: detail.record.as_bytes().len(),
                first_seen_ms: 1,
                last_changed_ms: 1,
                tags: detail.tags,
                tags_truncated: detail.tags_truncated,
                tag_observation: detail.tag_observation,
            });
        }
    }
    assert_eq!(rows.len(), 201);
    assert_eq!(rows, expected);
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_inconsistent_record_hash_when_reading_graph_headers_then_read_fails()
-> TestResult {
    let (database, _) = populated_database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "UPDATE inventory.kind_0 SET content_hash=decode(repeat('fe',32),'hex') WHERE id='id-1'",
    )
    .execute(&writer)
    .await?;
    writer.close().await;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let result = snapshot.rows_for_keys(&[graph_key(0, 1)?]).await;

    assert!(matches!(result, Err(StoreError::StoredRow)));
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

fn graph_key(kind: u32, id: u32) -> Result<ResourceKey, StoreError> {
    resource_key([
        "111111111111",
        "us-east-1",
        &format!("AWS::Example::Kind{kind}"),
        &format!("id-{id}"),
    ])
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_filtered_keyset_hydrates_only_matching_rows_from_the_pinned_snapshot()
-> TestResult {
    let (database, _) = populated_database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query("UPDATE inventory.resources SET name='pattern %_!' WHERE kind='AWS::Example::Kind0' AND id IN ('id-1','id-10','id-2','id-20')")
        .execute(&writer).await?;
    sqlx::query("INSERT INTO inventory.tags SELECT account,region,kind,id,'label','before' FROM inventory.resources WHERE kind='AWS::Example::Kind0' AND id IN ('id-1','id-10','id-2','id-21')")
        .execute(&writer).await?;
    sqlx::query("INSERT INTO inventory.tag_observations SELECT account,region,kind,id,'complete',7,7 FROM inventory.resources WHERE kind='AWS::Example::Kind0' AND id='id-2'")
        .execute(&writer).await?;
    let filter = ResourceFilter {
        account: Some("111111111111".into()),
        region: Some("us-east-1".into()),
        kind: Some("AWS::Example::Kind0".into()),
        text: Some("%_!".into()),
        tag: Some(TagFilter {
            key: "label".into(),
            value: Some("before".into()),
        }),
    };
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let first = snapshot
        .page_row_slice(
            &filter,
            PageRequest {
                limit: 2,
                after: None,
            },
        )
        .await?;
    assert_eq!(
        first
            .rows
            .iter()
            .map(|row| row.key.id.as_str())
            .collect::<Vec<_>>(),
        ["id-1", "id-10"]
    );
    let cursor = first.next.ok_or("expected one more matching row")?;
    assert_eq!(cursor.id, "id-10");

    sqlx::query("UPDATE inventory.tags SET tag_value='after' WHERE id='id-2' AND kind='AWS::Example::Kind0'")
        .execute(&writer).await?;
    let next = PageRequest {
        limit: 2,
        after: Some(cursor),
    };
    let tail = snapshot.page_row_slice(&filter, next.clone()).await?;
    assert_eq!(tail.rows.len(), 1);
    assert_eq!(tail.next, None);
    let row = tail.rows.first().ok_or("expected pinned matching row")?;
    assert_eq!(row.key.id.as_str(), "id-2");
    assert_eq!(
        row.tags,
        [ResourceTag {
            key: "label".into(),
            value: "before".into()
        }]
    );
    let observation = row
        .tag_observation
        .as_ref()
        .ok_or("expected pinned observation")?;
    assert_eq!(observation.last_complete_at_ms, Some(7));
    snapshot.finish().await?;

    let mut fresh = reader.snapshot().await?;
    let empty = fresh.page_row_slice(&filter, next).await?;
    assert!(empty.rows.is_empty());
    assert_eq!(empty.next, None);
    fresh.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_five_hundred_records_over_three_kinds_when_visiting_then_each_is_read_once_in_bounded_batches()
-> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    probes::reset_queries();
    let mut seen = Vec::new();
    let visited = snapshot
        .visit_records(50, |stored| {
            seen.push((
                stored.kind.to_owned(),
                stored.account.to_owned(),
                stored.region.to_owned(),
                stored.id.to_owned(),
                stored.record == record.as_bytes(),
            ));
        })
        .await?;
    assert_eq!(visited, 500);
    assert_eq!(seen.len(), 500);
    assert!(seen.iter().all(|(.., same_body)| *same_body));
    let mut expected = seen.clone();
    expected.sort();
    expected.dedup();
    assert_eq!(seen, expected, "kind-then-key order with no repeats");
    let per_kind = seen.iter().fold(BTreeMap::new(), |mut counts, (kind, ..)| {
        *counts.entry(kind.as_str()).or_insert(0_usize) += 1;
        counts
    });
    assert_eq!(
        per_kind,
        BTreeMap::from([
            ("AWS::Example::Kind0", 167),
            ("AWS::Example::Kind1", 167),
            ("AWS::Example::Kind2", 166),
        ])
    );
    assert_eq!(
        probes::query_count(),
        13,
        "one validated mapping query plus four 50-row batches per kind"
    );
    assert!(matches!(
        snapshot.visit_records(0, |_| {}).await,
        Err(StoreError::PageLimit)
    ));
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_bounded_record_visit_accepts_exact_row_byte_and_record_limits() -> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let record_bytes = record.as_bytes().len();
    let mut callbacks = 0_usize;

    let visited = snapshot
        .visit_records_bounded(
            500,
            &RecordVisitBounds {
                max_rows: 500,
                max_bytes: populated_scan_bytes(&record),
                max_record_bytes: record_bytes,
            },
            |_| {
                callbacks += 1;
                Ok::<(), ()>(())
            },
        )
        .await?;

    assert_eq!(visited, 500);
    assert_eq!(callbacks, 500);
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_bounded_record_visit_rejects_each_limit_one_below_without_callbacks() -> TestResult
{
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let record_bytes = record.as_bytes().len();
    let max_bytes = populated_scan_bytes(&record);
    let mut callbacks = 0_usize;

    let rows = snapshot
        .visit_records_bounded(
            500,
            &RecordVisitBounds {
                max_rows: 499,
                max_bytes,
                max_record_bytes: record_bytes,
            },
            |_| {
                callbacks += 1;
                Ok::<(), ()>(())
            },
        )
        .await;
    assert!(matches!(
        rows,
        Err(RecordVisitError::Limit(RecordVisitLimit::Rows { max: 499 }))
    ));
    assert_eq!(callbacks, 0);

    let bytes = snapshot
        .visit_records_bounded(
            500,
            &RecordVisitBounds {
                max_rows: 500,
                max_bytes: max_bytes - 1,
                max_record_bytes: record_bytes,
            },
            |_| {
                callbacks += 1;
                Ok::<(), ()>(())
            },
        )
        .await;
    assert!(matches!(
        bytes,
        Err(RecordVisitError::Limit(RecordVisitLimit::Bytes { max }))
            if max == max_bytes - 1
    ));
    assert_eq!(callbacks, 0);

    let record = snapshot
        .visit_records_bounded(
            500,
            &RecordVisitBounds {
                max_rows: 500,
                max_bytes,
                max_record_bytes: record_bytes - 1,
            },
            |_| {
                callbacks += 1;
                Ok::<(), ()>(())
            },
        )
        .await;
    assert!(matches!(
        record,
        Err(RecordVisitError::Limit(RecordVisitLimit::RecordTooLarge {
            actual,
            max,
        })) if actual == record_bytes && max == record_bytes - 1
    ));
    assert_eq!(callbacks, 0);
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_bounded_record_visit_shares_one_budget_across_full_and_short_kind_pages()
-> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let keys = populated_keys();
    let mut expected = keys.iter();

    let visited = snapshot
        .visit_records_bounded(
            100,
            &RecordVisitBounds {
                max_rows: 500,
                max_bytes: populated_scan_bytes(&record),
                max_record_bytes: record.as_bytes().len(),
            },
            |stored| {
                let next = expected.next().map(|(kind, id)| (*kind, id.as_str()));
                assert_eq!(
                    Some((stored.kind, stored.id)),
                    next,
                    "kind-then-key order with no repeats"
                );
                Ok::<(), ()>(())
            },
        )
        .await?;

    assert_eq!(visited, 500);
    assert_eq!(expected.next(), None);
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_bounded_record_visit_returns_callback_error_and_stops_later_callbacks()
-> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let expected = [
        ("AWS::Example::Kind0", "id-1"),
        ("AWS::Example::Kind0", "id-10"),
        ("AWS::Example::Kind0", "id-100"),
    ];
    let mut callbacks = 0_usize;

    let result = snapshot
        .visit_records_bounded(
            100,
            &RecordVisitBounds {
                max_rows: 500,
                max_bytes: populated_scan_bytes(&record),
                max_record_bytes: record.as_bytes().len(),
            },
            |stored| {
                assert_eq!(Some(&(stored.kind, stored.id)), expected.get(callbacks));
                callbacks += 1;
                if callbacks == expected.len() {
                    Err("stop")
                } else {
                    Ok(())
                }
            },
        )
        .await;

    assert!(matches!(result, Err(RecordVisitError::Callback("stop"))));
    assert_eq!(callbacks, 3);
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_bounded_record_visit_rejects_every_zero_bound_without_callbacks() -> TestResult {
    let (database, record) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let record_bytes = record.as_bytes().len();
    let max_bytes = populated_scan_bytes(&record);
    let mut callbacks = 0_usize;

    for (max_rows, max_bytes, max_record_bytes) in [
        (0, max_bytes, record_bytes),
        (500, 0, record_bytes),
        (500, max_bytes, 0),
    ] {
        let result = snapshot
            .visit_records_bounded(
                100,
                &RecordVisitBounds {
                    max_rows,
                    max_bytes,
                    max_record_bytes,
                },
                |_| {
                    callbacks += 1;
                    Ok::<(), ()>(())
                },
            )
            .await;
        assert!(matches!(
            result,
            Err(RecordVisitError::Limit(RecordVisitLimit::InvalidBounds))
        ));
        assert_eq!(callbacks, 0);
    }
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_relationships_and_links_when_visiting_then_each_edge_arrives_once_and_the_revision_tracks_them()
-> TestResult {
    let (database, _) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let empty = snapshot.revision().await?;
    snapshot.finish().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.edges SELECT '111111111111','us-east-1','AWS::Example::Kind0','id-'||g::text,\
                '111111111111','us-east-1',to_kind,'id-'||g::text,relation,'model' \
         FROM generate_series(1,120) g, (VALUES ('a'),('b')) r(relation), \
              (VALUES ('AWS::Example::Kind1')) k(to_kind) \
         UNION ALL SELECT '111111111111','us-east-1','AWS::Example::Kind0','id-'||g::text,\
                '111111111111','us-east-1','AWS::Example::Kind0','id-'||g::text,'self','model' \
         FROM generate_series(1,3) g",
    )
    .execute(&writer)
    .await?;
    let mut snapshot_with_edges = reader.snapshot().await?;
    let with_edges = snapshot_with_edges.revision().await?;
    assert_ne!(empty, with_edges, "a new relationship changes the revision");
    probes::reset_queries();
    let mut seen = Vec::new();
    snapshot_with_edges
        .visit_edges(50, |edge| {
            seen.push((
                edge.from.kind.clone(),
                edge.from.id.clone(),
                edge.to.kind.clone(),
                edge.to.id.clone(),
                edge.relation.clone(),
            ));
            true
        })
        .await?;
    assert_eq!(seen.len(), 240);
    assert!(
        seen.iter()
            .all(|(_, from, _, to, relation)| from == to && relation != "self")
    );
    let mut expected = seen.clone();
    expected.sort();
    expected.dedup();
    assert_eq!(seen, expected, "key order with no repeats");
    assert_eq!(probes::query_count(), 5, "five bounded edge pages");
    assert!(matches!(
        snapshot_with_edges.visit_edges(0, |_| true).await,
        Err(StoreError::PageLimit)
    ));
    let mut stopped = 0;
    snapshot_with_edges
        .visit_edges(50, |_| {
            stopped += 1;
            stopped < 3
        })
        .await?;
    assert_eq!(stopped, 3);
    snapshot_with_edges.finish().await?;
    sqlx::query(
        "INSERT INTO inventory.resource_parents VALUES \
         ('111111111111','us-east-1','AWS::Example::Kind1','id-1',\
          '111111111111','us-east-1','AWS::Example::Kind2','id-1','\\x01'::bytea)",
    )
    .execute(&writer)
    .await?;
    let mut snapshot_after_update = reader.snapshot().await?;
    assert_ne!(
        with_edges,
        snapshot_after_update.revision().await?,
        "a new containment link changes the revision"
    );
    snapshot_after_update.finish().await?;
    writer.close().await;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_a_kind_filter_when_visiting_records_then_only_accepted_kinds_are_read()
-> TestResult {
    let (database, _) = populated_database().await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let mut kinds = std::collections::BTreeSet::new();
    let visited = snapshot
        .visit_records_where(
            50,
            |kind| kind == "AWS::Example::Kind1",
            |stored| {
                kinds.insert(stored.kind.to_owned());
            },
        )
        .await?;
    assert_eq!(visited, 167);
    assert_eq!(
        kinds,
        std::collections::BTreeSet::from(["AWS::Example::Kind1".to_owned()])
    );
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_record_scan_filters_missing_mappings_and_rejects_included_missing_mappings()
-> TestResult {
    let (database, _) = populated_database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query("DELETE FROM inventory.kinds WHERE kind='AWS::Example::Kind0'")
        .execute(&writer)
        .await?;
    let reader = Database::open(database.url()).await?;

    let mut filtered = reader.snapshot().await?;
    let mut visited = 0;
    filtered
        .visit_records_where(50, |kind| kind == "AWS::Example::Kind1", |_| visited += 1)
        .await?;
    assert_eq!(visited, 167);
    filtered.finish().await?;

    let mut all = reader.snapshot().await?;
    assert!(matches!(
        all.visit_records(50, |_| {}).await,
        Err(StoreError::StoredRow)
    ));
    all.finish().await?;

    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_cache_generation_tracks_snapshot_visibility_and_reconnects() -> TestResult {
    async fn generation(reader: &Database) -> TestResult<SnapshotGeneration> {
        let mut snapshot = reader.snapshot().await?;
        let generation = snapshot
            .cache_generation()
            .await?
            .ok_or("no cache generation")?;
        snapshot.finish().await?;
        Ok(generation)
    }
    let (database, _) = populated_database().await?;
    let reader = Database::open_configured(database.url(), 1, Duration::from_secs(5)).await?;
    let writer = PgPool::connect(database.url()).await?;
    let mut idle = writer.begin().await?;
    sqlx::query("SELECT pg_current_xact_id()")
        .execute(&mut *idle)
        .await?;
    let mut old = writer.begin().await?;
    sqlx::query("UPDATE inventory.resources SET name='updated' WHERE id='id-1'")
        .execute(&mut *old)
        .await?;
    sqlx::query("UPDATE inventory.resources SET name='second' WHERE id='id-2'")
        .execute(&writer)
        .await?;
    let mut pinned = reader.snapshot().await?;
    let before = pinned.cache_generation().await?.ok_or("no generation")?;
    old.commit().await?;
    assert_eq!(pinned.cache_generation().await?.as_ref(), Some(&before));
    pinned.finish().await?;
    let mut current = generation(&reader).await?;
    assert_ne!(before, current);
    idle.rollback().await?;
    let mut aborted = writer.begin().await?;
    sqlx::query("UPDATE inventory.resources SET name='rolled back'")
        .execute(&mut *aborted)
        .await?;
    aborted.rollback().await?;
    let mut read = reader.snapshot().await?;
    let rows = read.rows_for_keys(&[graph_key(0, 1)?]).await?;
    assert_eq!(
        rows.first().and_then(|row| row.name.as_deref()),
        Some("updated")
    );
    read.finish().await?;
    current = generation(&reader).await?;
    for statement in [
        "INSERT INTO inventory.tag_observations(account,region,kind,id,coverage,observed_at)
         SELECT account,region,kind,id,'complete',1 FROM inventory.resources",
        "UPDATE inventory.tag_observations SET coverage='failed',observed_at=2",
        "UPDATE inventory.kind_0 SET record=record || decode('01','hex')",
        "CREATE TABLE inventory.backup AS TABLE inventory.tag_observations",
        "REVOKE SELECT ON inventory.backup FROM CURRENT_USER",
        "GRANT SELECT ON inventory.backup TO CURRENT_USER",
        "TRUNCATE inventory.tag_observations",
        "INSERT INTO inventory.tag_observations TABLE inventory.backup",
        "UPDATE inventory.metadata SET value=decode('02','hex') WHERE key='reviewed_catalog'",
    ] {
        sqlx::query(statement).execute(&writer).await?;
        let next = generation(&reader).await?;
        assert_ne!(current, next, "{statement}");
        current = next;
    }
    sqlx::raw_sql(
        "ALTER TABLE inventory.kind_0 RENAME TO kind_old;
                   CREATE TABLE inventory.kind_0 AS TABLE inventory.kind_old",
    )
    .execute(&writer)
    .await?;
    let replaced = generation(&reader).await?;
    assert_ne!(current, replaced);
    reader.pool.close().await;
    let reopened = Database::open(database.url()).await?;
    assert_ne!(replaced, generation(&reopened).await?);
    sqlx::query("ALTER TABLE inventory.resources ENABLE ROW LEVEL SECURITY")
        .execute(&writer)
        .await?;
    let mut uncached = reopened.snapshot().await?;
    assert!(uncached.cache_generation().await?.is_none());
    uncached.finish().await?;
    reopened.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_dedicated_tags_read_legacy_and_explicit_timestamps() -> TestResult {
    let (database, _) = populated_database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.tag_observations
         (account,region,kind,id,coverage,observed_at,last_complete_at,
          dedicated_sweep,dedicated_coverage,dedicated_scope,observation_sweep,
          observation_scope,selected_source,selected_sweep,selected_observed_at,
          dedicated_observed_at,dedicated_last_complete_at)
         SELECT account,region,kind,id,'complete',100,70,'s','complete',
                'scope','s','scope','dedicated','s',70,
                CASE WHEN id='id-2' THEN 63 END, CASE WHEN id='id-2' THEN 61 END
         FROM inventory.resources WHERE kind='AWS::Example::Kind0' AND id IN ('id-1','id-2')",
    )
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    for (id, observed, complete) in [(1, 70, 70), (2, 63, 61)] {
        let rows = snapshot.rows_for_keys(&[graph_key(0, id)?]).await?;
        let tag = rows
            .first()
            .and_then(|row| row.tag_observation.as_ref())
            .ok_or("missing tag observation")?;
        assert_eq!(tag.observed_at_ms, observed);
        assert_eq!(tag.last_complete_at_ms, Some(complete));
    }
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}
