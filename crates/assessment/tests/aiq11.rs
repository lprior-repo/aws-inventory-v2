use inventory_assessment::query::{
    q03::{ColumnSchema, QueryBudget, QueryOutcome, QueryProvenance, RelationSchema, Scalar, ScalarType, SnapshotArchive, SnapshotSchema, SnapshotTable, SnapshotTables},
    q10::{BillingPeriod, CurrencyCode, FieldRef, OwnershipMapping, RdsMapping, SourceCatalog},
    q11::{
        approve_preview, decline_preview, preview_question, run_approved_query, PreviewOutcome,
        ProviderAdapter, ProviderConsent, ProviderError, ProviderFact, ProviderField, ProviderFuture,
        ProviderOutcome, ProviderRequest, QueryRun, MAX_QUESTION_BYTES, MAX_PROVIDER_FACT_BYTES,
        MAX_PROVIDER_FIELDS, MAX_PROVIDER_VALUE_BYTES,
    },
};
use sha2::{Digest, Sha256};
use std::{error::Error, sync::{Arc, atomic::{AtomicUsize, Ordering}}};
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;
const QUESTION: &str = "unowned RDS above 500 monthly";
const EXPECTED_SQL: &str = "SELECT r.resource_key FROM resource_view AS r JOIN owner_evidence AS o ON o.resource_key = r.resource_key JOIN cost_observation AS b ON b.resource_key = r.resource_key WHERE r.kind_code = $1 AND o.proves_no_owner = TRUE AND o.complete = TRUE AND b.amount_minor > $2 AND b.currency_code = $3 AND b.period_code = $4 ORDER BY r.resource_key LIMIT 10000";
const PROVIDER_KEY: [u8; 32] = [0x91; 32];

fn field(relation: &str, column: &str) -> TestResult<FieldRef> {
    Ok(FieldRef::new(relation, column)?)
}

fn schema() -> TestResult<SnapshotSchema> {
    Ok(SnapshotSchema::new(vec![
        RelationSchema::new("resource_view", vec![
            ColumnSchema::new("kind_code", ScalarType::Text, false),
            ColumnSchema::new("resource_key", ScalarType::Text, false),
        ]),
        RelationSchema::new("owner_evidence", vec![
            ColumnSchema::new("resource_key", ScalarType::Text, false),
            ColumnSchema::new("proves_no_owner", ScalarType::Boolean, false),
            ColumnSchema::new("complete", ScalarType::Boolean, false),
        ]),
        RelationSchema::new("cost_observation", vec![
            ColumnSchema::new("resource_key", ScalarType::Text, false),
            ColumnSchema::new("amount_minor", ScalarType::Integer, false),
            ColumnSchema::new("currency_code", ScalarType::Text, false),
            ColumnSchema::new("period_code", ScalarType::Text, false),
        ]),
    ])?)
}

fn snapshot(revision: &str, rows: usize) -> TestResult<SnapshotTables> {
    let schema = schema()?;
    let mut resources = Vec::new();
    let mut owners = Vec::new();
    let mut costs = Vec::new();
    for index in 0..rows {
        let id = format!("db-{index:02}");
        let kind = if index % 5 == 0 { "AWS::EC2::Instance" } else { "AWS::RDS::DBInstance" };
        let absent = index % 4 != 1;
        let complete = index % 6 != 2;
        let amount = match index % 4 { 0 => 49_999, 1 => 50_000, 2 => 50_001, _ => 75_000 };
        resources.push(vec![Scalar::Text(kind.into()), Scalar::Text(id.clone().into())]);
        owners.push(vec![Scalar::Text(id.clone().into()), Scalar::Boolean(absent), Scalar::Boolean(complete)]);
        costs.push(vec![Scalar::Text(id.into()), Scalar::Integer(amount), Scalar::Text("USD".into()), Scalar::Text("2026-01".into())]);
    }
    Ok(SnapshotTables::new(schema, vec![
        SnapshotTable::new("resource_view", resources),
        SnapshotTable::new("owner_evidence", owners),
        SnapshotTable::new("cost_observation", costs),
    ], QueryProvenance::new(revision, 1_767_225_600_000, [0x2a; 32]))?)
}

