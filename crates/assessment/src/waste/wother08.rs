use std::collections::HashMap;
use std::collections::hash_map::Entry;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wother08/flux_core.rs"]
pub(crate) mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredSandboxStack,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExpiredSandboxStack => "other.expired_sandbox_stack",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Sandbox,
    Production,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackState {
    CreateComplete,
    UpdateComplete,
    RollbackComplete,
    UpdateRollbackComplete,
    CreateFailed,
    RollbackFailed,
    UpdateFailed,
    InProgress,
    Deleted,
}

impl StackState {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == is_terminal_spec(*self),))]
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            StackState::CreateComplete
                | StackState::UpdateComplete
                | StackState::RollbackComplete
                | StackState::UpdateRollbackComplete
                | StackState::CreateFailed
                | StackState::RollbackFailed
                | StackState::UpdateFailed
        )
    }
}

/// Stack-level evidence. Expiry and assessment instants are Unix seconds in UTC.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackEvidence {
    pub environment: Option<Environment>,
    pub status: Option<StackState>,
    pub expires_at_unix_seconds: Option<i128>,
    pub assessed_at_unix_seconds: Option<i128>,
    pub retention_protected: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub check: CheckId,
    pub grace_seconds: i128,
}

impl PolicyRow {
    pub const EXPIRED_SANDBOX_STACK: PolicyRow = PolicyRow {
        check: CheckId::ExpiredSandboxStack,
        grace_seconds: 86_400,
    };
    pub const TABLE: [PolicyRow; 1] = [PolicyRow::EXPIRED_SANDBOX_STACK];
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEnvironmentTag,
    MissingStatus,
    MissingExpiry,
    MissingAssessmentTime,
    InvalidAssessmentTime,
    MissingProtection,
    MissingStackResourceInventory,
    IncompleteStackResourceInventory,
    MissingStackOwnerEvidence,
    IncompleteStackOwnerInventory,
    OwnerExempt,
    ConflictingEvidence,
    WrongScope,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    Retained,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Complete stack-resource closure and owner-exemption state captured for this stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackResourceInventory<'a> {
    pub stack_id: &'a str,
    pub resource_ids: &'a [&'a str],
    pub resource_evidence: InventoryCompleteness,
    pub owner_evidence: OwnerEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryCompleteness {
    Missing,
    Incomplete,
    Complete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerEvidence {
    Missing,
    Incomplete,
    Complete { exempt: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record<'a> {
    pub stack_id: &'a str,
    pub resource_id: &'a str,
    pub evidence: StackEvidence,
    pub inventory: StackResourceInventory<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub stack_id: &'a str,
    pub check: CheckId,
    pub classification: Classification,
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn is_terminal_spec(status: StackState) -> bool {
    match status {
        StackState::CreateComplete
        | StackState::UpdateComplete
        | StackState::RollbackComplete
        | StackState::UpdateRollbackComplete
        | StackState::CreateFailed
        | StackState::RollbackFailed
        | StackState::UpdateFailed => true,
        StackState::InProgress | StackState::Deleted => false,
    }
}

pub open spec fn conflict_outcome_spec(conflicting: bool, actionable: bool) -> Option<Classification> {
    if !conflicting {
        None
    } else if actionable {
        Some(Classification::NotAssessed(NotAssessedReason::ConflictingEvidence))
    } else {
        Some(Classification::NotEligible)
    }
}

pub open spec fn overlay_spec(
    classification: Classification,
    inventory_failure: Option<NotAssessedReason>,
) -> Classification {
    match classification {
        Classification::Finding => match inventory_failure {
            None => Classification::Finding,
            Some(reason) => Classification::NotAssessed(reason),
        },
        other => other,
    }
}

pub open spec fn owner_outcome_spec(owner: OwnerEvidence) -> Option<NotAssessedReason> {
    match owner {
        OwnerEvidence::Missing => Some(NotAssessedReason::MissingStackOwnerEvidence),
        OwnerEvidence::Incomplete => Some(NotAssessedReason::IncompleteStackOwnerInventory),
        OwnerEvidence::Complete { exempt } => {
            if exempt {
                Some(NotAssessedReason::OwnerExempt)
            } else {
                None
            }
        }
    }
}

pub open spec fn inventory_outcome_spec(
    scope_ok: bool,
    completeness: InventoryCompleteness,
    owner: OwnerEvidence,
) -> Option<NotAssessedReason> {
    if !scope_ok {
        Some(NotAssessedReason::WrongScope)
    } else {
        match completeness {
            InventoryCompleteness::Missing => {
                Some(NotAssessedReason::MissingStackResourceInventory)
            }
            InventoryCompleteness::Incomplete => {
                Some(NotAssessedReason::IncompleteStackResourceInventory)
            }
            InventoryCompleteness::Complete => owner_outcome_spec(owner),
        }
    }
}

pub open spec fn cutoff_spec(assessed_at: i128, grace: i128) -> Option<i128> {
    let diff = assessed_at as int - grace as int;
    if i128::MIN as int <= diff && diff <= i128::MAX as int {
        Some(diff as i128)
    } else {
        None
    }
}

pub open spec fn classify_spec(evidence: StackEvidence, grace: i128) -> Classification {
    match evidence.environment {
        None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(Environment::Production) => Classification::NotEligible,
        Some(Environment::Sandbox) => match evidence.status {
            None => Classification::NotAssessed(NotAssessedReason::MissingStatus),
            Some(status) => if !is_terminal_spec(status) {
                Classification::NotEligible
            } else {
                match evidence.expires_at_unix_seconds {
                    None => Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                    Some(expiry) => match evidence.assessed_at_unix_seconds {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingAssessmentTime,
                        ),
                        Some(assessed_at) => match cutoff_spec(assessed_at, grace) {
                            None => Classification::NotAssessed(
                                NotAssessedReason::InvalidAssessmentTime,
                            ),
                            Some(cutoff) => if expiry > cutoff {
                                Classification::NotEligible
                            } else {
                                match evidence.retention_protected {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingProtection,
                                    ),
                                    Some(protected) => if protected {
                                        Classification::Retained
                                    } else {
                                        Classification::Finding
                                    },
                                }
                            },
                        },
                    },
                }
            },
        },
    }
}
}

