use super::DatabaseWorkerSource;
use super::estate::{Deployed, DeploymentRule};
use super::graph_tasks::{GroupPageRequest, postgres_group_page, scoped_graph_failure};
use super::projection::apply_resource_row;
use super::{
    Duration, Filter, Graph, GraphNode, PAGE_LIMIT, PageState, Row, WorkerEvent, WorkerSource,
    WorkerState, database_error, report_timing,
};
#[cfg(test)]
use super::{
    PortableConfig, PortableDeployment, PortableReadError, RefreshTimeouts, WorkerConfig, setup,
};
use cmdb_view::DatabaseSnapshot;
use inventory_read::model::resource_key;

pub(super) async fn enrich_graph(
    snapshot: &mut DatabaseSnapshot,
    graph: &mut Graph,
) -> Result<(), String> {
    let keys = graph
        .nodes
        .iter()
        .map(|row| resource_key([&row.account, &row.region, &row.kind, &row.id]))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let rows = snapshot
        .rows_for_keys(&keys)
        .await
        .map_err(|error| error.to_string())?;
    let mut rows_iter = rows.into_iter().peekable();
    graph
        .nodes
        .iter_mut()
        .zip(keys)
        .try_for_each(|(node, key)| {
            if let Some(stored) = rows_iter.next_if(|stored| stored.key == key) {
                apply_resource_row(node, stored)?;
            }
            Ok::<_, String>(())
        })
}

pub(super) enum PreparedRefresh {
    Reclassified(Box<(Deployed, WorkerEvent)>),
    PortableRejected(super::PortableReadError),
    Unchanged,
}

pub(super) fn apply_refresh(
    state: &mut WorkerState,
    filter: Filter,
    refresh: Result<PreparedRefresh, String>,
) -> (WorkerEvent, Option<WorkerEvent>) {
    let estate = match refresh {
        Ok(PreparedRefresh::PortableRejected(error)) => {
            let preserve_view = error.preserve_view();
            state.portable_rejection = Some(error.clone());
            if !preserve_view {
                state.deployed = Deployed::default();
                state.page = PageState::new(filter, None, 0, 0);
            }
            return (
                WorkerEvent::PortableRejected {
                    error: error.message,
                    preserve_view,
                },
                None,
            );
        }
        Ok(PreparedRefresh::Reclassified(replacement)) => {
            let (deployed, estate) = *replacement;
            state.portable_rejection = None;
            state.deployed = deployed;
            Some(estate)
        }
        Ok(PreparedRefresh::Unchanged) => None,
        Err(error) => {
            state.deployed.invalidate_generation();
            state.page = PageState::new(filter, None, 0, 0);
            return (database_error(error), None);
        }
    };
    let (rows, total, next) = first_page(&state.deployed, &filter);
    let sent = u64::try_from(rows.len()).unwrap_or(u64::MAX);
    state.page = PageState::new(filter, next, total, sent);
    (
        WorkerEvent::Snapshot {
            counts: state.deployed.counts(),
            rows,
            total,
            has_more: next.is_some(),
            error: None,
        },
        estate,
    )
}

pub(super) async fn prepare_refresh(state: &WorkerState) -> Result<PreparedRefresh, String> {
    prepare_class(state, Filter::initial().class).await
}

fn needs_reclassification(stale: bool, configured: impl Fn(&str) -> bool) -> bool {
    stale
        || [
            "CMDB_UI_EDGE_FILE",
            "CMDB_UI_TAG_FILE",
            "CMDB_UI_CUSTOMER_KEYS",
        ]
        .into_iter()
        .any(configured)
}

fn prepare_portable(
    config: &super::PortableConfig,
    class: crate::data::RecordClass,
) -> Result<PreparedRefresh, String> {
    let snapshot = match super::portable::read_class(config, class) {
        Ok(snapshot) => snapshot,
        Err(error) => return Ok(PreparedRefresh::PortableRejected(error)),
    };
    let stored_kinds: std::collections::BTreeSet<&str> = snapshot
        .estate
        .records
        .iter()
        .map(|record| record.kind.as_str())
        .collect();
    let tag_kinds = super::tag_sources::unsourced_kinds(
        snapshot.catalog.as_slice(),
        stored_kinds.iter().copied(),
    );
    let mut rows = Deployed::from_portable(snapshot.deployed);
    rows.set_tag_kinds(tag_kinds.clone());
    if class != crate::data::RecordClass::Deployed {
        rows.replace_rows(snapshot.selected_rows);
        rows.class = class;
    }
    let mut estate = snapshot.estate;
    estate.unsourced_tag_kinds = tag_kinds;
    if matches!(
        class,
        crate::data::RecordClass::All | crate::data::RecordClass::WithoutBenchmarks
    ) {
        estate.nodes = rows.shared_rows();
        estate.excluded = 0;
        estate.unclassified = 0;
    }
    Ok(PreparedRefresh::Reclassified(Box::new((
        rows,
        WorkerEvent::Estate {
            estate,
            error: None,
        },
    ))))
}