fn sources(schema: &SnapshotSchema) -> TestResult<SourceCatalog> {
    let rds = RdsMapping::new(field("resource_view", "kind_code")?, "AWS::RDS::DBInstance", field("resource_view", "resource_key")?)?;
    let ownership = OwnershipMapping::new(
        field("owner_evidence", "resource_key")?,
        field("owner_evidence", "proves_no_owner")?,
        field("owner_evidence", "complete")?,
    );
    let billing = inventory_assessment::query::q10::BillingMapping::new(
        field("cost_observation", "resource_key")?,
        field("cost_observation", "amount_minor")?,
        field("cost_observation", "currency_code")?,
        field("cost_observation", "period_code")?,
    );
    Ok(SourceCatalog::new_reviewed(schema, rds, ownership, Some(billing))?)
}

fn preview_query_from_archive<'a>(make_archive: &'a SnapshotArchive, sources: &SourceCatalog, requested: &[ProviderField]) -> TestResult<inventory_assessment::query::q11::QueryPreview<'a>> {
    let context = inventory_assessment::query::q10::QuestionContext::new(
        Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?),
    );
    match preview_question(QUESTION, &context, sources, make_archive, 1_767_225_600_000, requested)? {
        PreviewOutcome::Ready(make_preview) => Ok(*make_preview),
        other => Err(format!("expected a reviewed query preview, got {other:?}").into()),
    }
}

fn build_archive(revision: &str, rows: usize) -> TestResult<(SnapshotArchive, SourceCatalog)> {
    let snapshot = snapshot(revision, rows)?;
    let sources = sources(snapshot.schema())?;
    Ok((SnapshotArchive::new(vec![snapshot])?, sources))
}

fn expected_ids(rows: usize) -> Vec<String> {
    (0..rows)
        .filter(|index| index % 5 != 0 && index % 4 != 1 && index % 6 != 2)
        .filter(|index| matches!(index % 4, 2 | 3))
        .map(|index| format!("db-{index:02}"))
        .collect()
}

fn actual_ids(run: &QueryRun<'_>) -> TestResult<Vec<String>> {
    match &run.query {
        QueryOutcome::Complete { rows, provenance, .. } => {
            assert_eq!(provenance.revision_id, run.pinned_revision.revision_id());
            assert_eq!(provenance.revision_time_ms, run.pinned_revision.revision_time_ms());
            assert_eq!(provenance.catalog_digest, *run.pinned_revision.catalog_digest());
            rows.iter().map(|row| match row.0.first() {
                Some(Scalar::Text(value)) => Ok(value.to_string()),
                other => Err(format!("unexpected identifier cell {other:?}").into()),
            }).collect()
        }
        other => Err(format!("expected complete offline query: {other:?}").into()),
    }
}

#[test]
fn provider_fact_rejects_control_character_values() -> TestResult {
    let control = "region\u{0085}";
    let result = ProviderFact::from_minimized(
        String::from("ab").repeat(32),
        vec![(ProviderField::Region, Arc::from(control))],
    );
    assert_eq!(result, Err(ProviderError::ResponseScope));
    let uppercase = ProviderFact::from_minimized(
        String::from("AB").repeat(32),
        vec![(ProviderField::Region, Arc::from("us-east-1"))],
    );
    assert_eq!(uppercase, Err(ProviderError::ResponseScope));
    Ok(())
}

#[test]
fn provider_fact_codec_rejects_each_field_value_over_its_limit() -> TestResult {
    for (code, limit) in [(1, 64), (2, 128), (3, 128), (4, 64)] {
        let mut wire = vec![1];
        wire.extend_from_slice("ef".repeat(32).as_bytes());
        wire.push(1);
        wire.push(code);
        wire.extend_from_slice(&u16::try_from(limit + 1)?.to_le_bytes());
        wire.extend(std::iter::repeat_n(b'x', limit + 1));
        assert_eq!(ProviderFact::decode(&wire), Err(ProviderError::InvalidWire));
    }
    Ok(())
}

