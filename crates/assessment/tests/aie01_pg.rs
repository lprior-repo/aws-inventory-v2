#[path = "ais10/fixture.rs"]
mod fixture;

use fixture::{Fixture, TestResult, bare, key, plain};
use inventory_assessment::evidence::{
    e01::{AbsenceEvidence, AbsenceReason, ScopeCoverageSource, SubjectFieldSource},
    e04::{
        AgeEvidence, AgePolicy, FindingReason, FindingStatus, ResourceEligibility, ResourceInput,
        ScopeEvidence, TagEvidence, compile_intake,
    },
    estate::{EstateDisposition, EstateReason, EstateRecord},
};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ServiceId, TagObservation,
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
    assert_eq!(stored.sweep_id, "sweep-valid");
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
    fixture
        .commit("sweep-valid", ACCOUNT, REGION, 0, &[plain(ID, 0)], OBSERVED_AT)
        .await?;
    let reader = NativeReader::open(fixture.url(), NativeReadOptions::default()).await?;
    let key = key(ACCOUNT, REGION, 0, ID)?;
    let scope = operation_scope()?;
    let encoded_scope = inventory_core::inventory::page_charge::encode_scope_key(&scope)?;
    assert_initial_sweep_permits(&reader, &key, &scope, &encoded_scope).await?;

    fixture
        .commit("scope-only", ACCOUNT, REGION, 0, &[bare(ID, 0)], OBSERVED_AT + 1)
        .await?;
    assert_mismatch_and_unbound_denied(&fixture, &reader, &key, &scope, &encoded_scope).await?;

    fixture
        .commit("sweep-recovery", ACCOUNT, REGION, 0, &[plain(ID, 0)], OBSERVED_AT + 2)
        .await?;
    assert_recovered_sweep_permits(&reader, &key, &scope, &encoded_scope).await?;
    reader.close().await;
    fixture.finish().await
}