pub(super) async fn prepare_class(
    state: &WorkerState,
    class: crate::data::RecordClass,
) -> Result<PreparedRefresh, String> {
    if let WorkerSource::Portable { config } = &state.source {
        return prepare_portable(config, class);
    }
    let WorkerSource::Database(source) = &state.source else {
        return Err("inventory source is unavailable".to_owned());
    };
    prepare_database(source, state, class).await
}

fn query_timeout(limit: Duration) -> String {
    format!(
        "inventory query timed out after {} seconds",
        limit.as_secs()
    )
}

async fn open_refresh_snapshot(
    source: &DatabaseWorkerSource,
) -> Result<
    (
        DatabaseSnapshot,
        Option<inventory_read::pg::SnapshotGeneration>,
    ),
    String,
> {
    let mut snapshot = source
        .database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let revision = match snapshot.cache_generation().await {
        Ok(generation) => generation,
        Err(_) => {
            drop(snapshot);
            snapshot = source
                .database
                .snapshot()
                .await
                .map_err(|error| error.to_string())?;
            None
        }
    };
    Ok((snapshot, revision))
}

async fn prepare_database(
    source: &DatabaseWorkerSource,
    state: &WorkerState,
    class: crate::data::RecordClass,
) -> Result<PreparedRefresh, String> {
    let timeouts = state.timeouts;
    let start = std::time::Instant::now();
    let opened = tokio::time::timeout(timeouts.refresh, open_refresh_snapshot(source)).await;
    let (mut snapshot, revision) = opened.map_err(|_| query_timeout(timeouts.refresh))??;
    let stale = needs_reclassification(
        state.deployed.class != class || state.deployed.is_stale(&revision),
        |key| std::env::var_os(key).is_some(),
    );
    report_timing(
        if stale {
            "snapshot_changed"
        } else {
            "snapshot_reused"
        },
        start,
    );
    let limit = if stale {
        timeouts.classify
    } else {
        timeouts.refresh
    };
    let pass = tokio::time::timeout(limit, async {
        if stale {
            reclassify(&mut snapshot, state.deployment, revision, class).await
        } else {
            Ok(PreparedRefresh::Unchanged)
        }
    })
    .await;
    let resolved_pass = pass.map_err(|_| query_timeout(limit))??;
    tokio::time::timeout(timeouts.refresh, snapshot.finish())
        .await
        .map_err(|_| query_timeout(timeouts.refresh))?
        .map_err(|error| error.to_string())?;
    Ok(resolved_pass)
}

async fn reclassify(
    snapshot: &mut DatabaseSnapshot,
    rule: DeploymentRule,
    revision: Option<inventory_read::pg::SnapshotGeneration>,
    class: crate::data::RecordClass,
) -> Result<PreparedRefresh, String> {
    let start = std::time::Instant::now();
    let supplemental = super::extra_edges::Snapshot::load()?;
    let mut deployed = Deployed::classify(snapshot, rule, revision, &supplemental).await?;
    report_timing("classify", start);
    let next_start = std::time::Instant::now();
    let (estate, error) = if matches!(
        class,
        crate::data::RecordClass::All | crate::data::RecordClass::WithoutBenchmarks
    ) {
        deployed.select_class(snapshot, class).await?;
        let (mut estate, error) = deployed.estate(snapshot, supplemental).await;
        estate.excluded = 0;
        estate.unclassified = 0;
        (estate, error)
    } else {
        deployed.replace_rows(deployed.read_rows(snapshot).await?);
        let result = deployed.estate(snapshot, supplemental).await;
        deployed.select_class(snapshot, class).await?;
        result
    };
    report_timing("rows_and_edges", next_start);
    if error.is_some() {
        deployed.invalidate_generation();
    }
    Ok(PreparedRefresh::Reclassified(Box::new((
        deployed,
        WorkerEvent::Estate { estate, error },
    ))))
}

