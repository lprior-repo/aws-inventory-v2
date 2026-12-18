#[path = "ais10/fixture.rs"]
mod fixture;

use fixture::{Fixture, TestResult, key};
use inventory_assessment::evidence::{
    e01::{AbsenceEvidence, AbsenceReason, ScopeCoverageSource, SubjectFieldSource},
    e04::{
        AgeEvidence, AgePolicy, FindingReason, FindingStatus, ResourceEligibility, ResourceInput,
        ScopeEvidence, TagEvidence, compile_intake,
    },
    estate::{EstateDisposition, EstateReason, EstateRecord},
};
use inventory_core::inventory::{
    AccountId, Observation, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId, TagCoverage,
    TagObservation,
};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{
    PageCommit, SweepId, SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, WorkSpec,
};
use inventory_read::native::{NativeFilter, NativeReadOptions, NativeReader, NativeSnapshot};
use inventory_read::model::{StoredTagObservation, StoredResource};

const ACCOUNT: &str = "111111111111";
const REGION: &str = "us-east-1";
const ID: &str = "same-sweep-instance";
const OBSERVED_AT: i64 = 9_900;
const EVALUATED_AT: i64 = 10_000;

fn operation_scope() -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse(ACCOUNT)?,
        Region::parse(REGION)?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?)
}

fn deployed(key: &inventory_core::inventory::ResourceKey) -> EstateRecord {
    EstateRecord {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
        disposition: EstateDisposition::Deployed,
        reason: EstateReason::OwnerCreated,
        evidence: Default::default(),
    }
}

fn consume<'a>(
    key: &'a inventory_core::inventory::ResourceKey,
    scope: &'a ScopeKey,
    observation: &'a TagObservation,
    field: &'a StoredTagObservation,
    scope_source: &'a ScopeCoverageSource<'a>,
) -> TestResult<(FindingStatus, Option<AbsenceReason>)> {
    let field_source = SubjectFieldSource::from_stored(key, scope, observation, field)
        .map_err(source_error)?;
    let field_sources = [field_source];
    let deployment = deployed(key);
    let absence = AbsenceEvidence {
        resource: key,
        deployment: Some(&deployment),
        field_sources: &field_sources,
        scope_source: Some(scope_source),
    };
    let resources = [ResourceInput {
        key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(1),
            evaluated_at_ms: EVALUATED_AT,
        },
        source_scope: scope,
        tags: TagEvidence::Observed(observation),
        absence: Some(&absence),
        maximum_field_age_ms: 500,
    }];
    let scopes = [ScopeEvidence {
        scope,
        outcome: scope_source.outcome(),
    }];
    let plan = compile_intake(AgePolicy::new(0)?, &resources, &[], &[], &scopes)?;
    let finding = plan.finding_for(key).ok_or("intake omitted resource")?;
    let reason = match finding.reason {
        FindingReason::Deployment(reason) => Some(reason),
        _ => None,
    };
    Ok((finding.status, reason))
}

fn assert_unknown(
    actual: (FindingStatus, Option<AbsenceReason>),
    reason: AbsenceReason,
) {
    assert_eq!(actual, (FindingStatus::Unknown, Some(reason)));
}

fn source_error(reason: AbsenceReason) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{reason:?}"))
}

fn complete_observation(
    row: &StoredResource,
) -> Result<TagObservation, Box<dyn std::error::Error>> {
    let tags = row
        .tags
        .iter()
        .map(|tag| inventory_core::inventory::Tag::new(&tag.key, &tag.value))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TagObservation::new(
        row.key.clone(),
        row.tag_observation
            .as_ref()
            .ok_or("missing stored tag observation")?
            .coverage,
        tags,
    )?)
}

async fn observe(
    snapshot: &mut NativeSnapshot,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
) -> TestResult<(StoredResource, TagObservation, inventory_read::pg::LatestScopeObservation)> {
    let rows = snapshot
        .details(&NativeFilter::default(), &[key.clone()], 1_048_576, 1_048_576)
        .await?;
    let row = rows.into_iter().next().ok_or("missing committed resource")?;
    let observation = complete_observation(&row)?;
    let latest = snapshot
        .scope_observation(scope)
        .await?
        .ok_or("missing scope observation")?;
    Ok((row, observation, latest))
}

