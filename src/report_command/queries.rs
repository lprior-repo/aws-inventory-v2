//! `RunQueries` of the model: each `--query` answered from the records and
//! root-scope rows already read from the one database snapshot, through the
//! query branch's own capture and library run. No I/O.

use super::args::QueryTarget;
use super::decision::{self, Entry, Gate, Refusal, RunOutcome, Withheld, refuse};
use crate::query_command::{
    capture, decision::Reason as QueryReason, library_query, library_run,
    library_run::LibraryAnswer,
};
use inventory_assessment::query::{
    library::{InventoryLibrary, inventory_snapshot_schema, subject_fields::subject_registration},
    q03::QueryBudget,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Kind, ResourceKey},
    record::Record,
};
use inventory_read::{native::NativeReadContract, pg::StoredScopeOutcome};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Answered(LibraryAnswer),
    Withheld(Withheld),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryEntry {
    pub target: QueryTarget,
    pub name: String,
    pub outcome: Outcome,
}

/// Every subject of `targets` has a field registry in `--catalog`, checked
/// before any read (`unsupported_schema` is an `invalid_query`).
pub(crate) fn check_subjects(
    catalog: &RuntimeCatalog<'_>,
    targets: &[QueryTarget],
) -> Result<(), Refusal> {
    for target in targets {
        subject_registration(catalog, target.subject).map_err(|_| {
            refuse(
                decision::Reason::InvalidQuery,
                format!(
                    "Q{}: --catalog has no field registry for its subject",
                    target.id
                ),
            )
        })?;
    }
    Ok(())
}

const fn gate(reason: QueryReason) -> Option<Gate> {
    match reason {
        QueryReason::NotSwept => Some(Gate::NotSwept),
        QueryReason::CoverageIncomplete => Some(Gate::CoverageIncomplete),
        _ => None,
    }
}

const fn capture_fits(reason: QueryReason) -> bool {
    !matches!(
        reason,
        QueryReason::TooLarge | QueryReason::TooManyScopes | QueryReason::TooManyRows
    )
}

const fn run_outcome(reason: QueryReason) -> RunOutcome {
    match reason {
        QueryReason::CoverageIncomplete => RunOutcome::CoverageIncomplete,
        QueryReason::ResultTooLarge => RunOutcome::ResultTooLarge,
        QueryReason::Timeout | QueryReason::Cancelled => RunOutcome::Timeout,
        _ => RunOutcome::Failed,
    }
}

/// The inputs every query shares: one database snapshot's contract, its
/// root-scope rows of the selection and every record read.
pub(crate) struct Inputs<'a> {
    pub catalog: &'a RuntimeCatalog<'a>,
    pub contract: &'a NativeReadContract,
    pub rows: &'a [StoredScopeOutcome],
    pub records: &'a [(ResourceKey, Record)],
    pub account: Option<&'a AccountId>,
}

/// One query: the gate over the subject's observed scopes, the capture of
/// the subject's selected records, and the library run, decided by
/// `decision::query_entry`. `Err` is a failure that is no refusal.
async fn entry(
    inputs: &Inputs<'_>,
    target: QueryTarget,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<LibraryAnswer, Entry>> {
    let registration = subject_registration(inputs.catalog, target.subject)?;
    let planned = capture::planned_roots(inputs.catalog, target.subject)
        .map_err(|reason| anyhow::anyhow!("Q{}: {reason}", target.id))?;
    let operations = capture::root_operations(&planned)
        .map_err(|reason| anyhow::anyhow!("Q{}: {reason}", target.id))?
        .unwrap_or_default();
    let kind = Kind::parse(target.subject.catalog_kind())?;
    let rows = inputs
        .rows
        .iter()
        .filter(|row| {
            operations
                .iter()
                .any(|(service, operation)| row.service == *service && row.operation == *operation)
        })
        .cloned()
        .collect::<Vec<_>>();
    let observed = capture::captured_coverage(&rows, &planned, &kind);
    if let Some(gate) = capture::early_gate(&observed).and_then(gate) {
        return Ok(Err(decision::query_entry(Some(gate), true, None)));
    }
    let resources = inputs
        .records
        .iter()
        .filter(|(key, _)| key.kind == kind)
        .filter(|(key, _)| inputs.account.is_none_or(|account| key.account == *account))
        .cloned()
        .collect::<Vec<_>>();
    let built = capture::build_capture(
        inputs.contract.clone(),
        &registration,
        &kind,
        observed,
        resources,
    );
    let capture = match built {
        Ok(capture) => capture,
        Err(reason) if !capture_fits(reason) => {
            return Ok(Err(decision::query_entry(None, false, None)));
        }
        Err(reason) => anyhow::bail!("Q{}: the capture failed: {reason}", target.id),
    };
    let answer = library_run::run_library(
        &capture,
        target.subject,
        target.question,
        inputs.account,
        None,
        budget,
        cancel,
    )
    .await;
    Ok(match answer {
        Ok(answer) => match decision::query_entry(None, true, Some(RunOutcome::Complete)) {
            Entry::Answer => Ok(answer),
            other => Err(other),
        },
        Err(reason) if !capture_fits(reason) => Err(decision::query_entry(None, false, None)),
        Err(reason) => match decision::query_entry(None, true, Some(run_outcome(reason))) {
            Entry::Fail => anyhow::bail!("Q{}: the library run failed: {reason}", target.id),
            entry => Err(entry),
        },
    })
}

/// Every query in argument order. A withheld entry is part of the report; a
/// timeout refuses the whole report; anything else that is not an answer is
/// a failure.
pub(crate) async fn answer_all(
    inputs: &Inputs<'_>,
    targets: &[QueryTarget],
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<Vec<QueryEntry>, Refusal>> {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let mut entries = Vec::with_capacity(targets.len());
    for target in targets {
        let name = library_query(&library, &schema, target.subject, target.question)?
            .name()
            .to_owned();
        let outcome = match entry(inputs, *target, budget.clone(), cancel).await? {
            Ok(answer) => Outcome::Answered(answer),
            Err(Entry::Answer | Entry::Fail) => {
                anyhow::bail!("Q{}: the library run failed", target.id)
            }
            Err(Entry::Withhold(withheld)) => Outcome::Withheld(withheld),
            Err(Entry::Refuse(reason)) => {
                return Ok(Err(refuse(
                    reason,
                    format!("Q{} ran out of its time budget or was cancelled", target.id),
                )));
            }
        };
        entries.push(QueryEntry {
            target: *target,
            name,
            outcome,
        });
    }
    Ok(Ok(entries))
}