#[cfg(test)]
pub(super) fn page_of(
    deployed: &Deployed,
    filter: &Filter,
    offset: usize,
) -> (Vec<Row>, u64, Option<usize>) {
    let mut rows = Vec::new();
    let mut matching = 0_usize;
    for row in deployed.matching(filter) {
        if matching >= offset && rows.len() < PAGE_LIMIT {
            rows.push(row.clone());
        }
        matching = matching.saturating_add(1);
    }
    let end = offset.saturating_add(rows.len());
    let total = u64::try_from(matching).unwrap_or(u64::MAX);
    (rows, total, (end < matching).then_some(end))
}

fn first_page(deployed: &Deployed, filter: &Filter) -> (Vec<Row>, u64, Option<usize>) {
    let mut rows = Vec::new();
    let mut matching = 0_usize;
    let mut next = None;
    for (source, row) in deployed.matching_indexed(filter, 0) {
        matching = matching.saturating_add(1);
        if rows.len() < PAGE_LIMIT {
            rows.push(row.clone());
            continue;
        }
        if next.is_none() {
            next = Some(source);
        }
    }
    (rows, u64::try_from(matching).unwrap_or(u64::MAX), next)
}

fn following_page(
    deployed: &Deployed,
    filter: &Filter,
    source: usize,
    remaining: u64,
) -> (Vec<Row>, Option<usize>) {
    let mut rows = Vec::new();
    let mut next = None;
    let page_size = usize::try_from(remaining)
        .unwrap_or(usize::MAX)
        .min(PAGE_LIMIT);
    for (current_source, row) in deployed.matching_indexed(filter, source) {
        if rows.len() != page_size {
            rows.push(row.clone());
            continue;
        }
        if remaining > u64::try_from(page_size).unwrap_or(u64::MAX) {
            next = Some(current_source);
        }
        break;
    }
    (rows, next)
}

pub(super) fn load_more(state: &mut WorkerState, filter: Filter) -> WorkerEvent {
    if let Some(event) = state.rejected_event() {
        return event;
    }
    let source = match (state.page.next, state.page.filter == filter) {
        (Some(source), true) => source,
        _ => {
            return WorkerEvent::PageMore {
                filter,
                rows: Vec::new(),
                has_more: false,
                error: Some("inventory page changed; no further rows for this filter".to_owned()),
            };
        }
    };
    let remaining = state.page.total.saturating_sub(state.page.sent);
    let (rows, next) = following_page(&state.deployed, &filter, source, remaining);
    state.page.sent = state
        .page
        .sent
        .saturating_add(u64::try_from(rows.len()).unwrap_or(u64::MAX));
    state.page.next = next;
    WorkerEvent::PageMore {
        filter,
        rows,
        has_more: next.is_some(),
        error: None,
    }
}