/// Classifies one stack from its stack-level evidence alone. Inventory and owner
/// checks are applied by `assess` to stacks that would otherwise be findings.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(evidence, policy.grace_seconds),
))]
pub fn classify(evidence: StackEvidence, policy: PolicyRow) -> Classification {
    match evidence.environment {
        None => Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag),
        Some(Environment::Production) => Classification::NotEligible,
        Some(Environment::Sandbox) => match evidence.status {
            None => Classification::NotAssessed(NotAssessedReason::MissingStatus),
            Some(status) if !status.is_terminal() => Classification::NotEligible,
            Some(_) => match evidence.expires_at_unix_seconds {
                None => Classification::NotAssessed(NotAssessedReason::MissingExpiry),
                Some(expiry) => match evidence.assessed_at_unix_seconds {
                    None => Classification::NotAssessed(NotAssessedReason::MissingAssessmentTime),
                    Some(assessed_at) => match assessed_at.checked_sub(policy.grace_seconds) {
                        None => {
                            Classification::NotAssessed(NotAssessedReason::InvalidAssessmentTime)
                        }
                        Some(cutoff) if !flux_core::expiry_passed(expiry, cutoff) => {
                            Classification::NotEligible
                        }
                        Some(_) => match evidence.retention_protected {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::MissingProtection)
                            }
                            Some(protected) if flux_core::cleanup_is_allowed(protected) => {
                                Classification::Finding
                            }
                            Some(_) => Classification::Retained,
                        },
                    },
                },
            },
        },
    }
}

/// Decides a conflicting stack: silent when no record is actionable, otherwise
/// ConflictingEvidence. `None` means the records agree and the first record decides.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == conflict_outcome_spec(conflicting, actionable),
))]
pub fn conflict_outcome(conflicting: bool, actionable: bool) -> Option<Classification> {
    if !conflicting {
        None
    } else if actionable {
        Some(Classification::NotAssessed(
            NotAssessedReason::ConflictingEvidence,
        ))
    } else {
        Some(Classification::NotEligible)
    }
}

/// Applies the group's inventory and owner overlay to a would-be finding only.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == overlay_spec(classification, inventory_failure),
))]
pub fn overlay(
    classification: Classification,
    inventory_failure: Option<NotAssessedReason>,
) -> Classification {
    match classification {
        Classification::Finding => match inventory_failure {
            None => Classification::Finding,
            Some(reason) => Classification::NotAssessed(reason),
        },
        other => other,
    }
}

