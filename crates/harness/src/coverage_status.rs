use crate::HarnessError;
use inventory_core::inventory::ScopeKey;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write},
    path::Path,
};

pub(super) type Plans = BTreeMap<String, BTreeSet<String>>;
pub(super) type ScopeObligations = BTreeMap<String, BTreeSet<ScopeKey>>;

#[derive(Clone, Copy, Default)]
pub(in crate::e2e) struct Selection<'a> {
    pub requested: &'a [String],
    pub executed: &'a [String],
}

impl Selection<'_> {
    pub(super) fn includes(self, operation: &str) -> bool {
        self.requested.is_empty()
            || self.executed.iter().any(|selector| {
                if selector.contains(':') {
                    selector == operation
                } else {
                    operation
                        .split_once(':')
                        .is_some_and(|(service, _)| selector == service)
                }
            })
    }
}

#[derive(Clone, Copy)]
pub(in crate::e2e::verify) enum Probe<'a> {
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed(&'a str),
    Unobserved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::e2e::verify) enum ScopeResult {
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed(String),
    Unobserved,
}

#[derive(Default)]
struct Probes {
    complete: bool,
    partial: bool,
    inaccessible: bool,
    unsupported: bool,
    unobserved: bool,
    failed: Option<String>,
}

#[derive(Default)]
pub(super) struct Evidence {
    operations: BTreeMap<String, Probes>,
    scopes: BTreeMap<ScopeKey, ScopeResult>,
    pending: BTreeSet<ScopeKey>,
    obligations: ScopeObligations,
    observed: Plans,
    rejected: BTreeMap<String, String>,
}

impl Evidence {
    pub(super) fn probe(&mut self, operation: String, probe: Probe<'_>) {
        let outcomes = self.operations.entry(operation).or_default();
        match probe {
            Probe::Complete => outcomes.complete = true,
            Probe::Partial => outcomes.partial = true,
            Probe::Inaccessible => outcomes.inaccessible = true,
            Probe::Unobserved => outcomes.unobserved = true,
            Probe::Unsupported => outcomes.unsupported = true,
            Probe::Failed(code) => {
                if outcomes
                    .failed
                    .as_deref()
                    .is_none_or(|previous| code < previous)
                {
                    outcomes.failed = Some(code.into());
                }
            }
        }
    }

    pub(in crate::e2e::verify) fn scope_probe(&mut self, scope: ScopeKey, probe: Probe<'_>) {
        self.probe(operation(&scope), probe);
        let result = match probe {
            Probe::Complete => ScopeResult::Complete,
            Probe::Partial => ScopeResult::Partial,
            Probe::Inaccessible => ScopeResult::Inaccessible,
            Probe::Unsupported => ScopeResult::Unsupported,
            Probe::Failed(code) => ScopeResult::Failed(code.into()),
            Probe::Unobserved => ScopeResult::Unobserved,
        };
        self.scopes.insert(scope, result);
    }

    pub(super) fn pending(&mut self, scope: ScopeKey) {
        self.pending.insert(scope);
    }

    pub(in crate::e2e::verify) fn set_obligations(&mut self, obligations: ScopeObligations) {
        self.obligations = obligations;
    }

    pub(super) fn obligations(&self) -> &ScopeObligations {
        &self.obligations
    }

    pub(super) fn require_exact_complete(&self) -> Result<(), HarnessError> {
        if self.obligations.is_empty() || self.obligations.values().any(BTreeSet::is_empty) {
            return Err(HarnessError::invalid("planned coverage contains no scopes"));
        }
        let expected: BTreeSet<_> = self.obligations.values().flatten().cloned().collect();
        let operations: BTreeSet<_> = self.obligations.keys().cloned().collect();
        if self.obligations.iter().any(|(planned_operation, scopes)| {
            scopes
                .iter()
                .any(|scope| &operation(scope) != planned_operation)
        }) {
            return Err(HarnessError::invalid(
                "planned scope operation key mismatch",
            ));
        }
        if self
            .pending
            .iter()
            .any(|scope| operations.contains(&operation(scope)))
        {
            return Err(HarnessError::invalid(
                "collector left pending planned scopes",
            ));
        }
        self.require_complete(&self.obligations)?;
        let actual: BTreeSet<_> = self
            .scopes
            .keys()
            .filter(|scope| scope.parent().is_none())
            .cloned()
            .collect();
        if expected != actual {
            return Err(HarnessError::invalid(
                "persisted scope identities differ from planned scope identities",
            ));
        }
        Ok(())
    }

