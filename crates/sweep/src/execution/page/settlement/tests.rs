use super::*;
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::*};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn scope(service: &str, operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?)
}

async fn seed(store: &PgStore, sweep: &SweepId, scope: ScopeKey) -> TestResult<WorkLease> {
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
        .await?;
    Ok(store
        .claim(sweep, now_ms()?, 60_000)
        .await?
        .ok_or("work absent")?)
}

async fn fixture() -> TestResult<(TestDatabase, PgStore, SweepId, WorkLease)> {
    fixture_for(
        "organizations",
        "2016-11-28",
        &["ListAccounts"],
        "ListAccounts",
    )
    .await
}

async fn fixture_for(
    service: &str,
    date: &str,
    operations: &[&str],
    operation: &str,
) -> TestResult<(TestDatabase, PgStore, SweepId, WorkLease)> {
    let compiled = crate::consumer_fixture::compile(service, date, operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let sweep = SweepId::new("absence-settlement".to_owned())?;
    let lease = seed(&store, &sweep, scope(service, operation)?).await?;
    Ok((database, store, sweep, lease))
}

#[test]
fn reviewed_absence_only_proves_empty_before_a_continuation() {
    assert_eq!(absence_outcome(false), StoredOutcome::Complete);
    assert_eq!(absence_outcome(true), StoredOutcome::Partial);
}
#[test]
fn continued_scope_failures_remain_partial_and_non_authoritative() {
    let errors = [
        SweepError::Api(inventory_engine::limiter::ApiError::Permanent(
            "AWS service failure: Fatal (OptInRequired): secret".to_owned(),
        )),
        SweepError::Api(inventory_engine::limiter::ApiError::Denied(
            "denied".to_owned(),
        )),
        SweepError::Api(inventory_engine::limiter::ApiError::EndpointAbsent),
        SweepError::Api(inventory_engine::limiter::ApiError::UnsupportedType(
            "unsupported".to_owned(),
        )),
        SweepError::Api(inventory_engine::limiter::ApiError::Transient(
            "transport".to_owned(),
        )),
    ];
    assert!(
        errors
            .iter()
            .all(|error| failure_outcome(error, true) == StoredOutcome::Partial)
    );
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_committed_prefix_when_service_becomes_absent_then_no_complete_freshness_is_stamped()
-> TestResult {
    use sha2::{Digest, Sha256};

    let (database, store, sweep, lease) = fixture().await?;
    assert!(lease.token().is_none());
    let checkpoint = b"next-page";
    store
        .commit_page(PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: Some(checkpoint.to_vec()),
            continuation_digest: Some(Sha256::digest(checkpoint).into()),
            children: Vec::new(),
            done: false,
            observed_at_ms: now_ms()?,
        })
        .await?;
    let continued = store
        .claim(&sweep, now_ms()?, 60_000)
        .await?
        .ok_or("no persisted continuation")?;
    assert_eq!(continued.token(), Some(checkpoint.as_slice()));

    let error = SweepError::Absent("AWSOrganizationsNotInUseException".into());
    let detail = "scope-failure:v1:absent".to_owned();
    let summary = finish_error(&store, continued, error, None).await?;
    assert_eq!(summary.outcomes.partial, 1);
    assert_eq!(summary.outcomes.complete, 0);
    let persisted = store.sweep_summary(&sweep).await?;
    assert_eq!(persisted.complete_scopes, 0);
    assert_eq!(persisted.partial_scopes, 1);
    assert_eq!(persisted.work_pending, 0);
    let reader =
        inventory_read::Reader::open(database.url(), inventory_read::ReaderOptions::default())
            .await?;
    let cancel = tokio_util::sync::CancellationToken::new();
    let report = reader.scope_freshness(now_ms()?, 10, &cancel).await?;
    assert_eq!(report.scopes.len(), 1);
    assert_eq!(
        report.scopes[0].failure_reason,
        Some(inventory_read::model::ScopeFailureReason::Absent)
    );
    assert_eq!(report.scopes[0].outcome, ScopeOutcome::Partial);
    reader.close().await;

    assert_eq!(stored_reasons(database.url()).await?, [Some(detail)]);

    let mut connection = PgConnection::connect(database.url()).await?;
    let freshness: i64 =
        sqlx::query_scalar("SELECT last_complete FROM inventory.work_queue WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .fetch_one(&mut connection)
            .await?;
    assert_eq!(freshness, -1);
    connection.close().await?;
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_absent_feature_when_settled_then_durable_scope_completes_without_resources()
-> TestResult {
    let (database, store, sweep, lease) = fixture().await?;
    let counters = crate::metrics::Accumulators::default();
    counters.begin_collection(0, None);
    let result = super::super::settled(
        &counters,
        finish_error(
            &store,
            lease,
            SweepError::Absent("AWSOrganizationsNotInUseException".into()),
            None,
        )
        .await,
    )?
    .summary;
    let mut metrics = crate::SweepMetrics::default();
    crate::metrics::complete(&mut metrics, &counters, Default::default(), None);
    assert!(
        metrics
            .phase_timing
            .and_then(|timing| timing.final_commit_ms)
            .is_some()
    );
    assert_eq!(metrics.store_commits, 0);
    assert_eq!(result.outcomes.complete, 1);
    assert_eq!(result.outcomes.failed, 0);
    assert_eq!(result.rows, 0);
    let stored = store.sweep_summary(&sweep).await?;
    assert_eq!(stored.complete_scopes, 1);
    assert_eq!(stored.work_pending, 0);
    assert_eq!(stored_reasons(database.url()).await?, [None]);
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_confirmed_dns_absence_when_settled_then_scope_is_unobserved_without_claiming_nxdomain()
-> TestResult {
    let (database, store, sweep, lease) = fixture().await?;
    let error = inventory_sdk_runtime::test_support::confirmed_dns_absence()
        .await
        .map_err(std::io::Error::other)?;
    assert_eq!(error, inventory_engine::limiter::ApiError::EndpointAbsent);

    let result = finish_error(&store, lease, SweepError::Api(error), None).await?;

    let reported = (result.outcomes.unobserved, result.outcomes.failed);
    let stored = store.sweep_summary(&sweep).await?;
    let persisted = (stored.unobserved_scopes, stored.failed_scopes);
    if reported != (1, 0) || persisted != (1, 0) {
        return Err(format!(
            "expected one unobserved and no failed scopes, reported {reported:?}, stored {persisted:?}"
        )
        .into());
    }
    let reasons = stored_reasons(database.url()).await?;
    let expected = [Some("scope-failure:v1:dns".to_owned())];
    if reasons != expected {
        return Err(format!("expected stored reason {expected:?}, got {reasons:?}").into());
    }
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_confirmed_disabled_service_when_settled_then_scope_stays_inaccessible() -> TestResult
{
    let (database, store, _, lease) = fixture().await?;
    let error = SweepError::Api(inventory_engine::limiter::ApiError::Permanent(
        "AWS service failure: Fatal (OptInRequired): secret-value".to_owned(),
    ));

    let result = finish_error(&store, lease, error, None).await?;

    assert_eq!(result.outcomes.inaccessible, 1);
    assert_eq!(result.outcomes.complete, 0);
    assert_eq!(
        stored_reasons(database.url()).await?,
        [Some("scope-failure:v1:disabled:OptInRequired".to_owned())]
    );
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_access_denied_when_settled_then_scope_is_not_reported_as_empty() -> TestResult {
    let (database, store, sweep, lease) = fixture_for(
        "iam",
        "2010-05-08",
        &["ListUsers", "GetLoginProfile"],
        "GetLoginProfile",
    )
    .await?;
    let error = SweepError::Api(inventory_engine::limiter::ApiError::Denied(
        "AccessDeniedException".into(),
    ));
    let result = finish_error(&store, lease, error, None).await?;
    assert_eq!(result.outcomes.inaccessible, 1);
    assert_eq!(result.outcomes.complete, 0);
    let stored = store.sweep_summary(&sweep).await?;
    assert_eq!(stored.complete_scopes, 0);
    assert_eq!(stored.work_pending, 0);
    assert_eq!(
        stored_reasons(database.url()).await?,
        [Some("scope-failure:v1:denied".to_owned())]
    );
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_missing_login_profile_when_settled_then_only_its_scope_completes() -> TestResult {
    let (database, store, sweep, lease) = fixture_for(
        "iam",
        "2010-05-08",
        &["ListUsers", "GetLoginProfile"],
        "GetLoginProfile",
    )
    .await?;
    let result = finish_error(
        &store,
        lease,
        SweepError::Absent("NoSuchEntity".into()),
        None,
    )
    .await?;
    assert_eq!(result.outcomes.complete, 1);
    assert_eq!(result.outcomes.failed, 0);
    assert_eq!(result.rows, 0);
    let stored = store.sweep_summary(&sweep).await?;
    assert_eq!(stored.complete_scopes, 1);
    assert_eq!(stored.work_pending, 0);
    assert_eq!(stored_reasons(database.url()).await?, [None]);
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_an_invalid_sdk_success_response_when_settled_then_scope_failure_is_durable()
-> TestResult {
    use crate::{
        execution::test_transport::Resources,
        sdk_test_support::{ReplayResponse, SdkReplay},
    };
    let compiled =
        crate::consumer_fixture::compile("organizations", "2016-11-28", &["ListAccounts"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("organizations", "ListAccounts")
        .ok_or("ListAccounts plan absent")?;
    let (database, store, _sweep, lease) = fixture().await?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("application/x-amz-json-1.1"),
    );
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::OK,
        headers,
        b"{".to_vec(),
    )])
    .await?;
    let resources =
        Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &store, &progress)?;
    let prepared = preparation::prepare(&context, &lease, plan, &cursor::Cursor::default()).await?;
    let Err(error) = prepared
        .send(&context, plan, prepared.schedule(&context, plan))
        .await
    else {
        return Err("invalid SDK response unexpectedly succeeded".into());
    };
    assert!(matches!(
        &error,
        crate::SweepError::Api(inventory_engine::limiter::ApiError::Permanent(_))
    ));

    let result = finish_error(&store, lease, error, Some("ListAccountsResponse")).await?;

    assert_eq!(result.outcomes.failed, 1);
    assert_eq!(
        stored_reasons(database.url()).await?,
        [Some("scope-failure:v1:decode".to_owned())]
    );
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and pinned AWS models"]
async fn given_audit_manager_setup_prerequisite_when_replayed_then_durable_scope_stays_inaccessible()
-> TestResult {
    use crate::{
        execution::test_transport::{Resources, lease},
        sdk_test_support::{ReplayResponse, SdkReplay},
    };
    let service = "auditmanager";
    let operation = "ListAssessments";
    let message = "Please complete AWS Audit Manager setup from home page to enable this action in this account.";
    let compiled = crate::consumer_fixture::compile(service, "2017-07-25", &[operation])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup(service, operation)
        .ok_or("audit plan absent")?;
    let (database, store, lease) = lease(&catalog, plan, Region::parse("us-east-1")?).await?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        "x-amzn-errortype",
        http::HeaderValue::from_static("AccessDeniedException"),
    );
    let replay = SdkReplay::new([ReplayResponse::new(
        http::StatusCode::FORBIDDEN,
        headers,
        serde_json::to_vec(&serde_json::json!({"message": message}))?,
    )])
    .await?;
    let resources =
        Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &store, &progress)?;
    let prepared = preparation::prepare(&context, &lease, plan, &cursor::Cursor::default()).await?;
    let Err(error) = prepared
        .send(&context, plan, prepared.schedule(&context, plan))
        .await
    else {
        return Err("setup denial unexpectedly succeeded".into());
    };
    let result = finish_error(&store, lease, error, None).await?;

    assert_eq!(result.outcomes.inaccessible, 1);
    assert_eq!(result.outcomes.complete, 0);
    let reasons = stored_reasons(database.url()).await?;
    assert_eq!(
        reasons.as_slice(),
        [Some("scope-failure:v1:prerequisite".to_owned())]
    );
    let reader =
        inventory_read::Reader::open(database.url(), inventory_read::ReaderOptions::default())
            .await?;
    let cancel = tokio_util::sync::CancellationToken::new();
    let report = reader.scope_freshness(now_ms()?, 10, &cancel).await?;
    assert_eq!(report.scopes.len(), 1);
    assert_eq!(
        report.scopes[0].failure_reason,
        Some(inventory_read::model::ScopeFailureReason::Prerequisite)
    );
    assert_eq!(report.scopes[0].provider_code, None);
    assert!(!serde_json::to_string(&report)?.contains("AWS Audit Manager setup"));
    reader.close().await;
    store.close().await;
    Ok(database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_denied_disabled_provider_code_when_settled_then_freshness_keeps_its_class()
-> TestResult {
    let (database, store, _sweep, lease) = fixture().await?;
    let error = SweepError::Api(inventory_engine::limiter::ApiError::Denied(
        "AWS service failure: Fatal (OptInRequired): private account".to_owned(),
    ));
    let result = finish_error(&store, lease, error, None).await?;
    assert_eq!(result.outcomes.inaccessible, 1);
    assert_eq!(result.outcomes.complete, 0);

    let reader =
        inventory_read::Reader::open(database.url(), inventory_read::ReaderOptions::default())
            .await?;
    let cancel = tokio_util::sync::CancellationToken::new();
    let report = reader.scope_freshness(now_ms()?, 10, &cancel).await?;
    assert_eq!(report.scopes.len(), 1);
    assert_eq!(
        report.scopes[0].failure_reason,
        Some(inventory_read::model::ScopeFailureReason::ConfirmedDisabled)
    );
    assert_eq!(
        report.scopes[0].provider_code,
        Some(inventory_read::model::ScopeProviderCode::OptInRequired)
    );
    assert!(!serde_json::to_string(&report)?.contains("private account"));
    reader.close().await;
    store.close().await;
    Ok(database.finish().await?)
}

async fn stored_reasons(url: &str) -> TestResult<Vec<Option<String>>> {
    let mut connection = PgConnection::connect(url).await?;
    let reasons = sqlx::query_scalar("SELECT detail FROM inventory.scope_outcomes")
        .fetch_all(&mut connection)
        .await?;
    connection.close().await?;
    Ok(reasons)
}

#[test]
fn failed_settlements_do_not_mark_final_commit_timing() -> TestResult {
    let counters = crate::metrics::Accumulators::default();
    counters.begin_collection(0, None);
    assert!(super::super::settled(&counters, Err(SweepError::Operation("failure"))).is_err());
    super::super::settled(&counters, Ok(SweepSummary::default()))?;
    let mut metrics = crate::SweepMetrics::default();
    crate::metrics::complete(&mut metrics, &counters, Default::default(), None);
    assert_eq!(
        metrics
            .phase_timing
            .ok_or("missing phase timing")?
            .final_commit_ms,
        None
    );
    Ok(())
}