pub(super) async fn query_graph(
    state: &mut WorkerState,
    node: Option<GraphNode>,
    wiring: bool,
) -> WorkerEvent {
    if let Some(error) = &state.portable_rejection {
        return match node {
            Some(present_node) => scoped_graph_failure(&present_node, error.message.clone()),
            None => WorkerEvent::Graph {
                graph: Graph::default(),
                error: Some(error.message.clone()),
            },
        };
    }
    let WorkerSource::Database(source) = &mut state.source else {
        return WorkerEvent::Graph {
            graph: Graph::default(),
            error: Some(super::portable::GRAPH_UNAVAILABLE.to_owned()),
        };
    };
    let event = match node {
        Some(present_node) => {
            source
                .graph
                .expand_with_database(&source.database, present_node, wiring)
                .await
        }
        None => source.graph.refresh_with_database(&source.database).await,
    };
    let WorkerEvent::Graph {
        mut graph,
        error: None,
    } = event
    else {
        return event;
    };
    if graph.postgres_fallback {
        return WorkerEvent::Graph { graph, error: None };
    }
    let mut snapshot = match source.database.snapshot().await {
        Ok(s) => s,
        Err(error) => {
            return WorkerEvent::Graph {
                graph,
                error: Some(format!("Failed to open snapshot for enrichment · {error}")),
            };
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(2), async {
        enrich_graph(&mut snapshot, &mut graph).await?;
        snapshot.finish().await.map_err(|error| error.to_string())
    })
    .await;
    let error = match result {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(format!("Database snapshot detail query failed · {error}")),
        Err(_) => Some("Database snapshot detail query timed out after 2 seconds".to_owned()),
    };
    WorkerEvent::Graph { graph, error }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmdb_ui::portable::PortableRejection;

    fn row(index: usize, matches: bool) -> Row {
        Row {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            id: format!("i-{index:05}"),
            name: if matches {
                "keep".to_owned()
            } else {
                "skip".to_owned()
            },
            ..Row::default()
        }
    }

    fn portable_state() -> WorkerState {
        WorkerState {
            source: WorkerSource::Portable {
                config: PortableConfig {
                    input: std::path::PathBuf::new(),
                    catalog: std::path::PathBuf::new(),
                },
            },
            page: PageState::new(Filter::default(), None, 0, 0),
            deployment: inventory_deployment::classify,
            timeouts: RefreshTimeouts::default(),
            deployed: Deployed::default(),
            portable_rejection: None,
        }
    }

    fn portable_refresh(index: usize) -> PreparedRefresh {
        let row = row(index, true);
        let record = inventory_assessment::evidence::estate::EstateRecord {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
            disposition: inventory_assessment::evidence::estate::EstateDisposition::Deployed,
            reason: inventory_assessment::evidence::estate::EstateReason::OwnerCreated,
            exclusion: None,
            evidence: Default::default(),
        };
        let portable = PortableDeployment::new(
            vec![row],
            inventory_assessment::experience::x05::BoundaryCounts {
                deployed: 1,
                ..Default::default()
            },
            inventory_assessment::experience::x05::TagEvidenceVisibility::Unobserved,
            vec![record],
        )
        .expect("matching portable fixture");
        let estate = portable.estate();
        let deployed = Deployed::from_portable(portable);
        PreparedRefresh::Reclassified(Box::new((
            deployed,
            WorkerEvent::Estate {
                estate,
                error: None,
            },
        )))
    }

    #[test]
    fn failed_portable_refresh_blocks_retained_pages_until_a_valid_replacement() {
        let mut state = portable_state();
        let (valid, _) = apply_refresh(&mut state, Filter::default(), Ok(portable_refresh(0)));
        assert!(matches!(valid, WorkerEvent::Snapshot { rows, .. } if rows.len() == 1));

        let (rejected, _) = apply_refresh(
            &mut state,
            Filter::default(),
            Ok(PreparedRefresh::PortableRejected(PortableReadError::new(
                PortableRejection::FailedTagEvidence,
                "failed tag read visible",
            ))),
        );
        assert!(matches!(
            rejected,
            WorkerEvent::PortableRejected {
                preserve_view: false,
                ..
            }
        ));
        assert_eq!(state.deployed.matching(&Filter::default()).count(), 0);
        assert!(matches!(
            load_more(&mut state, Filter::default()),
            WorkerEvent::PortableRejected { error, .. } if error == "failed tag read visible"
        ));

        let (recovered, _) = apply_refresh(&mut state, Filter::default(), Ok(portable_refresh(1)));
        assert!(
            matches!(recovered, WorkerEvent::Snapshot { rows, .. } if rows.first().is_some_and(|row| row.id == "i-00001"))
        );
        assert!(state.portable_rejection.is_none());
    }

    #[test]
    fn empty_portable_refresh_preserves_rows_but_fences_followup_success() {
        let mut state = portable_state();
        let (valid, _) = apply_refresh(&mut state, Filter::default(), Ok(portable_refresh(0)));
        assert!(matches!(valid, WorkerEvent::Snapshot { rows, .. } if rows.len() == 1));

        let (empty, _) = apply_refresh(
            &mut state,
            Filter::default(),
            Ok(PreparedRefresh::PortableRejected(PortableReadError::new(
                PortableRejection::EmptyInput,
                "empty portable snapshot",
            ))),
        );
        assert!(matches!(
            empty,
            WorkerEvent::PortableRejected {
                preserve_view: true,
                ..
            }
        ));
        assert_eq!(state.deployed.matching(&Filter::default()).count(), 1);
        assert!(state.portable_rejection.is_some());
        assert!(matches!(
            load_more(&mut state, Filter::default()),
            WorkerEvent::PortableRejected {
                preserve_view: true,
                ..
            }
        ));

        let (recovered, _) = apply_refresh(&mut state, Filter::default(), Ok(portable_refresh(1)));
        assert!(
            matches!(recovered, WorkerEvent::Snapshot { rows, .. } if rows.first().is_some_and(|row| row.id == "i-00001"))
        );
        assert!(state.portable_rejection.is_none());
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn refresh_revalidates_raw_lengths_and_recovers_after_failed_metadata_read()
    -> crate::worker::tests::real::fixtures::TestResult {
        use crate::worker::tests::{isolation::supervised_async, real::fixtures::*};
        use inventory_core::record::{Key, Record, Value};

        supervised_async(|| async {
            let fixture = Fixture::new().await?;
            fixture
                .commit("refresh", ACCOUNT, REGION, &[("shared", "root")], &[], 1)
                .await?;
            let (mut state, _) = setup(
                fixture.url().to_owned(),
                WorkerConfig {
                    deployment: everything_deployed,
                    ..WorkerConfig::default()
                },
            )
            .await?;
            let initial = prepare_refresh(&state).await?;
            let (before, _) = apply_refresh(&mut state, Filter::default(), Ok(initial));
            let WorkerEvent::Snapshot { rows, counts, .. } = before else {
                return Err("missing initial snapshot".into());
            };
            let original = rows.first().ok_or("missing initial row")?;
            let unchanged = prepare_refresh(&state).await?;
            let reused = matches!(unchanged, PreparedRefresh::Unchanged);
            let (again, estate) = apply_refresh(&mut state, Filter::default(), Ok(unchanged));
            let WorkerEvent::Snapshot {
                rows: current,
                counts: current_counts,
                ..
            } = again
            else {
                return Err("missing repeated snapshot".into());
            };
            assert_eq!(rows, current);
            assert_eq!(counts, current_counts);
            assert_eq!(estate.is_none(), reused);
            eprintln!("unchanged deployment cache hit: {reused}");
            let pool = sqlx::PgPool::connect(fixture.url()).await?;
            let replacement = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
                Key::Name("untracked".into()),
                Value::Text("changed raw length".into()),
            )])))?;
            sqlx::query("UPDATE inventory.thing_records SET record=$1")
                .bind(replacement.as_bytes())
                .execute(&pool)
                .await?;
            let changed = prepare_refresh(&state).await?;
            let (new, _) = apply_refresh(&mut state, Filter::default(), Ok(changed));
            let WorkerEvent::Snapshot {
                rows: next_rows, ..
            } = new
            else {
                return Err("missing updated snapshot".into());
            };
            let latest = next_rows.first().ok_or("missing updated row")?;
            assert_eq!(latest.content_hash, original.content_hash);
            assert_ne!(latest.record_bytes, original.record_bytes);
            assert_eq!(latest.record_bytes, Some(replacement.as_bytes().len()));
            sqlx::query("UPDATE inventory.resources SET first_seen=-1")
                .execute(&pool)
                .await?;
            let failed = prepare_refresh(&state).await;
            assert!(failed.is_err());
            let (error, _) = apply_refresh(&mut state, Filter::default(), failed);
            assert!(matches!(
                error,
                WorkerEvent::Snapshot { error: Some(_), .. }
            ));
            sqlx::query("UPDATE inventory.resources SET first_seen=1, name='restored'")
                .execute(&pool)
                .await?;
            let recovered = prepare_refresh(&state).await?;
            let (next_new, _) = apply_refresh(&mut state, Filter::default(), Ok(recovered));
            let WorkerEvent::Snapshot {
                rows: pending_rows, ..
            } = next_new
            else {
                return Err("missing restored snapshot".into());
            };
            assert_eq!(
                pending_rows.first().map(|row| row.name.as_str()),
                Some("restored")
            );
            pool.close().await;
            drop(state);
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn refresh_session_recovers_after_cancelling_a_locked_query_and_losing_its_backend()
    -> crate::worker::tests::real::fixtures::TestResult {
        use crate::worker::tests::{isolation::supervised_async, real::fixtures::*};

        supervised_async(|| async {
            let fixture = Fixture::new().await?;
            fixture
                .commit("cancel", ACCOUNT, REGION, &[("shared", "root")], &[], 1)
                .await?;
            let (mut state, _) = setup(
                fixture.url().to_owned(),
                WorkerConfig {
                    deployment: everything_deployed,
                    ..WorkerConfig::default()
                },
            )
            .await?;
            let pool = sqlx::PgPool::connect(fixture.url()).await?;
            let mut lock = pool.begin().await?;
            sqlx::query("LOCK TABLE inventory.resources IN ACCESS EXCLUSIVE MODE")
                .execute(&mut *lock)
                .await?;
            let blocked = tokio::time::timeout(Duration::from_secs(5), async {
                tokio::select! {
                    _ = prepare_refresh(&state) => Err("refresh unexpectedly completed".into()),
                    pid = async {
                        loop {
                            let reader = sqlx::query_scalar::<_, i32>(
                                "SELECT pid FROM pg_locks WHERE relation='inventory.resources'::regclass
                                AND NOT granted AND database=(SELECT oid FROM pg_database
                                WHERE datname=current_database())"
                            ).fetch_optional(&pool).await?;
                            if let Some(pid) = reader {
                                return Ok::<_, Box<dyn std::error::Error>>(pid);
                            }
                            tokio::time::sleep(Duration::from_millis(10)).await;
                        }
                    } => pid,
                }
            }).await??;
            lock.rollback().await?;
            let initial = prepare_refresh(&state).await?;
            let (snapshot, _) = apply_refresh(&mut state, Filter::default(), Ok(initial));
            assert!(matches!(
                snapshot,
                WorkerEvent::Snapshot {
                    total: 1,
                    error: None,
                    ..
                }
            ));
            let graph = query_graph(&mut state, Some(root()), false).await;
            assert!(matches!(graph, WorkerEvent::Graph { error: None, .. }));
            let terminated = sqlx::query_scalar::<_, bool>(
                "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
                WHERE pid=$1 AND datname=current_database() AND usename=current_user
                  AND pid<>pg_backend_pid()",
            )
            .bind(blocked)
            .fetch_one(&pool)
            .await?;
            assert!(terminated);
            tokio::time::timeout(Duration::from_secs(5), async {
                while sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT FROM pg_stat_activity WHERE pid=$1 AND datname=current_database())"
                ).bind(blocked).fetch_one(&pool).await? {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Ok::<_, sqlx::Error>(())
            }).await??;
            let recovered = prepare_refresh(&state).await?;
            assert!(matches!(recovered, PreparedRefresh::Reclassified(_)));
            let (next_snapshot, _) = apply_refresh(&mut state, Filter::default(), Ok(recovered));
            assert!(matches!(
                next_snapshot,
                WorkerEvent::Snapshot {
                    total: 1,
                    error: None,
                    ..
                }
            ));
            pool.close().await;
            drop(state);
            fixture.finish().await
        })
    }

    #[test]
    fn source_cursor_pages_sparse_matches_once_and_in_order() {
        let mut deployed = Deployed::default();
        deployed.replace_rows((0..1201).map(|index| row(index, index % 2 == 0)).collect());
        let filter = Filter {
            query: "keep".to_owned(),
            ..Filter::default()
        };

        let (first, total, next) = first_page(&deployed, &filter);
        assert_eq!((first.len(), total, next), (PAGE_LIMIT, 601, Some(1000)));
        let (last, inner_next) =
            following_page(&deployed, &filter, next.unwrap_or(usize::MAX), 101);
        assert_eq!((last.len(), inner_next), (101, None));
        let ids: Vec<_> = first
            .iter()
            .chain(&last)
            .map(|row| row.id.as_str())
            .collect();
        assert_eq!(ids.len(), 601);
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn source_cursor_does_not_offer_an_empty_page_at_the_boundary() {
        let mut deployed = Deployed::default();
        deployed.replace_rows((0..PAGE_LIMIT).map(|index| row(index, true)).collect());
        let (rows, total, next) = first_page(&deployed, &Filter::default());
        assert_eq!(
            (rows.len(), total, next),
            (PAGE_LIMIT, PAGE_LIMIT as u64, None)
        );
    }
}

pub(super) async fn query_page(
    state: &mut WorkerState,
    node: GraphNode,
    group: GroupPageRequest,
) -> WorkerEvent {
    if let Some(error) = &state.portable_rejection {
        return scoped_graph_failure(&node, error.message.clone());
    }
    let WorkerSource::Database(source) = &state.source else {
        return scoped_graph_failure(&node, super::portable::GRAPH_UNAVAILABLE.to_owned());
    };
    match postgres_group_page(&source.database, &node, &group).await {
        Ok(graph) => WorkerEvent::Graph { graph, error: None },
        Err(error) => scoped_graph_failure(&node, error),
    }
}

#[test]
fn database_refresh_rechecks_file_evidence_even_when_the_database_is_unchanged() {
    assert!(!needs_reclassification(false, |_| false));
    assert!(needs_reclassification(true, |_| false));
    for file in [
        "CMDB_UI_EDGE_FILE",
        "CMDB_UI_TAG_FILE",
        "CMDB_UI_CUSTOMER_KEYS",
    ] {
        assert!(needs_reclassification(false, |name| name == file));
    }
}
