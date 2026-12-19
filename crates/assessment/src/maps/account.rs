#[path = "account/decision.rs"]
mod decision;

#[cfg(kani)]
#[path = "account/proofs.rs"]
mod proofs;

use crate::maps::graph::{
    CanonicalGraph, GraphError, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES,
    SnapshotEvidence,
};
use crate::snapshot::s05::ReferenceOutcome;
use inventory_core::inventory::{AccountId, ResourceKey, ScopeKey, ScopeOutcome};

pub use decision::{AccountCoverage, MAX_ACCOUNT_SCOPES};
pub const MAX_ACCOUNT_INPUT_ROWS: usize =
    MAX_GRAPH_NODES + MAX_GRAPH_EDGES + MAX_GRAPH_EVIDENCE + MAX_ACCOUNT_SCOPES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountOutcome<'a> {
    pub account: &'a AccountId,
    pub status: ScopeOutcome,
}

impl<'a> AccountOutcome<'a> {
    pub fn new(account: &'a AccountId, status: ScopeOutcome) -> Self {
        Self { account, status }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AccountEvidence<'a, 'graph> {
    pub account: &'a AccountId,
    pub outcome: Option<AccountOutcome<'a>>,
    pub graph: &'graph CanonicalGraph<'a>,
    pub scopes: &'a [(ScopeKey, ScopeOutcome)],
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AccountError {
    #[error("account is absent from the observed account set")]
    AccountAbsent,
    #[error("account outcome belongs to a different account than the requested projection")]
    OutcomeAccountMismatch,
    #[error("canonical graph construction failed: {0}")]
    Graph(#[from] GraphError),
    #[error("account graph has {actual} child scopes; limit is {limit}")]
    ScopeLimitExceeded { actual: usize, limit: usize },
    #[error("account evidence exceeds the aggregate input limit of {limit} rows")]
    InputRowsLimitExceeded { limit: usize },
    #[error("duplicate account child scope: {0:?}")]
    DuplicateScope(Box<ScopeKey>),
    #[error("account graph allocation failed")]
    Allocation,
}

struct ProjectedRows<'a> {
    resources: Vec<&'a ResourceKey>,
    edges: Vec<&'a ReferenceOutcome<'a>>,
    scopes: Vec<&'a (ScopeKey, ScopeOutcome)>,
}

#[derive(Debug, PartialEq)]
pub struct AccountSnapshot<'a> {
    account: &'a AccountId,
    outcome: ScopeOutcome,
    coverage: AccountCoverage,
    resources: Vec<&'a ResourceKey>,
    edges: Vec<&'a ReferenceOutcome<'a>>,
    scopes: Vec<&'a (ScopeKey, ScopeOutcome)>,
}

impl<'a> AccountSnapshot<'a> {
    pub fn from_evidence(input: &AccountEvidence<'a, '_>) -> Result<Self, AccountError> {
        project_account(input)
    }

    pub fn account(&self) -> &AccountId {
        self.account
    }

    pub fn coverage(&self) -> AccountCoverage {
        self.coverage
    }

    pub fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }

    pub fn is_complete(&self) -> bool {
        self.coverage == AccountCoverage::Complete
    }

    pub fn resources(&self) -> &[&'a ResourceKey] {
        &self.resources
    }

    pub fn edges(&self) -> &[&'a ReferenceOutcome<'a>] {
        &self.edges
    }

    pub fn child_scopes(&self) -> &[&'a (ScopeKey, ScopeOutcome)] {
        &self.scopes
    }
}

#[derive(Debug, Default)]
pub struct AccountPublication<'a> {
    snapshot: Option<AccountSnapshot<'a>>,
}

impl<'a> AccountPublication<'a> {
    pub fn replace(&mut self, input: &AccountEvidence<'a, '_>) -> Result<(), AccountError> {
        self.snapshot = None;
        self.snapshot = Some(project_account(input)?);
        Ok(())
    }

    pub fn replace_from_snapshot(
        &mut self,
        account: &'a AccountId,
        outcome: Option<AccountOutcome<'a>>,
        graph: &SnapshotEvidence<'a>,
        scopes: &'a [(ScopeKey, ScopeOutcome)],
    ) -> Result<(), AccountError> {
        self.snapshot = None;
        self.snapshot = Some(project_account_snapshot(account, outcome, graph, scopes)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&AccountSnapshot<'a>> {
        self.snapshot.as_ref()
    }
}

pub fn project_account_snapshot<'a>(
    account: &'a AccountId,
    outcome: Option<AccountOutcome<'a>>,
    graph: &SnapshotEvidence<'a>,
    scopes: &'a [(ScopeKey, ScopeOutcome)],
) -> Result<AccountSnapshot<'a>, AccountError> {
    let outcome = checked_outcome(account, outcome)?;
    let graph = CanonicalGraph::from_snapshot(graph)?;
    let evidence = AccountEvidence {
        account,
        outcome: Some(outcome),
        graph: &graph,
        scopes,
    };
    project_account(&evidence)
}