    pub(super) fn require_complete(
        &self,
        obligations: &ScopeObligations,
    ) -> Result<(), HarnessError> {
        if obligations.is_empty() || obligations.values().any(BTreeSet::is_empty) {
            return Err(HarnessError::invalid("planned coverage contains no scopes"));
        }
        obligations.values().flatten().try_for_each(|scope| {
            if matches!(self.scopes.get(scope), Some(ScopeResult::Complete))
                && !self.pending.contains(scope)
            {
                Ok(())
            } else {
                Err(HarnessError::invalid(format!(
                    "planned scope is not complete: {}:{} {}/{}",
                    scope.account().as_str(),
                    scope.region().as_str(),
                    scope.service().as_str(),
                    scope.operation().as_str()
                )))
            }
        })
    }

    pub(in crate::e2e::verify) fn scope_status(
        &self,
        expected: &BTreeSet<ScopeKey>,
        operations: &BTreeSet<String>,
    ) -> Option<Status<'_>> {
        let actual: BTreeSet<_> = self
            .scopes
            .keys()
            .chain(self.pending.iter())
            .filter(|scope| operations.contains(&operation(scope)))
            .cloned()
            .collect();
        let mut statuses: Vec<_> = expected
            .iter()
            .filter_map(|scope| {
                if self.pending.contains(scope) {
                    return Some(Status::Pending);
                }
                scope_result_status(self.scopes.get(scope), false)
            })
            .collect();
        if actual
            .difference(expected)
            .any(|scope| self.pending.contains(scope))
        {
            return Some(Status::Pending);
        }
        if expected.is_empty() {
            return Some(Status::Missing);
        }
        statuses.extend(actual.difference(expected).filter_map(|scope| {
            if self.pending.contains(scope) {
                return Some(Status::Pending);
            }
            scope_result_status(self.scopes.get(scope), true)
        }));
        [
            StatusRank::Failed,
            StatusRank::Inaccessible,
            StatusRank::Partial,
            StatusRank::Unobserved,
            StatusRank::Unsupported,
            StatusRank::Pending,
            StatusRank::Mismatch,
            StatusRank::Missing,
        ]
        .into_iter()
        .find_map(|rank| {
            statuses
                .iter()
                .find(|status| status.rank() == rank)
                .copied()
        })
    }

    pub(super) fn observe(&mut self, kind: impl Into<String>, operation: impl Into<String>) {
        self.observed
            .entry(kind.into())
            .or_default()
            .insert(operation.into());
    }

    pub(super) fn reject(&mut self, kind: &str, code: &str) {
        let previous = self.rejected.get(kind);
        if previous.is_none_or(|value| code < value.as_str()) {
            self.rejected.insert(kind.into(), code.into());
        }
    }

    fn status(
        &self,
        kind: &str,
        operations: &BTreeSet<String>,
        selection: Selection<'_>,
    ) -> Status<'_> {
        let scoped = operations
            .iter()
            .filter_map(|operation| self.obligations.get(operation));
        let has_scoped = operations
            .iter()
            .any(|operation| self.obligations.contains_key(operation));
        let has_unscoped = operations.iter().any(|operation| {
            !self.obligations.contains_key(operation) && selection.includes(operation)
        });
        if has_scoped {
            let expected: BTreeSet<_> = scoped.flatten().cloned().collect();
            if expected.is_empty() {
                return Status::Missing;
            }
            let scoped_operations: BTreeSet<_> = operations
                .iter()
                .filter(|operation| self.obligations.contains_key(*operation))
                .cloned()
                .collect();
            if let Some(status) = self.scope_status(&expected, &scoped_operations) {
                return status;
            }
            if has_unscoped {
                let unscoped = operations.iter().filter(|operation| {
                    !self.obligations.contains_key(*operation) && selection.includes(operation)
                });
                for operation in unscoped {
                    let Some(probes) = self.operations.get(operation) else {
                        return Status::Missing;
                    };
                    if let Some(code) = probes.failed.as_deref() {
                        return Status::Failed(code);
                    }
                    if probes.inaccessible {
                        return Status::Inaccessible;
                    }
                    if probes.partial {
                        return Status::Partial;
                    }
                    if probes.unobserved {
                        return Status::Unobserved;
                    }
                    if probes.unsupported {
                        return Status::Unsupported;
                    }
                    if !probes.complete {
                        return Status::Missing;
                    }
                }
            }
            return self
                .observed
                .get(kind)
                .and_then(|found| {
                    found
                        .iter()
                        .find(|operation| operations.contains(*operation))
                })
                .map_or_else(
                    || {
                        self.rejected
                            .get(kind)
                            .map_or(Status::Empty, |code| Status::Rejected(code))
                    },
                    |operation| Status::Verified(operation),
                );
        }
        self.unscoped_status(kind, operations, selection)
    }

    fn unscoped_status(
        &self,
        kind: &str,
        operations: &BTreeSet<String>,
        selection: Selection<'_>,
    ) -> Status<'_> {
        let probes = || {
            operations
                .iter()
                .filter_map(|operation| self.operations.get(operation))
        };
        if probes().next().is_none() && !operations.iter().any(|op| selection.includes(op)) {
            return Status::NotRun;
        }
        if let Some(operation) = self.observed.get(kind).and_then(|found| {
            found
                .iter()
                .find(|operation| operations.contains(*operation))
        }) {
            return self
                .operations
                .get(operation)
                .and_then(probe_status)
                .unwrap_or(Status::Verified(operation));
        }
        if let Some(code) = probes().filter_map(|probe| probe.failed.as_deref()).min() {
            return Status::Failed(code);
        }
        if probes().any(|probe| probe.inaccessible) {
            return Status::Inaccessible;
        }
        if probes().any(|probe| probe.partial) {
            return Status::Partial;
        }
        if probes().any(|probe| probe.unobserved) {
            return Status::Unobserved;
        }
        if let Some(code) = self.rejected.get(kind) {
            return Status::Rejected(code);
        }
        if !probes().any(|probe| probe.complete) && probes().any(|probe| probe.unsupported) {
            return Status::Unsupported;
        }
        if probes().any(|probe| probe.complete)
            || operations
                .iter()
                .any(|operation| selection.includes(operation))
        {
            return Status::Empty;
        }
        Status::NotRun
    }
}

