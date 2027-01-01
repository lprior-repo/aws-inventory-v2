use super::postgres_support::{self as pg, TestResult};
use cmdb_view::Database;
use inventory_core::inventory::TagCoverage;
use inventory_read::model::{
    DatabaseCounts, EdgePageRequest, LodSummary, PageRequest, ResourceFilter, ResourceTag,
    StoredTagObservation, TagFilter,
};

fn pg_lod(connected_resources: u64, isolated_resources: u64) -> LodSummary {
    LodSummary {
        resources: 4,
        edges: 2,
        connected_resources,
        isolated_resources,
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_tag_filter_when_writer_changes_tags_then_snapshot_keeps_metadata()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    sqlx::query("INSERT INTO inventory.tags SELECT account,region,kind,id,$1,$2 FROM inventory.resources WHERE region='global'")
        .bind("env%_!").bind("Production").execute(&fixture.pool).await?;
    sqlx::query("INSERT INTO inventory.tag_observations(account,region,kind,id,coverage,observed_at,last_complete_at,observation_sweep) SELECT account,region,kind,id,'complete',10,10,'legacy-fixture' FROM inventory.resources WHERE region='global' ON CONFLICT(account,region,kind,id) DO UPDATE SET coverage='complete',observed_at=10,last_complete_at=10,observation_sweep='legacy-fixture'")
        .execute(&fixture.pool).await?;
    let db = Database::open(fixture.url()).await?;
    let mut snapshot = db.snapshot().await?;
    let filter = ResourceFilter {
        tag: Some(TagFilter {
            key: "env%_!".into(),
            value: Some("Production".into()),
        }),
        ..ResourceFilter::default()
    };
    sqlx::query("UPDATE inventory.tags SET tag_value='Staging'")
        .execute(&fixture.pool)
        .await?;
    sqlx::query("UPDATE inventory.tag_observations SET coverage='partial',observed_at=20")
        .execute(&fixture.pool)
        .await?;
    let page = snapshot.page_rows(&filter, tag_page_request()).await?;
    let detail = snapshot
        .detail(&pg::root())
        .await?
        .ok_or("missing pinned detail")?;
    assert_eq!(page.total_matching, 1);
    let row = page.rows.first().ok_or("missing pinned row")?;
    assert_tag_metadata(
        &row.tags,
        row.tag_observation.as_ref(),
        "Production",
        TagCoverage::Complete,
        10,
    );
    assert_eq!(detail.tags, row.tags);
    assert_eq!(detail.tag_observation, row.tag_observation);
    snapshot.finish().await?;
    assert_current_tag_state(&db, &filter).await?;
    drop(db);
    fixture.finish().await
}

fn tag_page_request() -> PageRequest {
    PageRequest {
        limit: 10,
        after: None,
    }
}

fn assert_tag_metadata(
    tags: &[ResourceTag],
    observation: Option<&StoredTagObservation>,
    value: &str,
    coverage: TagCoverage,
    observed: i64,
) {
    assert_eq!(
        tags,
        &[ResourceTag {
            key: "env%_!".into(),
            value: value.into()
        }]
    );
    assert_eq!(
        observation,
        Some(&StoredTagObservation {
            coverage,
            observed_at_ms: observed,
            last_complete_at_ms: Some(10),
            sweep_id: "legacy-fixture".into(),
            scope_key: None,
        })
    );
}

async fn assert_current_tag_state(db: &cmdb_view::Database, filter: &ResourceFilter) -> TestResult {
    assert_eq!(
        db.page_rows(filter, tag_page_request())
            .await?
            .total_matching,
        0
    );
    let current = db
        .detail(&pg::root())
        .await?
        .ok_or("missing current detail")?;
    assert_tag_metadata(
        &current.tags,
        current.tag_observation.as_ref(),
        "Staging",
        TagCoverage::Partial,
        20,
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_invalid_page_limits_when_reading_then_every_page_api_rejects_them()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let db = Database::open(fixture.url()).await?;
    assert_eq!(
        db.counts().await?,
        DatabaseCounts {
            accounts: 2,
            regions: 4,
            services: 1,
            resources: 4
        }
    );
    for limit in [0, 1001] {
        let error = db
            .page(
                &ResourceFilter::default(),
                PageRequest { limit, after: None },
            )
            .await
            .err()
            .ok_or("expected page limit error")?;
        assert_eq!(error.to_string(), "page limit must be in 1..=1000");
        let next_error = db
            .page_rows(
                &ResourceFilter::default(),
                PageRequest { limit, after: None },
            )
            .await
            .err()
            .ok_or("expected row limit error")?;
        assert_eq!(next_error.to_string(), "page limit must be in 1..=1000");
        let page_request_error = db
            .edges_page(&pg::root(), EdgePageRequest { limit, after: None })
            .await
            .err()
            .ok_or("expected edge limit error")?;
        assert_eq!(
            page_request_error.to_string(),
            "page limit must be in 1..=1000"
        );
        let mut snapshot = db.snapshot().await?;
        let pending_error = snapshot
            .incoming_edges(&pg::root(), limit)
            .await
            .err()
            .ok_or("expected incoming edge limit error")?;
        assert_eq!(pending_error.to_string(), "page limit must be in 1..=1000");
        snapshot.finish().await?;
        let finish_error = db
            .scope_freshness(100, limit)
            .await
            .err()
            .ok_or("expected freshness limit error")?;
        assert_eq!(finish_error.to_string(), "page limit must be in 1..=1000");
    }
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_many_incoming_edges_when_reading_bounded_set_then_direction_provenance_and_order_are_preserved()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    fixture
        .commit(
            "incoming-sources",
            "111111111111",
            "us-east-1",
            0,
            &["source-a", "source-b", "source-c"],
            50,
        )
        .await?;
    fixture
        .commit(
            "incoming-target",
            "111111111111",
            "global",
            1,
            &["sink"],
            60,
        )
        .await?;
    let target = pg::node("111111111111", "global", 1, "sink");
    for (id, relation, provenance) in [
        ("source-c", "references", "inferred"),
        ("source-a", "contains", "catalog"),
        ("source-b", "replica", "reviewed"),
    ] {
        let source = pg::node("111111111111", "us-east-1", 0, id);
        fixture
            .edge(&pg::edge(&source, &target, relation, provenance))
            .await?;
    }

    let db = Database::open(fixture.url()).await?;
    let mut snapshot = db.snapshot().await?;
    let (edges, has_more) = snapshot.incoming_edges(&target, 2).await?;
    assert!(has_more);
    assert_eq!(
        edges
            .iter()
            .map(|edge| (
                edge.from.id.as_str(),
                edge.to.id.as_str(),
                edge.relation.as_str(),
                edge.provenance.as_str(),
            ))
            .collect::<Vec<_>>(),
        vec![
            ("source-a", "sink", "contains", "catalog"),
            ("source-b", "sink", "replica", "reviewed"),
        ]
    );
    use inventory_read::model::{EdgeDirection, FRONTIER_BATCH};
    let source = pg::node("111111111111", "us-east-1", 0, "source-b");
    let missing = pg::node("111111111111", "global", 1, "absent");
    let nodes = [source, target.clone(), missing, target.clone()];
    for direction in [EdgeDirection::Incoming, EdgeDirection::Outgoing] {
        let batch = snapshot.edge_frontier(&nodes, 2, direction).await?;
        assert_eq!(batch.len(), nodes.len());
        for (node, actual) in nodes.iter().zip(batch) {
            let expected = match direction {
                EdgeDirection::Incoming => snapshot.incoming_edges(node, 2).await?,
                EdgeDirection::Outgoing => snapshot.outgoing_edges(node, 2).await?,
            };
            assert_eq!(actual, expected);
        }
        assert!(snapshot.edge_frontier(&[], 2, direction).await?.is_empty());
        assert!(snapshot.edge_frontier(&nodes, 0, direction).await.is_err());
        assert!(
            snapshot
                .edge_frontier(&nodes, 101, direction)
                .await
                .is_err()
        );
        assert!(
            snapshot
                .edge_frontier(&vec![target.clone(); FRONTIER_BATCH + 1], 2, direction)
                .await
                .is_err()
        );
    }
    snapshot.finish().await?;
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_equal_scope_times_when_limiting_freshness_then_text_order_precedes_encoded_lengths()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    fixture
        .commit("lexical", "111111111111", "ap-east-1", 0, &["shared"], 50)
        .await?;
    sqlx::query("UPDATE inventory.scope_outcomes SET observed_at=10,outcome='complete'")
        .execute(&fixture.pool)
        .await?;
    let db = Database::open(fixture.url()).await?;
    let report = db.scope_freshness(100, 1).await?;
    assert_eq!(report.total_scopes, 5);
    assert_eq!(report.counts.complete, 5);
    assert_eq!(
        report
            .scopes
            .iter()
            .map(|scope| (
                scope.account.as_str(),
                scope.region.as_str(),
                scope.operation.as_str(),
                scope.age_ms,
                scope.complete_age_ms
            ))
            .collect::<Vec<_>>(),
        vec![("111111111111", "ap-east-1", "ListThings0", 90, Some(90))]
    );
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_parallel_edges_and_self_loop_when_paging_then_every_identity_appears_once()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let root = pg::root();
    let target = pg::node("111111111111", "us-east-1", 0, "shared");
    fixture
        .edge(&pg::edge(&root, &target, "replica", "reviewed"))
        .await?;
    fixture
        .edge(&pg::edge(&root, &target, "references", "reviewed"))
        .await?;
    fixture
        .edge(&pg::edge(&root, &root, "self", "inferred"))
        .await?;
    let db = Database::open(fixture.url()).await?;
    let first = db
        .edges_page(
            &root,
            EdgePageRequest {
                limit: 2,
                after: None,
            },
        )
        .await?;
    let second = db
        .edges_page(
            &root,
            EdgePageRequest {
                limit: 2,
                after: first.next,
            },
        )
        .await?;
    let third = db
        .edges_page(
            &root,
            EdgePageRequest {
                limit: 2,
                after: second.next,
            },
        )
        .await?;
    assert_eq!(
        (
            first.total_matching,
            second.total_matching,
            third.total_matching
        ),
        (5, 5, 5)
    );
    assert!(third.next.is_none());
    let identities = first
        .edges
        .iter()
        .chain(&second.edges)
        .chain(&third.edges)
        .map(|edge| {
            (
                edge.to.region.as_str(),
                edge.relation.as_str(),
                edge.provenance.as_str(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        identities,
        vec![
            ("global", "self", "inferred"),
            ("us-east-1", "references", "reviewed"),
            ("us-east-1", "replica", "catalog"),
            ("us-east-1", "replica", "reviewed"),
            ("eu-west-1", "replica", "catalog")
        ]
    );
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_same_identity_in_two_kinds_when_reading_then_records_remain_exact()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    fixture
        .commit(
            "same-id-kind-one",
            "111111111111",
            "global",
            1,
            &["shared"],
            50,
        )
        .await?;
    use super::parity::record_with_padding;
    let padded = record_with_padding("shared", 50, 40)?;
    let hash = padded.content_hash(&inventory_core::record::Exclusions::none())?;
    sqlx::query("UPDATE inventory.kind_1 SET record=$1,content_hash=$2 WHERE region='global'")
        .bind(padded.as_bytes())
        .bind(hash.as_bytes().as_slice())
        .execute(&fixture.pool)
        .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=$1 WHERE region='global' AND kind='AWS::Example::Kind1'")
        .bind(hash.as_bytes().as_slice())
        .execute(&fixture.pool)
        .await?;
    let db = Database::open(fixture.url()).await?;
    let bucket = db.detail(&pg::root()).await?.ok_or("missing kind zero")?;
    let other = db
        .detail(&pg::node("111111111111", "global", 1, "shared"))
        .await?
        .ok_or("missing kind one")?;
    assert_eq!(bucket.record, pg::record("shared", 10)?);
    assert_eq!(other.record, padded);
    assert_ne!(
        bucket.record.as_bytes().len(),
        other.record.as_bytes().len()
    );
    assert_eq!(
        other.content_hash,
        other
            .record
            .content_hash(&inventory_core::record::Exclusions::none())?
    );
    let page = db
        .page_rows(
            &ResourceFilter::default(),
            PageRequest {
                limit: 10,
                after: None,
            },
        )
        .await?;
    assert_eq!(page.total_matching, 5);
    let lengths = page
        .rows
        .iter()
        .map(|row| (row.key.clone(), row.record_bytes))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        lengths.get(&bucket.key),
        Some(&bucket.record.as_bytes().len())
    );
    assert_eq!(
        lengths.get(&other.key),
        Some(&other.record.as_bytes().len())
    );
    assert_eq!(page.next, None);
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_graph_disconnect_when_traversal_fails_then_sql_remains_available()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let db = Database::open(fixture.url()).await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let graph = cmdb_view::GraphConnection::connect(
        &format!("redis://{}/", listener.local_addr()?),
        "inventory",
    )?;
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await?;
        drop(socket);
        Ok::<_, std::io::Error>(())
    });
    let root = pg::root();
    let bounds = cmdb_view::GraphLimits {
        depth: 1,
        nodes: 3,
        edges: 2,
    };
    assert!(matches!(
        graph.neighbors(&root, bounds).await,
        Err(cmdb_view::ViewError::Backend(
            inventory_graph::GraphError::Transport(_)
        ))
    ));
    server.await??;
    let page = db
        .page(
            &ResourceFilter::default(),
            PageRequest {
                limit: 4,
                after: None,
            },
        )
        .await?;
    assert_eq!(page.total_matching, 4);
    assert_eq!(
        db.counts().await?,
        DatabaseCounts {
            accounts: 2,
            regions: 4,
            services: 1,
            resources: 4
        }
    );
    assert!(db.detail(&root).await?.is_some());
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_pinned_snapshot_when_writer_changes_edges_then_cursor_has_no_gaps()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let db = Database::open(fixture.url()).await?;
    let mut snapshot = db.snapshot().await?;
    let root = pg::root();
    let first = snapshot
        .edges_page(
            &root,
            EdgePageRequest {
                limit: 1,
                after: None,
            },
        )
        .await?;
    sqlx::query("DELETE FROM inventory.edges WHERE to_account='222222222222'")
        .execute(&fixture.pool)
        .await?;
    fixture
        .edge(&pg::edge(&root, &root, "self", "inferred"))
        .await?;
    let second = snapshot
        .edges_page(
            &root,
            EdgePageRequest {
                limit: 1,
                after: first.next,
            },
        )
        .await?;
    assert_eq!((first.total_matching, second.total_matching), (2, 2));
    assert_eq!(
        second
            .edges
            .iter()
            .map(|edge| edge.to.account.as_str())
            .collect::<Vec<_>>(),
        vec!["222222222222"]
    );
    assert_eq!(second.next, None);
    assert_eq!(snapshot.lod_summary().await?, pg_lod(3, 1));
    snapshot.finish().await?;
    assert_eq!(db.lod_summary().await?, pg_lod(2, 2));
    drop(db);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_untrusted_kind_table_when_reading_detail_then_identifier_is_rejected()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    sqlx::query("UPDATE inventory.kinds SET table_name=$1 WHERE kind='AWS::Example::Kind0'")
        .bind("kind_0\"; DELETE FROM resources; --")
        .execute(&fixture.pool)
        .await?;
    let db = Database::open(fixture.url()).await?;
    let error = db
        .detail(&pg::root())
        .await
        .err()
        .ok_or("expected invalid identifier")?;
    assert_eq!(error.to_string(), "stored SQL table name is invalid");
    assert_eq!(db.counts().await?.resources, 4);
    drop(db);
    fixture.finish().await
}