async fn commit_planned_scope(
    fixture: &Fixture,
    sweep_name: &str,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    tags_coverage: Option<TagCoverage>,
    at: i64,
) -> TestResult {
    let (registry, _) = fixture::catalog::registry(2, None)?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        key.account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(selection, *registry.digest(), [scope])?;
    let sweep = SweepId::new(sweep_name.to_owned())?;
    fixture
        .store
        .create_sweep_manifest_with_plan(&sweep, &key.account, &plan)
        .await?;
    fixture
        .store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?])
        .await?;
    let lease = fixture
        .store
        .claim(&sweep, at, 10_000)
        .await?
        .ok_or("missing planned-scope lease")?;
    let observation = Observation::new(
        key.clone(),
        fixture::record_with_padding(key.id.as_str(), at, 0)?,
        &Exclusions::none(),
        None,
    )?;
    let tags = tags_coverage
        .map(|coverage| TagObservation::new(key.clone(), coverage, Vec::new()))
        .transpose()?;
    fixture
        .store
        .commit_page(PageCommit {
            lease,
            observations: vec![observation],
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: tags.into_iter().collect(),
            next_token: None,
            continuation_digest: None,
            children: Vec::new(),
            done: true,
            observed_at_ms: at,
        })
        .await?;
    assert_planned_lineage(fixture, &sweep, scope, plan.authority_fingerprint()).await
}

async fn assert_planned_lineage(
    fixture: &Fixture,
    sweep: &SweepId,
    scope: &ScopeKey,
    fingerprint: [u8; 32],
) -> TestResult {
    let encoded_scope = inventory_core::inventory::page_charge::encode_scope_key(scope)?;
    let mut tx = fixture.pool.begin().await?;
    let lineage = inventory_engine::inventory::postgres::load_work_scope_lineage(
        &mut tx,
        sweep,
        &encoded_scope,
    )
    .await?;
    tx.rollback().await?;
    assert_eq!(lineage, Some((fingerprint, encoded_scope)));
    Ok(())
}

async fn fail_planned_scope(
    fixture: &Fixture,
    sweep_name: &str,
    account: &inventory_core::inventory::AccountId,
    scope: &ScopeKey,
    at: i64,
) -> TestResult {
    let (registry, _) = fixture::catalog::registry(2, None)?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(selection, *registry.digest(), [scope])?;
    let sweep = SweepId::new(sweep_name.to_owned())?;
    fixture.store.create_sweep_manifest_with_plan(&sweep, account, &plan).await?;
    fixture.store.seed_works(&[WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?]).await?;
    let lease = fixture.store.claim(&sweep, at, 10_000).await?.ok_or("missing planned-scope lease")?;
    fixture.store.finish_scope(lease, ScopeOutcome::Failed, at, Some("fixture failure")).await?;
    assert_planned_lineage(fixture, &sweep, scope, plan.authority_fingerprint()).await
}

async fn assert_failed_scope_unknown(
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
) -> TestResult {
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, latest) = observe(&mut snapshot, key, scope).await?;
    assert_eq!(latest.outcome, ScopeOutcome::Failed);
    let stored = row.tag_observation.as_ref().ok_or("missing retained tag evidence")?;
    assert_failed_scope_result(key, scope, &observation, stored, &latest)?;
    snapshot.finish().await?;
    Ok(())
}

async fn exercise_field_lineage_recovery(
    fixture: &Fixture,
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    commit_planned_scope(fixture, "sweep-valid", key, scope, Some(TagCoverage::Complete), OBSERVED_AT).await?;
    assert_initial_sweep_permits(reader, key, scope, encoded_scope).await?;
    exercise_adverse_scopes(fixture, reader, key, scope, encoded_scope).await?;
    exercise_recovery_and_failure(fixture, reader, key, scope, encoded_scope).await
}

async fn exercise_adverse_scopes(
    fixture: &Fixture,
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    commit_planned_scope(fixture, "sweep-partial", key, scope, Some(TagCoverage::Partial), OBSERVED_AT + 1).await?;
    assert_partial_field_denied(reader, key, scope).await?;
    commit_planned_scope(fixture, "scope-only", key, scope, None, OBSERVED_AT + 2).await?;
    assert_mismatch_and_unbound_denied(fixture, reader, key, scope, encoded_scope).await
}

async fn exercise_recovery_and_failure(
    fixture: &Fixture,
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    commit_planned_scope(fixture, "sweep-recovery", key, scope, Some(TagCoverage::Complete), OBSERVED_AT + 3).await?;
    assert_recovered_sweep_permits(reader, key, scope, encoded_scope).await?;
    fail_planned_scope(fixture, "scope-failed", &key.account, scope, OBSERVED_AT + 4).await?;
    assert_failed_scope_unknown(reader, key, scope).await
}

fn assert_failed_scope_result(
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    observation: &TagObservation,
    stored: &StoredTagObservation,
    latest: &inventory_read::pg::LatestScopeObservation,
) -> TestResult {
    let source = ScopeCoverageSource::from_latest(scope, latest).map_err(source_error)?;
    let field = SubjectFieldSource::from_stored(key, scope, observation, stored).map_err(source_error)?;
    let fields = [field];
    let deployment = deployed(key);
    let absence = AbsenceEvidence { resource: key, deployment: Some(&deployment), field_sources: &fields, scope_source: Some(&source) };
    let resources = [ResourceInput {
        key, eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence { created_at_ms: Some(1), evaluated_at_ms: EVALUATED_AT },
        source_scope: scope, tags: TagEvidence::Observed(observation), absence: Some(&absence),
        maximum_field_age_ms: 500,
    }];
    let scopes = [ScopeEvidence { scope, outcome: latest.outcome }];
    let plan = compile_intake(AgePolicy::new(0)?, &resources, &[], &[], &scopes)?;
    let finding = plan.finding_for(key).ok_or("intake omitted failed scope")?;
    if finding.status != FindingStatus::Unknown || finding.reason != FindingReason::Scope(ScopeOutcome::Failed) {
        return Err("failed scope was not surfaced as unknown".into());
    }
    Ok(())
}