fn probe_status(probes: &Probes) -> Option<Status<'_>> {
    if let Some(code) = probes.failed.as_deref() {
        return Some(Status::Failed(code));
    }
    if probes.inaccessible {
        return Some(Status::Inaccessible);
    }
    if probes.partial {
        return Some(Status::Partial);
    }
    if probes.unobserved {
        return Some(Status::Unobserved);
    }
    if probes.unsupported {
        return Some(Status::Unsupported);
    }
    None
}

fn scope_result_status(result: Option<&ScopeResult>, unexpected: bool) -> Option<Status<'_>> {
    match result {
        Some(ScopeResult::Complete) if unexpected => Some(Status::Mismatch),
        Some(ScopeResult::Complete) => None,
        Some(ScopeResult::Partial) => Some(Status::Partial),
        Some(ScopeResult::Inaccessible) => Some(Status::Inaccessible),
        Some(ScopeResult::Unsupported) => Some(Status::Unsupported),
        Some(ScopeResult::Failed(code)) => Some(Status::Failed(code)),
        Some(ScopeResult::Unobserved) => Some(Status::Unobserved),
        None if unexpected => Some(Status::Mismatch),
        None => Some(Status::Missing),
    }
}

fn operation(scope: &ScopeKey) -> String {
    format!(
        "{}:{}",
        scope.service().as_str(),
        scope.operation().as_str()
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusRank {
    Failed,
    Inaccessible,
    Partial,
    Unobserved,
    Unsupported,
    Pending,
    Mismatch,
    Missing,
}

impl Status<'_> {
    fn rank(&self) -> StatusRank {
        match self {
            Self::Failed(_) => StatusRank::Failed,
            Self::Inaccessible => StatusRank::Inaccessible,
            Self::Partial => StatusRank::Partial,
            Self::Unobserved => StatusRank::Unobserved,
            Self::Unsupported => StatusRank::Unsupported,
            Self::Pending => StatusRank::Pending,
            Self::Mismatch => StatusRank::Mismatch,
            Self::Missing => StatusRank::Missing,
            Self::Verified(_) | Self::Empty | Self::Rejected(_) | Self::NotRun => {
                StatusRank::Missing
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::e2e::verify) enum Status<'a> {
    Verified(&'a str),
    Unsupported,
    Partial,
    Inaccessible,
    Unobserved,
    Pending,
    Missing,
    Mismatch,
    Empty,
    Rejected(&'a str),
    Failed(&'a str),
    NotRun,
}

impl fmt::Display for Status<'_> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => output.write_str("implemented\tunsupported"),
            Self::Verified(operation) => write!(output, "emulator-verified\t{operation}"),
            Self::Partial => output.write_str("implemented\tpartial: scope incomplete"),
            Self::Inaccessible => output.write_str("implemented\tinaccessible"),
            Self::Unobserved => output.write_str("implemented\tunobserved"),
            Self::Pending => output.write_str("implemented\tpending"),
            Self::Missing => output.write_str("implemented\tmissing scope"),
            Self::Mismatch => output.write_str("implemented\tscope identity mismatch"),
            Self::Empty => output.write_str("implemented\tempty: nothing seeded"),
            Self::Rejected(code) => write!(output, "implemented\tseed rejected: {code}"),
            Self::Failed(code) => write!(output, "implemented\tfailed: {code}"),
            Self::NotRun => output.write_str("implemented\tnot run"),
        }
    }
}

pub(super) fn publish(
    path: &Path,
    plans: &Plans,
    evidence: &Evidence,
    selection: Selection<'_>,
) -> Result<(), HarnessError> {
    let text = render(plans, evidence, selection)?;
    crate::files::publish_file(path, |file| {
        use std::io::Write;
        file.write_all(text.as_bytes())?;
        require_kinds(file.path(), plans)
    })
}

pub(super) fn publish_strict(
    path: &Path,
    plans: &Plans,
    evidence: &Evidence,
    selection: Selection<'_>,
) -> Result<(), HarnessError> {
    evidence.require_exact_complete()?;
    publish(path, plans, evidence, selection)
}

fn render(
    plans: &Plans,
    evidence: &Evidence,
    selection: Selection<'_>,
) -> Result<String, HarnessError> {
    let rows: Vec<_> = plans
        .iter()
        .map(|(kind, operations)| (kind, evidence.status(kind, operations, selection)))
        .collect();
    let verified = rows
        .iter()
        .filter(|(_, status)| matches!(status, Status::Verified(_)))
        .count();
    let implemented = rows
        .len()
        .checked_sub(verified)
        .ok_or_else(|| HarnessError::invalid("invalid coverage-status totals"))?;
    let mut result = format!(
        "totals\tcallable={}\temulator_verified={verified}\timplemented={implemented}",
        plans.len(),
    );
    if !selection.requested.is_empty() {
        let selected: BTreeSet<_> = selection.requested.iter().map(String::as_str).collect();
        write!(
            result,
            "\tpartial selected={}",
            selected.into_iter().collect::<Vec<_>>().join(",")
        )
        .map_err(|_| HarnessError::invalid("cannot format coverage-status report"))?;
    }
    result.push('\n');
    rows.iter()
        .try_for_each(|(kind, status)| writeln!(result, "{kind}\t{status}"))
        .map_err(|_| HarnessError::invalid("cannot format coverage-status report"))?;
    Ok(result)
}

fn require_kinds(path: &Path, plans: &Plans) -> Result<(), HarnessError> {
    let text = super::read_text(path)?;
    let mut lines = text.lines();
    if !lines
        .next()
        .is_some_and(|line| line.starts_with("totals\t"))
    {
        return Err(HarnessError::invalid(
            "coverage-status totals line is missing",
        ));
    }
    let kinds: BTreeSet<_> = lines.try_fold(BTreeSet::new(), |mut kinds, line| {
        let (kind, _) = line
            .split_once('\t')
            .filter(|(kind, _)| !kind.is_empty())
            .ok_or_else(|| HarnessError::invalid("malformed coverage-status row"))?;
        if !kinds.insert(kind) {
            return Err(HarnessError::invalid(format!(
                "duplicate coverage-status kind {kind}"
            )));
        }
        Ok(kinds)
    })?;
    let missing: Vec<_> = plans
        .keys()
        .map(String::as_str)
        .filter(|kind| !kinds.contains(kind))
        .take(5)
        .collect();
    let extra: Vec<_> = kinds
        .into_iter()
        .filter(|kind| !plans.contains_key(*kind))
        .take(5)
        .collect();
    if missing.is_empty() && extra.is_empty() {
        return Ok(());
    }
    Err(HarnessError::invalid(format!(
        "coverage-status kind set differs: missing=[{}] extra=[{}]",
        missing.join(", "),
        extra.join(", ")
    )))
}

#[cfg(test)]
#[path = "e2e/verify/coverage/status_tests.rs"]
mod tests;