#[test]
fn provider_fact_codec_checks_truncation_bounds_and_exact_round_trip() -> TestResult {
    let value = Arc::<str>::from("us-east-1");
    let digest = "ab".repeat(32);
    let mut wire = vec![1];
    wire.extend_from_slice(digest.as_bytes());
    wire.push(1);
    wire.push(1);
    wire.extend_from_slice(&u16::try_from(value.len())?.to_le_bytes());
    wire.extend_from_slice(value.as_bytes());
    let fact = ProviderFact::decode(&wire)?;
    assert_eq!(fact.identifier(), digest);
    assert_eq!(fact.fields(), &[(ProviderField::Region, value)]);
    assert_eq!(ProviderFact::decode(&wire[..wire.len() - 1]), Err(ProviderError::InvalidWire));
    let mut trailing = wire;
    trailing.push(0);
    assert_eq!(ProviderFact::decode(&trailing), Err(ProviderError::InvalidWire));
    let mut maximum = vec![1];
    maximum.extend_from_slice("cd".repeat(32).as_bytes());
    maximum.push(4);
    for (code, length) in [(1, 64), (2, MAX_PROVIDER_VALUE_BYTES), (3, MAX_PROVIDER_VALUE_BYTES), (4, 64)] {
        maximum.push(code);
        maximum.extend_from_slice(&u16::try_from(length)?.to_le_bytes());
        maximum.extend(std::iter::repeat_n(b'x', length));
    }
    assert_eq!(maximum.len(), MAX_PROVIDER_FACT_BYTES);
    assert_eq!(ProviderFact::decode(&maximum)?.fields().len(), MAX_PROVIDER_FIELDS);
    maximum.push(0);
    assert_eq!(ProviderFact::decode(&maximum), Err(ProviderError::InvalidWire));
    Ok(())
}
#[test]
fn question_and_provider_field_limits_are_inclusive() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-limits", 1)?;
    let context = inventory_assessment::query::q10::QuestionContext::new(
        Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?),
    );
    let exact_limit = format!("{}{}", QUESTION, " ".repeat(MAX_QUESTION_BYTES - QUESTION.len()));
    let maximum_fields = [
        ProviderField::Region,
        ProviderField::InstanceType,
        ProviderField::Engine,
        ProviderField::Status,
    ];
    assert!(matches!(
        preview_question(QUESTION, &context, &source_catalog, &make_archive, 1_767_225_600_000, &maximum_fields)?,
        PreviewOutcome::Ready(_),
    ));
    assert!(matches!(
        preview_question(&exact_limit, &context, &source_catalog, &make_archive, 1_767_225_600_000, &maximum_fields)?,
        PreviewOutcome::Ready(_),
    ));
    assert_eq!(
        preview_question("", &context, &source_catalog, &make_archive, 1_767_225_600_000, &[]).err(),
        Some(inventory_assessment::query::q11::PreviewError::QuestionLimit),
    );
    assert_eq!(
        preview_question("unowned RDS\nabove 500 monthly", &context, &source_catalog, &make_archive, 1_767_225_600_000, &[]).err(),
        Some(inventory_assessment::query::q11::PreviewError::QuestionLimit),
    );
    assert_eq!(
        preview_question(&format!("{exact_limit} "), &context, &source_catalog, &make_archive, 1_767_225_600_000, &[]).err(),
        Some(inventory_assessment::query::q11::PreviewError::QuestionLimit),
    );
    assert_eq!(
        preview_question(QUESTION, &context, &source_catalog, &make_archive, 1_767_225_600_000, &[ProviderField::Region, ProviderField::Region]).err(),
        Some(inventory_assessment::query::q11::PreviewError::ProviderFields),
    );
    let excess_fields = [
        ProviderField::Region,
        ProviderField::InstanceType,
        ProviderField::Engine,
        ProviderField::Status,
        ProviderField::Region,
    ];
    assert_eq!(
        preview_question(QUESTION, &context, &source_catalog, &make_archive, 1_767_225_600_000, &excess_fields).err(),
        Some(inventory_assessment::query::q11::PreviewError::ProviderFields),
    );
    Ok(())
}

#[tokio::test]
async fn bounded_generated_snapshot_sizes_match_independent_oracle() -> TestResult {
    for rows in 0..=32 {
        let revision = format!("generated-{rows}");
        let (make_archive, source_catalog) = build_archive(&revision, rows)?;
        let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &[])?;
        let run = run_approved_query(&make_preview, approve_preview(&make_preview), None, None, QueryBudget::default(), &CancellationToken::new()).await?;
        let expected = expected_ids(rows);
        assert_eq!(actual_ids(&run)?, expected);
        assert_eq!(run.cited_ids, Some(expected));
        assert_eq!(run.pinned_revision.revision_id(), revision);
    }
    Ok(())
}

