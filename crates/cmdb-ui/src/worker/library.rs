use super::{WorkerEvent, WorkerSource, WorkerState};
use crate::question_library::model::{Entry, from_library_error, from_outcome};
use inventory_assessment::query::library::{
    capture::{build_capture, catalog_matches, captured_coverage, planned_roots, root_operations},
    projection::Subject,
    run::run_library,
    subject_fields::subject_registration,
    InventoryLibrary, Question, inventory_snapshot_schema,
};
use inventory_assessment::query::q03::{QueryBudget, QueryOutcome};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Kind, ResourceKey},
    record::Record,
};
use inventory_read::{
    native::{NativeReadOptions, NativeReader},
    pg::{ScopeOutcomeFilter, StoredScopeOutcome},
};
use inventory_view::cmdb_view::Database;
use tokio_util::sync::CancellationToken;

const RECORD_BATCH: usize = 500;
const MAX_SCOPES: usize = 100_000;
const NO_CATALOG: &str = "Questions need the AWS service catalog, and this database has none.";
const UNREADABLE_CATALOG: &str =
    "Questions need the AWS service catalog, and this database's copy can't be read.";

pub(super) async fn library_pass(
    state: &WorkerState,
    subject: Subject,
    question: Question,
) -> WorkerEvent {
    let WorkerSource::Database(source) = &state.source else {
        return WorkerEvent::LibraryQuestion {
            result: Err("Questions need a database".to_owned()),
        };
    };
    match run(&source.url, &mut source.database.clone(), subject, question).await {
        Ok(entry) => WorkerEvent::LibraryQuestion {
            result: Ok(entry),
        },
        Err(error) => WorkerEvent::LibraryQuestion {
            result: Err(error),
        },
    }
}

async fn run(
    url: &str,
    database: &mut Database,
    subject: Subject,
    question: Question,
) -> Result<Entry, String> {
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let bytes = snapshot
        .reviewed_catalog()
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| NO_CATALOG.to_owned())?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)
        .map_err(|_| UNREADABLE_CATALOG.to_owned())?;
    let registration = subject_registration(&catalog, subject)
        .map_err(|_| UNREADABLE_CATALOG.to_owned())?;
    let kind = Kind::parse(registration.subject.catalog_kind())
        .map_err(|_| UNREADABLE_CATALOG.to_owned())?;
    let planned = planned_roots(&catalog, subject)
        .map_err(|error| error.to_string())?;
    let operations = root_operations(&planned).map_err(|error| error.to_string())?;
    let observed = captured_coverage(
        &read_scopes(&mut snapshot, &operations).await?,
        &planned,
        &kind,
    );
    let resources = read_records(&mut snapshot, &kind).await?;
    let contract = native_contract(url).await?;
    if !catalog_matches(&contract, &catalog) {
        return Err(UNREADABLE_CATALOG.to_owned());
    }
    let capture = build_capture(contract, &registration, &kind, observed, resources)
        .map_err(|error| error.to_string())?;
    let schema = inventory_snapshot_schema().map_err(|error| error.to_string())?;
    let library = InventoryLibrary::new(&schema).map_err(|error| error.to_string())?;
    let answer = run_library(
        &capture,
        subject,
        question,
        None,
        None,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    .map_err(|error| error.to_string())?;
    let outcome = QueryOutcome::Complete {
        columns: answer.columns,
        rows: answer.rows,
        provenance: answer.provenance,
    };
    Ok(from_outcome(subject, question, outcome))
}

async fn native_contract(url: &str) -> Result<inventory_read::native::NativeReadContract, String> {
    let reader = NativeReader::open(url, NativeReadOptions::default())
        .await
        .map_err(|error| error.to_string())?;
    let snapshot = reader
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    Ok(snapshot.contract().clone())
}

async fn read_scopes(
    snapshot: &mut inventory_view::cmdb_view::DatabaseSnapshot,
    operations: &[(inventory_core::inventory::ServiceId, inventory_core::inventory::OperationId)],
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
            .latest_scope_outcomes(&filter, after.as_deref(), 1000)
            .await
            .map_err(|error| error.to_string())?;
        rows.extend(page.rows);
        if rows.len() > MAX_SCOPES {
            return Err("too many scopes".to_owned());
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(rows),
        }
    }
}

async fn read_records(
    snapshot: &mut inventory_view::cmdb_view::DatabaseSnapshot,
    kind: &Kind,
) -> Result<Vec<(ResourceKey, Record)>, String> {
    let mut records = Vec::new();
    snapshot
        .visit_records_bounded(
            RECORD_BATCH,
            &inventory_read::pg::RecordVisitBounds {
                max_rows: MAX_SCOPES,
                max_bytes: 33_554_432,
                max_record_bytes: 16_777_216,
            },
            |row| {
                if row.kind != kind.as_str() {
                    return Ok(());
                }
                let key = inventory_core::inventory::ResourceKey {
                    account: inventory_core::inventory::AccountId::parse(row.account)
                        .map_err(|error| error.to_string())?,
                    region: inventory_core::inventory::Region::parse(row.region)
                        .map_err(|error| error.to_string())?,
                    kind: kind.clone(),
                    id: inventory_core::inventory::ResourceId::parse(row.id)
                        .map_err(|error| error.to_string())?,
                };
                let record = Record::from_bytes(row.record.to_vec())
                    .map_err(|error| error.to_string())?;
                records.push((key, record));
                Ok(())
            },
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(records)
}