fn checked_outcome<'a>(
    account: &'a AccountId,
    outcome: Option<AccountOutcome<'a>>,
) -> Result<AccountOutcome<'a>, AccountError> {
    let outcome = outcome.ok_or(AccountError::AccountAbsent)?;
    if outcome.account != account {
        return Err(AccountError::OutcomeAccountMismatch);
    }
    Ok(outcome)
}

pub fn project_account<'a, 'graph>(
    input: &AccountEvidence<'a, 'graph>,
) -> Result<AccountSnapshot<'a>, AccountError> {
    let observation = input.outcome.ok_or(AccountError::AccountAbsent)?;
    if observation.account != input.account {
        return Err(AccountError::OutcomeAccountMismatch);
    }
    let outcome = observation.status;
    let graph_rows = input
        .graph
        .nodes()
        .len()
        .checked_add(input.graph.edges().len())
        .and_then(|rows| rows.checked_add(input.graph.evidence().len()))
        .ok_or(AccountError::InputRowsLimitExceeded {
            limit: MAX_ACCOUNT_INPUT_ROWS,
        })?;
    let scope_limit = MAX_ACCOUNT_INPUT_ROWS.checked_sub(graph_rows).ok_or(
        AccountError::InputRowsLimitExceeded {
            limit: MAX_ACCOUNT_INPUT_ROWS,
        },
    )?;
    if input.scopes.len() > scope_limit {
        return Err(AccountError::InputRowsLimitExceeded {
            limit: MAX_ACCOUNT_INPUT_ROWS,
        });
    }
    let rows = project_rows(input)?;
    let incomplete_count = rows
        .scopes
        .iter()
        .filter(|scope| scope.1 != ScopeOutcome::Complete)
        .count();
    let coverage = decision::account_coverage(
        outcome == ScopeOutcome::Complete,
        outcome != ScopeOutcome::Unobserved,
        input.graph.coverage() == crate::maps::graph::SnapshotCoverage::Complete,
        incomplete_count,
    );
    Ok(AccountSnapshot {
        account: input.account,
        outcome,
        coverage,
        resources: rows.resources,
        edges: rows.edges,
        scopes: rows.scopes,
    })
}

fn project_rows<'a, 'graph>(
    input: &AccountEvidence<'a, 'graph>,
) -> Result<ProjectedRows<'a>, AccountError> {
    let resources = collect_resources(input.graph.nodes(), input.account)?;
    let edges = collect_edges(input.graph.edges(), input.account)?;
    let scopes = collect_scopes(input.scopes, input.account)?;
    Ok(ProjectedRows {
        resources,
        edges,
        scopes,
    })
}

fn collect_resources<'a>(
    rows: &[&'a ResourceKey],
    account: &AccountId,
) -> Result<Vec<&'a ResourceKey>, AccountError> {
    let mut selected = Vec::new();
    for row in rows {
        if decision::belongs_to_account(row.account.as_str(), account.as_str()) {
            if selected.len() == selected.capacity() {
                selected
                    .try_reserve(1)
                    .map_err(|_| AccountError::Allocation)?;
            }
            selected.push(*row);
        }
    }
    Ok(selected)
}

fn collect_edges<'a>(
    rows: &[&'a ReferenceOutcome<'a>],
    account: &AccountId,
) -> Result<Vec<&'a ReferenceOutcome<'a>>, AccountError> {
    let mut selected = Vec::new();
    for row in rows {
        if decision::belongs_to_account(row.from().account(), account.as_str()) {
            if selected.len() == selected.capacity() {
                selected
                    .try_reserve(1)
                    .map_err(|_| AccountError::Allocation)?;
            }
            selected.push(*row);
        }
    }
    Ok(selected)
}

fn collect_scopes<'a>(
    rows: &'a [(ScopeKey, ScopeOutcome)],
    account: &AccountId,
) -> Result<Vec<&'a (ScopeKey, ScopeOutcome)>, AccountError> {
    let mut selected = Vec::new();
    let mut count: usize = 0;
    for row in rows {
        if decision::belongs_to_account(row.0.account().as_str(), account.as_str()) {
            let Some(next_count) = count.checked_add(1) else {
                return Err(AccountError::ScopeLimitExceeded {
                    actual: usize::MAX,
                    limit: MAX_ACCOUNT_SCOPES,
                });
            };
            if !decision::scopes_admitted(next_count) {
                return Err(AccountError::ScopeLimitExceeded {
                    actual: next_count,
                    limit: MAX_ACCOUNT_SCOPES,
                });
            }
            count = next_count;
            if selected.len() < MAX_ACCOUNT_SCOPES {
                if selected.len() == selected.capacity() {
                    selected
                        .try_reserve(1)
                        .map_err(|_| AccountError::Allocation)?;
                }
                selected.push(row);
            }
        }
    }
    selected.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    if let Some(scope) = selected.windows(2).find_map(|pair| {
        pair.first()
            .zip(pair.get(1))
            .filter(|(left, right)| left.0 == right.0)
            .map(|(left, _)| left.0.clone())
    }) {
        return Err(AccountError::DuplicateScope(Box::new(scope)));
    }
    Ok(selected)
}
