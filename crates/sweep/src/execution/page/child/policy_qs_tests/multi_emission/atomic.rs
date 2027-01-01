use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay};
use crate::{ScopeOutcomes, SweepSummary, execution::page};
use sqlx::Row;

pub(super) struct Driver;

impl Driver {
    pub(super) async fn new(_home: &RegionId) -> TestResult<Self> {
        Ok(Self)
    }

    pub(super) async fn commit(
        &self,
        scenario: &Scenario<'_, '_>,
        catalog: &RuntimeCatalog<'_>,
        lease: WorkLease,
        status: &str,
        keys: &str,
    ) -> TestResult<SweepSummary> {
        assert_eq!(lease.scope().operation().as_str(), "GetDNSSEC");
        let plan = fixture::plan(catalog, "route-53", "GetDNSSEC")?;
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("text/xml"),
        );
        let response_body =
            format!("<GetDNSSECResponse>{status}{keys}</GetDNSSECResponse>").into_bytes();
        let replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            headers,
            response_body,
        )])
        .await?;
        let resources = crate::execution::test_transport::Resources::with_endpoint(
            scenario.home.as_str(),
            replay.endpoint(),
            replay.ca_pem(),
        )
        .await?;
        let progress = crate::control::Progress::new(None);
        let context = resources.runtime(catalog, &scenario.store, &progress)?;
        let prepared =
            page::preparation::prepare(&context, &lease, plan, &cursor::Cursor::default()).await?;
        let record = input::merge_input(&prepared.base, &prepared.fields)?;
        let region = prepared.region.clone();
        let (response, canonical) = prepared
            .send(&context, plan, prepared.schedule(&context, plan))
            .await?;
        assert_eq!(canonical, record);
        let captured = replay
            .captured_requests()?
            .into_iter()
            .next()
            .ok_or("SDK replay captured no request")?;
        assert_eq!(captured.method, http::Method::GET);
        assert!(captured.uri.path().ends_with("/dnssec"));
        let request = PageRequest { record, region };
        let ancestry = page::preparation::ancestry(lease.context(), lease.scope().context())?;
        let setup = page::PageSetup {
            plan,
            ancestry,
            cursor: cursor::Cursor::decode(lease.token())?,
        };
        let paged = page::commit_response(&context, lease, false, setup, response, request).await?;
        Ok(paged.summary)
    }
}

pub(super) fn failed() -> SweepSummary {
    SweepSummary {
        scopes: 1,
        outcomes: ScopeOutcomes {
            failed: 1,
            ..ScopeOutcomes::default()
        },
        ..SweepSummary::default()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Checkpoint {
    Current,
    AfterFailure,
}

type Rows = Vec<Vec<Option<String>>>;
pub(super) type Snapshot = Vec<(String, Rows)>;

pub(super) async fn snapshot(
    scenario: &Scenario<'_, '_>,
    checkpoint: Checkpoint,
) -> TestResult<Snapshot> {
    let reader = crate::test_store::reader(&scenario.database).await?;
    if matches!(checkpoint, Checkpoint::AfterFailure) {
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state=1"
            )
            .bind(scenario.sweep.as_str())
            .fetch_one(&reader)
            .await?,
            1,
            "only the actual malformed-page lease may be finalized"
        );
    }
    let mut tables = [
        "work_queue",
        "work_tokens",
        "resources",
        "resource_facets",
        "resource_scopes",
        "resource_parents",
        "unresolved_refs",
        "edges",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    tables.extend(sqlx::query_scalar::<_, String>(
        "SELECT table_name FROM inventory.kinds WHERE kind IN(SELECT kind FROM inventory.resources) ORDER BY table_name")
        .fetch_all(&reader).await?);
    let mut snapshot = Vec::new();
    for table in tables {
        let columns =
            sqlx::query_scalar::<_, String>(
                "SELECT column_name FROM information_schema.columns WHERE table_schema='inventory' AND table_name=$1 ORDER BY ordinal_position"
            )
            .bind(&table)
            .fetch_all(&reader)
            .await?;
        assert!(
            !columns.is_empty(),
            "atomicity snapshot table is absent: inventory.{table}"
        );
        let finalize = table == "work_queue" && matches!(checkpoint, Checkpoint::AfterFailure);
        let projection = columns
            .iter()
            .map(|column| match (finalize, column.as_str()) {
                (true, "state") => {
                    "to_jsonb(CASE WHEN sweep_id=$1 AND state=1 THEN 2 ELSE state END)::text"
                        .to_owned()
                }
                (true, "lease_until") => {
                    "to_jsonb(CASE WHEN sweep_id=$1 AND state=1 THEN 0 ELSE lease_until END)::text"
                        .to_owned()
                }
                _ => format!("to_jsonb(\"{}\")::text", column),
            })
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!("SELECT {projection} FROM inventory.\"{table}\" ORDER BY {projection}");
        let query = sqlx::query(sqlx::AssertSqlSafe(sql));
        let inner_query = if finalize {
            query.bind(scenario.sweep.as_str())
        } else {
            query
        };
        let rows = inner_query
            .fetch_all(&reader)
            .await?
            .into_iter()
            .map(|row| {
                (0..row.len())
                    .map(|index| row.try_get::<Option<String>, _>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Rows, _>>()?;
        snapshot.push((table, rows));
    }
    reader.close().await;
    Ok(snapshot)
}

pub(super) async fn assert_finalized(scenario: &Scenario<'_, '_>) -> TestResult {
    let summary = scenario.store.sweep_summary(&scenario.sweep).await?;
    assert_eq!(summary.work_pending, 0);
    assert_eq!(summary.complete_scopes, 1);
    assert_eq!(summary.failed_scopes, 1);
    let reader = crate::test_store::reader(&scenario.database).await?;
    let outcomes = sqlx::query_scalar::<_, String>(
        "SELECT outcome FROM inventory.scope_outcomes WHERE sweep_id=$1 ORDER BY outcome",
    )
    .bind(scenario.sweep.as_str())
    .fetch_all(&reader)
    .await?;
    assert_eq!(outcomes, vec!["complete".to_owned(), "failed".to_owned()]);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state=2 AND lease_until=0"
        )
        .bind(scenario.sweep.as_str())
        .fetch_one(&reader)
        .await?,
        2
    );
    Ok(())
}