#[tokio::test]
async fn reviewed_plan_is_bound_to_exact_sql_snapshot_and_as_of_time() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-r", 17)?;
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &[])?;
    assert_eq!(make_preview.exact_sql(), EXPECTED_SQL);
    assert_eq!(make_preview.typed_binds(), &[
        Scalar::Text("AWS::RDS::DBInstance".into()), Scalar::Integer(50_000),
        Scalar::Text("USD".into()), Scalar::Text("2026-01".into()),
    ]);
    assert_eq!(make_preview.pinned_revision().revision_id(), "revision-r");
    assert_eq!(make_preview.pinned_revision().catalog_digest(), &[0x2a; 32]);
    assert_eq!(make_preview.pinned_revision().as_of_ms(), 1_767_225_600_000);
    let context = inventory_assessment::query::q10::QuestionContext::new(
        Some(CurrencyCode::USD), Some(BillingPeriod::new(2026, 1)?),
    );
    assert_eq!(
        preview_question(QUESTION, &context, &source_catalog, &make_archive, 0, &[])?,
        PreviewOutcome::Unavailable(inventory_assessment::query::q03::AsOfError::NoRevisionAtOrBefore),
    );
    let (next_archive, next_sources) = build_archive("revision-r-next", 18)?;
    let changed_revision = preview_query_from_archive(&next_archive, &next_sources, &[])?;
    assert_eq!(
        run_approved_query(&changed_revision, approve_preview(&make_preview), None, None, QueryBudget::default(), &CancellationToken::new()).await.err(),
        Some(inventory_assessment::query::q11::ExecutionReject::ApprovalDoesNotMatchPlan),
    );
    let (separate_archive, separate_sources) = build_archive("revision-r", 17)?;
    let separate_preview = preview_query_from_archive(&separate_archive, &separate_sources, &[])?;
    assert_eq!(
        run_approved_query(&separate_preview, approve_preview(&make_preview), None, None, QueryBudget::default(), &CancellationToken::new()).await.err(),
        Some(inventory_assessment::query::q11::ExecutionReject::RevisionDoesNotMatchPlan),
    );
    Ok(())
}

#[tokio::test]
async fn cancelling_pending_provider_suppresses_all_publication() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-cancel-race", 17)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let cancel = CancellationToken::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = PendingProvider { calls: calls.clone(), cancel: cancel.clone() };
    let run = run_approved_query(
        &make_preview,
        approve_preview(&make_preview),
        Some(&consent),
        Some(&mut adapter),
        QueryBudget::default(),
        &cancel,
    ).await?;
    assert_eq!(run.query, QueryOutcome::Cancelled);
    assert_eq!(run.cited_ids, None);
    assert_eq!(run.provider, ProviderOutcome::Cancelled);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    Ok(())
}

struct PendingProvider {
    calls: Arc<AtomicUsize>,
    cancel: CancellationToken,
}

impl ProviderAdapter for PendingProvider {
    fn fetch_minimized<'a>(&'a mut self, _: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.cancel.cancel();
            std::future::pending().await
        })
    }
}