async fn assert_initial_sweep_permits(
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, initial_scope) = observe(&mut snapshot, key, scope).await?;
    let stored = row.tag_observation.as_ref().ok_or("missing stored tag evidence")?;
    assert_eq!(initial_scope.sweep_id, stored.sweep_id);
    assert_eq!(stored.scope_key.as_deref(), Some(encoded_scope));
    let authority = ScopeCoverageSource::from_latest(scope, &initial_scope).map_err(source_error)?;
    assert_eq!(consume(key, scope, &observation, stored, &authority)?, (FindingStatus::SelectedEligible, None));
    snapshot.finish().await?;
    Ok(())
}

async fn assert_partial_field_denied(
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
) -> TestResult {
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, latest_scope) = observe(&mut snapshot, key, scope).await?;
    let stored = row.tag_observation.as_ref().ok_or("missing partial tag evidence")?;
    let authority = ScopeCoverageSource::from_latest(scope, &latest_scope).map_err(source_error)?;
    assert_unknown(consume(key, scope, &observation, stored, &authority)?, AbsenceReason::PartialField);
    snapshot.finish().await?;
    Ok(())
}


async fn assert_mismatch_and_unbound_denied(
    fixture: &Fixture,
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, latest_scope) = observe(&mut snapshot, key, scope).await?;
    let stored = row.tag_observation.as_ref().ok_or("missing retained tag evidence")?;
    let authority = ScopeCoverageSource::from_latest(scope, &latest_scope).map_err(source_error)?;
    assert_eq!(stored.sweep_id, "sweep-partial");
    assert_eq!(stored.scope_key.as_deref(), Some(encoded_scope));
    assert_eq!(latest_scope.sweep_id, "scope-only");
    assert_unknown(consume(key, scope, &observation, stored, &authority)?, AbsenceReason::SweepMismatch);
    snapshot.finish().await?;

    sqlx::query(
        "UPDATE inventory.tag_observations SET observation_sweep='', observation_scope=NULL \
         WHERE (account,region,kind,id)=($1,$2,$3,$4)",
    )
    .bind(key.account.as_str())
    .bind(key.region.as_str())
    .bind(key.kind.as_str())
    .bind(key.id.as_str())
    .execute(&fixture.pool)
    .await?;
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, latest_scope) = observe(&mut snapshot, key, scope).await?;
    let stored = row.tag_observation.as_ref().ok_or("missing legacy tag evidence")?;
    assert_eq!(stored.sweep_id, "");
    assert!(stored.scope_key.is_none());
    let authority = ScopeCoverageSource::from_latest(scope, &latest_scope).map_err(source_error)?;
    assert_unknown(consume(key, scope, &observation, stored, &authority)?, AbsenceReason::UnboundObservation);
    snapshot.finish().await?;
    Ok(())
}

async fn assert_recovered_sweep_permits(
    reader: &NativeReader,
    key: &inventory_core::inventory::ResourceKey,
    scope: &ScopeKey,
    encoded_scope: &[u8],
) -> TestResult {
    let mut snapshot = reader.snapshot().await?;
    let (row, observation, recovered_scope) = observe(&mut snapshot, key, scope).await?;
    let stored = row.tag_observation.as_ref().ok_or("missing recovered tag evidence")?;
    let authority = ScopeCoverageSource::from_latest(scope, &recovered_scope).map_err(source_error)?;
    assert_eq!(stored.sweep_id, "sweep-recovery");
    assert_eq!(stored.sweep_id, recovered_scope.sweep_id);
    assert_eq!(stored.scope_key.as_deref(), Some(encoded_scope));
    assert_eq!(consume(key, scope, &observation, stored, &authority)?, (FindingStatus::SelectedEligible, None));
    snapshot.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; exercises writer provenance through the assessment consumer"]
async fn postgres_field_and_scope_evidence_require_the_same_sweep_then_recover() -> TestResult {
    let fixture = Fixture::empty().await?;
    let reader = NativeReader::open(fixture.url(), NativeReadOptions::default()).await?;
    let key = key(ACCOUNT, REGION, 0, ID)?;
    let scope = operation_scope()?;
    let encoded_scope = inventory_core::inventory::page_charge::encode_scope_key(&scope)?;
    exercise_field_lineage_recovery(&fixture, &reader, &key, &scope, &encoded_scope).await?;
    reader.close().await;
    fixture.finish().await
}
