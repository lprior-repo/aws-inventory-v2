use super::{WorkerEvent, WorkerSource, WorkerState};
use crate::question_library::model::{Entry, LibraryError, LibraryResult, from_outcome};
use inventory_assessment::query::library::{
    capture::{
        build_capture, catalog_matches, captured_coverage, early_gate, planned_roots,
        read_resources, read_scopes, root_operations,
    },
    capture_decision::Reason,
    projection::Subject,
    run::run_library,
    subject_fields::subject_registration,
    InventoryLibrary, Question, inventory_snapshot_schema,
};
use inventory_assessment::query::q03::{QueryBudget, QueryOutcome};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::Kind;
use inventory_read::native::{NativeReadOptions, NativeReader};
use tokio_util::sync::CancellationToken;

pub(super) async fn library_pass(
    state: &WorkerState,
    subject: Subject,
    question: Question,
    revision: u64,
) -> WorkerEvent {
    let WorkerSource::Database(source) = &state.source else {
        let mut error = LibraryError::new(subject, question, Reason::DbUnavailable);
        error.entry.generation = revision;
        return WorkerEvent::LibraryQuestion {
            result: LibraryResult::Err(error),
        };
    };
    let cancel = CancellationToken::new();
    match run(&source.url, subject, question, &cancel).await {
        Ok(mut entry) => {
            entry.generation = revision;
            WorkerEvent::LibraryQuestion {
                result: LibraryResult::Ok(entry),
            }
        }
        Err(mut error) => {
            error.entry.generation = revision;
            WorkerEvent::LibraryQuestion {
                result: LibraryResult::Err(error),
            }
        },
    }
}

fn all_scopes_complete(scopes: &[inventory_assessment::query::library::projection::CapturedScope]) -> bool {
    !scopes.is_empty()
        && scopes
            .iter()
            .all(|scope| scope.coverage() == inventory_assessment::query::library::projection::CapturedCoverage::Complete)
}

async fn run(
    url: &str,
    subject: Subject,
    question: Question,
    cancel: &CancellationToken,
) -> Result<Entry, LibraryError> {
    let reader = NativeReader::open(url, NativeReadOptions::default())
        .await
        .map_err(|_| LibraryError::new(subject, question, Reason::DbUnavailable))?;
    let mut snapshot = reader
        .snapshot()
        .await
        .map_err(|_| LibraryError::new(subject, question, Reason::DbUnavailable))?;
    let bytes = snapshot
        .reviewed_catalog()
        .await
        .map_err(|_| LibraryError::new(subject, question, Reason::DbUnavailable))?
        .ok_or_else(|| LibraryError::new(subject, question, Reason::NoCatalog))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)
        .map_err(|_| LibraryError::new(subject, question, Reason::UnreadableCatalog))?;
    let registration = subject_registration(&catalog, subject)
        .map_err(|_| LibraryError::new(subject, question, Reason::UnsupportedSchema))?;
    let kind = Kind::parse(registration.subject.catalog_kind())
        .map_err(|_| LibraryError::new(subject, question, Reason::UnsupportedSchema))?;
    let planned = planned_roots(&catalog, subject)
        .map_err(|reason| LibraryError::new(subject, question, reason))?;
    let operations = root_operations(&planned)
        .map_err(|reason| LibraryError::new(subject, question, reason))?;
    if !catalog_matches(snapshot.contract(), &catalog) {
        return Err(LibraryError::new(subject, question, Reason::CatalogMismatch));
    }
    let rows = match operations.as_deref() {
        None => Vec::new(),
        Some(operations) => match read_scopes(&mut snapshot, operations, None, None).await {
            Ok(Ok(rows)) => rows,
            Ok(Err(reason)) => return Err(LibraryError::new(subject, question, reason)),
            Err(error) => {
                return Err(LibraryError::new(
                    subject,
                    question,
                    inventory_assessment::query::library::capture::read_refusal(&error)
                        .unwrap_or(Reason::DbUnavailable),
                ))
            }
        },
    };
    let observed = captured_coverage(&rows, &planned, &kind);
    if let Some(reason) = early_gate(&observed) {
        return Err(LibraryError::new(subject, question, reason));
    }
    let resources = match read_resources(&mut snapshot, &kind, None, None).await {
        Ok(Ok(resources)) => resources,
        Ok(Err(reason)) => return Err(LibraryError::new(subject, question, reason)),
        Err(error) => {
            return Err(LibraryError::new(
                subject,
                question,
                inventory_assessment::query::library::capture::read_refusal(&error)
                    .unwrap_or(Reason::DbUnavailable),
            ))
        }
    };
    let contract = snapshot.contract().clone();
    let capture = build_capture(contract, &registration, &kind, observed, resources)
        .map_err(|reason| LibraryError::new(subject, question, reason))?;
    if !all_scopes_complete(capture.scopes()) {
        return Err(LibraryError::new(subject, question, Reason::CoverageIncomplete));
    }
    let schema = inventory_snapshot_schema()
        .map_err(|_| LibraryError::new(subject, question, Reason::InvalidStoredData))?;
    let library = InventoryLibrary::new(&schema)
        .map_err(|_| LibraryError::new(subject, question, Reason::InvalidStoredData))?;
    let answer = run_library(
        &capture,
        subject,
        question,
        None,
        None,
        QueryBudget::default(),
        cancel,
    )
    .await
    .map_err(|reason| LibraryError::new(subject, question, reason))?;
    let outcome = if answer.truncated {
        QueryOutcome::Truncated {
            columns: answer.columns,
            rows: answer.rows,
            reason: inventory_assessment::query::q03::TruncationReason::RowLimit,
            provenance: answer.provenance,
        }
    } else {
        QueryOutcome::Complete {
            columns: answer.columns,
            rows: answer.rows,
            provenance: answer.provenance,
        }
    };
    Ok(from_outcome(subject, question, outcome))
}

#[cfg(test)]
mod tests {
    use super::all_scopes_complete;
    use inventory_assessment::query::library::projection::{CapturedCoverage, CapturedScope};
    use inventory_core::inventory::{AccountId, Kind, Region};

    fn scope(coverage: CapturedCoverage) -> CapturedScope {
        CapturedScope::new(
            AccountId::parse("111111111111").unwrap(),
            Region::parse("us-east-1").unwrap(),
            Kind::parse("ec2-instance").unwrap(),
            coverage,
        )
    }

    #[test]
    fn all_complete_scopes_pass_the_gate() {
        assert!(all_scopes_complete(&[scope(CapturedCoverage::Complete)]));
    }

    #[test]
    fn one_incomplete_scope_refuses_the_capture() {
        assert!(!all_scopes_complete(&[
            scope(CapturedCoverage::Complete),
            scope(CapturedCoverage::Unknown(
                inventory_assessment::query::library::projection::CoverageFailure::Partial,
            )),
        ]));
    }

    #[test]
    fn empty_capture_fails_the_gate() {
        assert!(!all_scopes_complete(&[]));
    }
}