#[tokio::test]
async fn provider_request_without_consent_keeps_approved_local_results() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-no-consent", 17)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    let result = run_approved_query(
        &make_preview, approve_preview(&make_preview), None, Some(&mut adapter),
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    let expected = expected_ids(17);
    assert_eq!(actual_ids(&result)?, expected);
    assert_eq!(result.cited_ids, Some(expected));
    assert_eq!(result.provider, ProviderOutcome::ConsentWithheld);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn decline_blocks_execution_and_a_fresh_review_recovers() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-r", 17)?;
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &[])?;
    let accepted = run_approved_query(
        &make_preview, approve_preview(&make_preview), None, None,
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider {
        calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false,
    };
    assert_eq!(
        run_approved_query(&make_preview, decline_preview(), None, Some(&mut adapter), QueryBudget::default(), &CancellationToken::new()).await.err(),
        Some(inventory_assessment::query::q11::ExecutionReject::ApprovalDeclined),
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let expected = expected_ids(17);
    assert_eq!(actual_ids(&accepted)?, expected);
    assert_eq!(accepted.cited_ids, Some(expected));
    assert_eq!(accepted.exact_sql, EXPECTED_SQL);
    assert_eq!(accepted.typed_binds, make_preview.typed_binds());
    let fresh = preview_query_from_archive(&make_archive, &source_catalog, &[])?;
    let recovered = run_approved_query(
        &fresh, approve_preview(&fresh), None, None,
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    let expected = expected_ids(17);
    assert_eq!(actual_ids(&recovered)?, expected);
    assert_eq!(recovered.cited_ids, Some(expected));
    Ok(())
}

struct CountingProvider {
    calls: Arc<AtomicUsize>,
    out_of_scope: bool,
    partial: bool,
    duplicate: bool,
}

impl ProviderAdapter for CountingProvider {
    fn fetch_minimized<'a>(&'a mut self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if request.fields() != [ProviderField::Region]
                || request.identifiers().iter().any(|identifier| {
                    identifier.len() != 64 || !identifier.bytes().all(|byte| byte.is_ascii_hexdigit())
                }) {
                return Err(ProviderError::ResponseScope);
            }
            if self.out_of_scope {
                let fact = ProviderFact::from_minimized(
                    String::from("00").repeat(32),
                    vec![(ProviderField::Region, Arc::from("us-east-1"))],
                )?;
                return Ok(vec![fact]);
            }
            let count = if self.partial { request.identifiers().len().saturating_sub(1) }
                else { request.identifiers().len() };
            let facts = request.identifiers().get(..count).ok_or(ProviderError::IdentifierLimit)?
                .iter().map(|identifier| ProviderFact::from_minimized(
                    identifier.clone(),
                    vec![(ProviderField::Region, Arc::from("us-east-1"))],
                )).collect::<Result<Vec<_>, _>>()?;
            if self.duplicate {
                let duplicate = facts.first().ok_or(ProviderError::IdentifierLimit)?.clone();
                return Ok(vec![duplicate.clone(), duplicate]);
            }
            Ok(facts)
        })
    }
}

#[tokio::test]
async fn decline_blocks_provider_and_inert_local_consent_has_no_effects() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-offline", 9)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    assert_eq!(
        run_approved_query(&make_preview, decline_preview(), Some(&consent), Some(&mut adapter), QueryBudget::default(), &CancellationToken::new()).await.err(),
        Some(inventory_assessment::query::q11::ExecutionReject::ApprovalDeclined),
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    let local_preview = preview_query_from_archive(&make_archive, &source_catalog, &[])?;
    let inert_consent = ProviderConsent::new(*local_preview.plan_hash(), local_preview.pinned_revision(), Vec::new(), PROVIDER_KEY)?;
    let inert_result = run_approved_query(
        &local_preview, approve_preview(&local_preview), Some(&inert_consent), Some(&mut adapter),
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    assert_eq!(actual_ids(&inert_result)?, expected_ids(9));
    assert_eq!(inert_result.provider, ProviderOutcome::NotRequested);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn provider_offline_keeps_local_citations_and_consent_scope_is_enforced() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-offline", 9)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let offline = run_approved_query(
        &make_preview, approve_preview(&make_preview), Some(&consent), None,
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    let expected = expected_ids(9);
    assert_eq!(actual_ids(&offline)?, expected);
    assert_eq!(offline.cited_ids, Some(expected));
    assert_eq!(offline.provider, ProviderOutcome::Offline);

    let wrong_consent = ProviderConsent::new([0; 32], make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    assert_eq!(
        run_approved_query(&make_preview, approve_preview(&make_preview), Some(&wrong_consent), Some(&mut adapter), QueryBudget::default(), &CancellationToken::new()).await.err(),
        Some(inventory_assessment::query::q11::ExecutionReject::ProviderConsentDoesNotMatchPlan),
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn incomplete_local_results_never_request_provider_facts() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-incomplete", 9)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    let run = run_approved_query(
        &make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut adapter),
        QueryBudget { max_rows: 1, ..QueryBudget::default() }, &CancellationToken::new(),
    ).await?;
    assert!(matches!(run.query, QueryOutcome::Truncated { .. }));
    assert_eq!(run.provider, ProviderOutcome::SkippedIncompleteLocalQuery);
    assert_eq!(run.cited_ids, None);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn complete_local_result_requests_minimized_scoped_provider_facts() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-provider", 9)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    let run = run_approved_query(
        &make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut adapter),
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    assert_eq!(actual_ids(&run)?, expected_ids(9));
    let expected_facts = expected_ids(9).iter().map(|identifier| -> TestResult<ProviderFact> {
        Ok(ProviderFact::from_minimized(
            provider_identifier(identifier, run.plan_hash, PROVIDER_KEY)?,
            vec![(ProviderField::Region, Arc::from("us-east-1"))],
        )?)
    }).collect::<Result<Vec<_>, _>>()?;
    assert_eq!(run.provider, ProviderOutcome::Complete(expected_facts));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[tokio::test]
