use super::{WorkerEvent, WorkerSource, WorkerState};
use crate::question_library::model::{Entry, from_library_error, from_outcome};
use cmdb_view::DatabaseSnapshot;
use inventory_assessment::evidence::estate::{MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS};
use inventory_assessment::query::library::{
    InventoryLibrary, InventoryRunOptions, inventory_snapshot_schema,
    projection::{
        CapturedCoverage, CapturedDetail, CapturedInventory, CapturedResource, CapturedScope,
        CapturedProjection, CoverageFailure, DetailMissingReason,
    },
    subject_fields::subject_registration,
};
use inventory_assessment::query::library::{Question, Subject};
use inventory_assessment::query::q03::QueryBudget;
use inventory_core::catalog::runtime::{ExecutionIndex, PlanPurpose, RuntimeCatalog};
use inventory_core::inventory::{AccountId, Kind, OperationId, Region, ResourceKey, ServiceId};
use inventory_core::record::{MAX_RECORD_BYTES, Record};
use inventory_read::model::{MAX_PAGE_LIMIT, resource_key};
use inventory_read::native::NativeReadContract;
use inventory_read::pg::{RecordVisitBounds, ScopeOutcomeFilter, StoredScopeOutcome};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

const RECORD_BATCH: usize = 500;
const MAX_SCOPES: usize = 100_000;
const NO_CATALOG: &str = "Questions need the AWS service catalog, and this database has none.";
const UNREADABLE_CATALOG: &str =
    "Questions need the AWS service catalog, and this database's copy can't be read.";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlannedRoot {
    service: ServiceId,
    operation: OperationId,
}

pub(super) async fn library_pass(
    state: &WorkerState,
    subject: Subject,
    question: Question,
) -> WorkerEvent {
    let WorkerSource::Database(source) = &state.source else {
        return WorkerEvent::LibraryQuestion {
            result: Err("Questions need a database source".to_owned()),
        };
    };
    let result = match source.database.snapshot().await {
        Ok(mut snapshot) => {
            let entry = run(&mut snapshot, subject, question).await;
            if let Err(error) = snapshot.finish().await {
                tracing::debug!(error = %error, "CMDB question snapshot did not finish cleanly");
            }
            entry
        }
        Err(error) => Err(error.to_string()),
    };
    WorkerEvent::LibraryQuestion { result }
}

async fn run(snapshot: &mut DatabaseSnapshot, subject: Subject, question: Question) -> Result<Entry, String> {
    let bytes = snapshot
        .reviewed_catalog()
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| NO_CATALOG.to_owned())?;
    let catalog = RuntimeCatalog::from_bytes(&bytes).map_err(|_| UNREADABLE_CATALOG.to_owned())?;
    let registration = subject_registration(&catalog, subject)
        .map_err(|error| error.to_string())?;
    let kind = Kind::parse(subject.catalog_kind()).map_err(|error| error.to_string())?;
    let planned = planned_roots(&catalog, subject)?;
    let operations = root_operations(&planned)?;
    let records = read_records(snapshot, &kind).await?;
    let scopes = read_scopes(snapshot, &operations).await?;
    let observed = captured_coverage(&scopes, &planned, &kind);
    let capture = build_capture(
        contract_from_catalog(&bytes),
        &registration,
        &kind,
        observed,
        records,
    )?;
    let schema = inventory_snapshot_schema().map_err(|error| error.to_string())?;
    let library = InventoryLibrary::new(&schema).map_err(|error| error.to_string())?;
    let projection = CapturedProjection::project(&capture, subject)
        .map_err(|error| error.to_string())?;
    let cancel = CancellationToken::new();
    Ok(match library
        .run(
            subject,
            question,
            &projection.into_parts(),
            &InventoryRunOptions::new(None, None, QueryBudget::default(), &cancel),
        )
        .await
    {
        Ok(outcome) => from_outcome(subject, question, outcome),
        Err(error) => from_library_error(subject, question, error),
    })
}

fn contract_from_catalog(bytes: &[u8]) -> NativeReadContract {
    let mut digest = [0u8; 32];
    let take = bytes.len().min(32);
    if let (Some(slot), Some(source)) = (digest.get_mut(..take), bytes.get(..take)) {
        slot.copy_from_slice(source);
    }
    if digest.iter().all(|byte| *byte == 0) {
        digest = [1; 32];
    }
    NativeReadContract {
        endpoint_host: "database".to_owned(),
        endpoint_port: 5432,
        catalog_digest: digest,
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: Some("1".to_owned()),
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: Some("1".to_owned()),
    }
}