fn is_actionable(evidence: StackEvidence) -> bool {
    classify(evidence, PolicyRow::EXPIRED_SANDBOX_STACK) != Classification::NotEligible
}

/// Owner evidence that excludes a stack; complete, non-exempt owner evidence does not.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == owner_outcome_spec(owner),
))]
pub fn owner_outcome(owner: OwnerEvidence) -> Option<NotAssessedReason> {
    match owner {
        OwnerEvidence::Missing => Some(NotAssessedReason::MissingStackOwnerEvidence),
        OwnerEvidence::Incomplete => Some(NotAssessedReason::IncompleteStackOwnerInventory),
        OwnerEvidence::Complete { exempt } => {
            if exempt {
                Some(NotAssessedReason::OwnerExempt)
            } else {
                None
            }
        }
    }
}

/// Inventory scope and completeness outcome. Scope is checked first, then resource
/// closure, then owner evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == inventory_outcome_spec(scope_ok, completeness, owner),
))]
pub fn inventory_outcome(
    scope_ok: bool,
    completeness: InventoryCompleteness,
    owner: OwnerEvidence,
) -> Option<NotAssessedReason> {
    if !scope_ok {
        Some(NotAssessedReason::WrongScope)
    } else {
        match completeness {
            InventoryCompleteness::Missing => {
                Some(NotAssessedReason::MissingStackResourceInventory)
            }
            InventoryCompleteness::Incomplete => {
                Some(NotAssessedReason::IncompleteStackResourceInventory)
            }
            InventoryCompleteness::Complete => owner_outcome(owner),
        }
    }
}

fn inventory_failure(record: Record<'_>) -> Option<NotAssessedReason> {
    let inventory = record.inventory;
    let scope_ok = inventory.stack_id == record.stack_id
        && inventory.resource_ids.contains(&record.resource_id);
    inventory_outcome(
        scope_ok,
        inventory.resource_evidence,
        inventory.owner_evidence,
    )
}

/// All records for one stack. Conflicts are detected against the first record; the
/// first inventory failure across every record is kept, so out-of-scope resource rows
/// fail closed even when they arrive after an in-scope row. A conflict is reported only
/// when some record is assessable; a conflict where every record is not eligible is silent.
struct Group<'a> {
    first: Record<'a>,
    conflicting: bool,
    actionable: bool,
    inventory_failure: Option<NotAssessedReason>,
}

impl<'a> Group<'a> {
    fn new(record: Record<'a>) -> Self {
        Self {
            first: record,
            conflicting: false,
            actionable: is_actionable(record.evidence),
            inventory_failure: inventory_failure(record),
        }
    }

    fn absorb(&mut self, record: Record<'a>) {
        self.conflicting |=
            record.evidence != self.first.evidence || record.inventory != self.first.inventory;
        self.actionable |= is_actionable(record.evidence);
        self.inventory_failure = self.inventory_failure.or_else(|| inventory_failure(record));
    }

    fn classification(&self) -> Classification {
        match conflict_outcome(self.conflicting, self.actionable) {
            Some(outcome) => outcome,
            None => overlay(
                classify(self.first.evidence, PolicyRow::EXPIRED_SANDBOX_STACK),
                self.inventory_failure,
            ),
        }
    }
}

/// Produces at most one stack-level result per stack. Resource rows are grouped by
/// stack, so they cannot create separate or additive savings claims. Results follow
/// the first record of each non-conflicting stack; conflicting stacks resolve through
/// conflict_outcome, and eligible-not-expired stacks produce no result.
pub fn assess<'a>(records: &[Record<'a>]) -> Vec<Assessment<'a>> {
    let mut groups: HashMap<&'a str, Group<'a>> = HashMap::with_capacity(records.len());
    let mut order: Vec<&'a str> = Vec::with_capacity(records.len());
    for record in records {
        match groups.entry(record.stack_id) {
            Entry::Occupied(mut entry) => entry.get_mut().absorb(*record),
            Entry::Vacant(entry) => {
                order.push(record.stack_id);
                entry.insert(Group::new(*record));
            }
        }
    }

    order
        .into_iter()
        .filter_map(|stack_id| {
            groups.get(stack_id).map(|group| Assessment {
                stack_id,
                check: CheckId::ExpiredSandboxStack,
                classification: group.classification(),
            })
        })
        .filter(|assessment| assessment.classification != Classification::NotEligible)
        .collect()
}
