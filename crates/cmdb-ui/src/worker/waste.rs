use super::{WorkerEvent, WorkerSource, WorkerState};
use crate::cost::model::{CostReport, build_report};
use cmdb_view::DatabaseSnapshot;
use inventory_assessment::evidence::estate::{MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS};
use inventory_assessment::waste::registry::{self, SCOPE_OPERATIONS, ScopeEvidence};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{OperationId, ResourceKey, ServiceId},
    record::{MAX_RECORD_BYTES, Record},
};
use inventory_read::model::{MAX_PAGE_LIMIT, resource_key};
use inventory_read::pg::{RecordVisitBounds, ScopeOutcomeFilter, StoredScopeOutcome};

const RECORD_BATCH: usize = 500;
const MAX_SCOPES: usize = 100_000;
const NO_CATALOG: &str = "Cost checks need the AWS service catalog, and this database has none.";
const UNREADABLE_CATALOG: &str =
    "Cost checks need the AWS service catalog, and this database's copy can't be read.";
const TOO_MANY_SCOPES: &str = "Cost checks stopped: too many collection results to read at once.";

pub(super) async fn waste_pass(state: &WorkerState) -> WorkerEvent {
    let WorkerSource::Database(source) = &state.source else {
        return WorkerEvent::Waste {
            report: Err(super::portable::COST_UNAVAILABLE.to_owned()),
        };
    };
    let report = match source.database.snapshot().await {
        Ok(mut snapshot) => {
            let report = assess(&mut snapshot).await;
            if let Err(error) = snapshot.finish().await {
                tracing::debug!(error = %error, "CMDB cost snapshot did not finish cleanly");
            }
            report
        }
        Err(error) => Err(error.to_string()),
    };
    WorkerEvent::Waste { report }
}

async fn assess(snapshot: &mut DatabaseSnapshot) -> Result<CostReport, String> {
    let bytes = snapshot
        .reviewed_catalog()
        .await
        .map_err(|error| error.to_string())?
        .ok_or(NO_CATALOG)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes).map_err(|_| UNREADABLE_CATALOG)?;
    let records = read_records(snapshot).await?;
    let scopes = read_scopes(snapshot).await?;
    let context = registry::context(
        &catalog,
        &records,
        scopes.iter().map(|row| ScopeEvidence {
            account: row.account.as_str(),
            region: row.region.as_str(),
            service: row.service.as_str(),
            operation: row.operation.as_str(),
            outcome: row.outcome,
        }),
        crate::table::now_ms(),
    );
    Ok(build_report(&registry::assess(&context, None)))
}

async fn read_records(
    snapshot: &mut DatabaseSnapshot,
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
                if !registry::reads_kind(row.kind) {
                    return Ok(());
                }
                let key = resource_key([row.account, row.region, row.kind, row.id])
                    .map_err(|error| error.to_string())?;
                let record =
                    Record::from_bytes(row.record.to_vec()).map_err(|error| error.to_string())?;
                records.push((key, record));
                Ok(())
            },
        )
        .await
        .map_err(super::estate::record_visit_error)?;
    Ok(records)
}

async fn read_scopes(snapshot: &mut DatabaseSnapshot) -> Result<Vec<StoredScopeOutcome>, String> {
    let operations = SCOPE_OPERATIONS
        .into_iter()
        .map(|(service, operation)| {
            Ok((
                ServiceId::parse(service).map_err(|error| error.to_string())?,
                OperationId::parse(operation).map_err(|error| error.to_string())?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let filter = ScopeOutcomeFilter {
        account: None,
        region: None,
        operations: &operations,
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
            return Err(TOO_MANY_SCOPES.to_owned());
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(rows),
        }
    }
}