fn planned_roots(catalog: &RuntimeCatalog<'_>, subject: Subject) -> Result<Vec<PlannedRoot>, String> {
    let index = ExecutionIndex::build(catalog).map_err(|_| "catalog has no execution index".to_owned())?;
    let mut roots = BTreeSet::new();
    for stage in index.roots() {
        let resolved = index.stage(*stage).ok_or_else(|| "catalog stage missing".to_owned())?;
        let plan = index
            .plan(resolved.plan_id())
            .ok_or_else(|| "catalog plan missing".to_owned())?;
        if plan.kind().as_str() == subject.catalog_kind()
            && matches!(plan.purpose(), PlanPurpose::Enumeration)
        {
            roots.insert(PlannedRoot {
                service: ServiceId::parse(plan.service_name())
                    .map_err(|error| error.to_string())?,
                operation: OperationId::parse(plan.operation_name())
                    .map_err(|error| error.to_string())?,
            });
        }
    }
    Ok(roots.into_iter().collect())
}

fn root_operations(planned: &[PlannedRoot]) -> Result<Vec<(ServiceId, OperationId)>, String> {
    planned
        .iter()
        .map(|root| Ok((root.service.clone(), root.operation.clone())))
        .collect()
}

fn captured_coverage(
    rows: &[StoredScopeOutcome],
    planned: &[PlannedRoot],
    kind: &Kind,
) -> Vec<CapturedScope> {
    let mut pairs: BTreeMap<(AccountId, Region), Vec<StoredScopeOutcome>> = BTreeMap::new();
    for row in rows {
        pairs
            .entry((row.account.clone(), row.region.clone()))
            .or_default()
            .push(row.clone());
    }
    pairs
        .into_iter()
        .map(|((account, region), rows)| {
            let complete = planned.iter().all(|root| {
                rows.iter().any(|row| {
                    row.service == root.service
                        && row.operation == root.operation
                        && row.outcome == inventory_core::inventory::ScopeOutcome::Complete
                })
            });
            CapturedScope::new(
                account,
                region,
                kind.clone(),
                if complete {
                    CapturedCoverage::Complete
                } else {
                    CapturedCoverage::Unknown(CoverageFailure::Partial)
                },
            )
        })
        .collect()
}

fn build_capture(
    contract: NativeReadContract,
    registration: &inventory_assessment::query::library::subject_fields::SubjectRegistration,
    kind: &Kind,
    observed: Vec<CapturedScope>,
    resources: Vec<(ResourceKey, Record)>,
) -> Result<CapturedInventory, String> {
    let keys = resources.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>();
    let mut scopes = observed;
    let seen = scopes
        .iter()
        .map(|scope| (scope.account().clone(), scope.region().clone()))
        .collect::<BTreeSet<_>>();
    scopes.extend(
        keys.iter()
            .map(|key| (key.account.clone(), key.region.clone()))
            .filter(|pair| !seen.contains(pair))
            .map(|(account, region)| {
                CapturedScope::new(
                    account,
                    region,
                    kind.clone(),
                    CapturedCoverage::Unknown(CoverageFailure::MissingScope),
                )
            }),
    );
    let resources = resources
        .into_iter()
        .map(|(key, record)| {
            CapturedResource::new(key, record, CapturedDetail::Missing(DetailMissingReason::NotCaptured))
        })
        .collect();
    CapturedInventory::new(
        contract,
        vec![Arc::clone(&registration.schema)],
        vec![registration.field.clone()],
        scopes,
        resources,
    )
    .map_err(|error| error.to_string())
}

async fn read_records(
    snapshot: &mut DatabaseSnapshot,
    kind: &Kind,
) -> Result<Vec<(ResourceKey, Record)>, String> {
    let mut records = Vec::new();
    snapshot
        .visit_records_bounded(
            RECORD_BATCH,
            &RecordVisitBounds {
                max_rows: MAX_ESTATE_ROWS,
                max_bytes: MAX_ESTATE_INPUT_BYTES,
                max_record_bytes: MAX_RECORD_BYTES,
            },
            |row| {
                if row.kind != kind.as_str() {
                    return Ok(());
                }
                let key = resource_key([row.account, row.region, row.kind, row.id])
                    .map_err(|error| error.to_string())?;
                let record = Record::from_bytes(row.record.to_vec())
                    .map_err(|error| error.to_string())?;
                records.push((key, record));
                Ok(())
            },
        )
        .await
        .map_err(|error: cmdb_view::RecordVisitError<String>| error.to_string())?;
    Ok(records)
}

async fn read_scopes(
    snapshot: &mut DatabaseSnapshot,
    operations: &[(ServiceId, OperationId)],
) -> Result<Vec<StoredScopeOutcome>, String> {
    let filter = ScopeOutcomeFilter {
        account: None,
        region: None,
        operations,
        roots_only: true,
    };
    let mut rows = Vec::new();
    let mut after: Option<Box<[u8]>> = None;
    loop {
        let page = snapshot
            .latest_scope_outcomes(&filter, after.as_deref(), MAX_PAGE_LIMIT)
            .await
            .map_err(|error| error.to_string())?;
        rows.extend(page.rows);
        if rows.len() > MAX_SCOPES {
            return Err("Questions stopped: too many collection results to read at once.".to_owned());
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(rows),
        }
    }
}
