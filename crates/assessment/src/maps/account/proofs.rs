use super::{
    AccountCoverage, AccountError, AccountEvidence, AccountOutcome, AccountPublication,
    AccountSnapshot, decision,
};
use crate::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};

fn account() -> Option<AccountId> {
    AccountId::parse("123456789012").ok()
}

fn child_scope(account: AccountId) -> Option<ScopeKey> {
    ScopeKey::new(
        account,
        Region::parse("us-east-1").ok()?,
        ServiceId::parse("ec2").ok()?,
        OperationId::parse("DescribeInstances").ok()?,
        None,
    )
    .ok()
}

fn empty_graph() -> Option<CanonicalGraph<'static>> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &[],
        edges: &[],
        evidence: &[],
    })
    .ok()
}

#[kani::proof]
fn production_scope_membership_compares_full_account_identity() {
    let account = "123456789012";
    assert!(decision::belongs_to_account("123456789012", account));
    assert!(!decision::belongs_to_account("999999999999", account));
    kani::cover!(decision::belongs_to_account("123456789012", account));
    kani::cover!(!decision::belongs_to_account("999999999999", account));
}

#[kani::proof]
fn production_scope_bound_accepts_exact_and_rejects_adjacent_values() {
    let scopes: usize = kani::any();
    assert_eq!(
        decision::scopes_admitted(scopes),
        scopes <= super::MAX_ACCOUNT_SCOPES
    );
    kani::cover!(decision::scopes_admitted(super::MAX_ACCOUNT_SCOPES));
    kani::cover!(!decision::scopes_admitted(super::MAX_ACCOUNT_SCOPES + 1));
}

#[kani::proof]
#[kani::unwind(16)]
fn production_projection_preserves_complete_empty_account() {
    let Some(account) = account() else {
        kani::assert(false, "the account identifier fixture is valid");
        return;
    };
    let Some(graph) = empty_graph() else {
        kani::assert(false, "the complete empty canonical graph is valid");
        return;
    };
    let result = AccountSnapshot::from_evidence(&AccountEvidence {
        account: &account,
        outcome: Some(AccountOutcome {
            account: &account,
            status: ScopeOutcome::Complete,
        }),
        graph: &graph,
        scopes: &[],
    });
    let Ok(snapshot) = result else {
        kani::assert(
            false,
            "a positively observed complete empty account is accepted",
        );
        return;
    };
    assert_eq!(snapshot.coverage(), AccountCoverage::Complete);
    assert!(snapshot.resources().is_empty());
    assert!(snapshot.edges().is_empty());
    assert!(snapshot.child_scopes().is_empty());
    kani::cover!(
        snapshot.coverage() == AccountCoverage::Complete && snapshot.resources().is_empty()
    );
}

#[kani::proof]
#[kani::unwind(20)]
fn production_projection_carries_incomplete_child_scope() {
    let (Some(account), Some(graph)) = (account(), empty_graph()) else {
        kani::assert(
            false,
            "validated account and canonical graph fixtures are available",
        );
        return;
    };
    let Some(scope) = child_scope(account.clone()) else {
        kani::assert(false, "the child scope fixture is valid");
        return;
    };
    let scopes = [(scope, ScopeOutcome::Partial)];
    let result = AccountSnapshot::from_evidence(&AccountEvidence {
        account: &account,
        outcome: Some(AccountOutcome {
            account: &account,
            status: ScopeOutcome::Complete,
        }),
        graph: &graph,
        scopes: &scopes,
    });
    let Ok(snapshot) = result else {
        kani::assert(false, "incomplete child evidence remains observable");
        return;
    };
    assert_eq!(snapshot.coverage(), AccountCoverage::Incomplete);
    assert_eq!(snapshot.child_scopes(), &[&scopes[0]]);
    kani::cover!(snapshot.coverage() == AccountCoverage::Incomplete);
}

#[kani::proof]
#[kani::unwind(24)]
fn mismatched_account_outcome_is_rejected_by_production_projection() {
    let (Some(account), Some(graph)) = (account(), empty_graph()) else {
        kani::assert(
            false,
            "validated account and canonical graph fixtures are available",
        );
        return;
    };
    let Some(foreign) = AccountId::parse("999999999999").ok() else {
        kani::assert(false, "the foreign account identifier fixture is valid");
        return;
    };
    let mismatch = AccountEvidence {
        account: &account,
        outcome: Some(AccountOutcome {
            account: &foreign,
            status: ScopeOutcome::Complete,
        }),
        graph: &graph,
        scopes: &[],
    };
    assert_eq!(
        AccountSnapshot::from_evidence(&mismatch),
        Err(AccountError::OutcomeAccountMismatch)
    );
    kani::cover!(AccountSnapshot::from_evidence(&mismatch).is_err());
}

#[kani::proof]
#[kani::unwind(24)]
fn absent_account_replacement_clears_previous_complete_publication() {
    let (Some(account), Some(graph)) = (account(), empty_graph()) else {
        kani::assert(
            false,
            "validated account and canonical graph fixtures are available",
        );
        return;
    };
    let accepted = AccountEvidence {
        account: &account,
        outcome: Some(AccountOutcome {
            account: &account,
            status: ScopeOutcome::Complete,
        }),
        graph: &graph,
        scopes: &[],
    };
    let absent = AccountEvidence {
        outcome: None,
        ..accepted
    };
    let mut publication = AccountPublication::default();
    assert_eq!(publication.replace(&accepted), Ok(()));
    assert_eq!(
        publication.get().map(AccountSnapshot::coverage),
        Some(AccountCoverage::Complete)
    );
    assert_eq!(
        publication.replace(&absent),
        Err(AccountError::AccountAbsent)
    );
    assert!(publication.get().is_none());
    kani::cover!(publication.get().is_none());
}