async fn cancellation_before_provider_dispatch_has_no_publication() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-cancelled", 9)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: false, partial: false, duplicate: false };
    let cancel = CancellationToken::new();
    cancel.cancel();
    let run = run_approved_query(
        &make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut adapter),
        QueryBudget::default(), &cancel,
    ).await?;
    assert_eq!(run.query, QueryOutcome::Cancelled);
    assert_eq!(run.cited_ids, None);
    assert_eq!(run.provider, ProviderOutcome::Cancelled);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[tokio::test]
async fn partial_provider_response_does_not_claim_complete_external_evidence() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-partial", 17)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let mut adapter = CountingProvider {
        calls: Arc::new(AtomicUsize::new(0)), out_of_scope: false, partial: true, duplicate: false,
    };
    let run = run_approved_query(&make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut adapter), QueryBudget::default(), &CancellationToken::new()).await?;
    assert_eq!(actual_ids(&run)?, expected_ids(17));
    let ProviderOutcome::Partial(facts) = run.provider else {
        return Err("expected partial provider evidence".into());
    };
    assert_eq!(facts.len(), expected_ids(17).len() - 1);
    Ok(())
}

fn provider_identifier(resource_id: &str, plan_hash: [u8; 32], key: [u8; 32]) -> TestResult<String> {
    let mut inner_pad = [0x36; 64];
    let mut outer_pad = [0x5c; 64];
    for (slot, byte) in inner_pad.iter_mut().zip(key) { *slot ^= byte; }
    for (slot, byte) in outer_pad.iter_mut().zip(key) { *slot ^= byte; }
    let mut inner = Sha256::new();
    inner.update(inner_pad.as_slice());
    inner.update(b"aws-inventory-v2:aiq11:provider-id:v2");
    inner.update(plan_hash);
    inner.update(u64::try_from(resource_id.len())?.to_le_bytes());
    inner.update(resource_id.as_bytes());
    let mut outer = Sha256::new();
    outer.update(outer_pad.as_slice());
    outer.update(inner.finalize());
    Ok(outer.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[tokio::test]
async fn provider_response_scope_mismatch_cannot_replace_local_result() -> TestResult {
    let (make_archive, source_catalog) = build_archive("revision-scope", 4)?;
    let requested = [ProviderField::Region];
    let make_preview = preview_query_from_archive(&make_archive, &source_catalog, &requested)?;
    let consent = ProviderConsent::new(*make_preview.plan_hash(), make_preview.pinned_revision(), requested.to_vec(), PROVIDER_KEY)?;
    let calls = Arc::new(AtomicUsize::new(0));
    let mut adapter = CountingProvider { calls: calls.clone(), out_of_scope: true, partial: false, duplicate: false };
    let run = run_approved_query(&make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut adapter), QueryBudget::default(), &CancellationToken::new()).await?;
    assert_eq!(actual_ids(&run)?, expected_ids(4));
    assert_eq!(run.provider, ProviderOutcome::Failed(ProviderError::ResponseScope));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let duplicate_calls = Arc::new(AtomicUsize::new(0));
    let mut duplicate_adapter = CountingProvider {
        calls: duplicate_calls.clone(), out_of_scope: false, partial: false, duplicate: true,
    };
    let duplicated = run_approved_query(
        &make_preview, approve_preview(&make_preview), Some(&consent), Some(&mut duplicate_adapter),
        QueryBudget::default(), &CancellationToken::new(),
    ).await?;
    assert_eq!(actual_ids(&duplicated)?, expected_ids(4));
    assert_eq!(duplicated.provider, ProviderOutcome::Failed(ProviderError::ResponseScope));
    assert_eq!(duplicate_calls.load(Ordering::SeqCst), 1);
    Ok(())
}
