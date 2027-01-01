use super::{
    ENTITIES_OPERATION, ENTITIES_RULE_ID, EVENTS_OPERATION, EVENTS_RULE_ID, HEALTH_SERVICE,
    OrganizationHealthError, OrganizationHealthScope, organization_scope_count_admitted,
};
use crate::evidence::e02::{
    self, EvidenceRequestPlan, OperationKinds, RuleRequirements, ScopeEvidence, ScopeState,
    UnknownReason,
};
use crate::snapshot::s02::SweepSnapshot;
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};

struct ScopeOnlyOperations;

impl OperationKinds for ScopeOnlyOperations {
    fn supports(&self, _scope: &ScopeKey, _kind: &Kind) -> bool {
        false
    }
}

struct HealthScopeKeys {
    events: Vec<ScopeKey>,
    entities: Vec<ScopeKey>,
}

pub(super) fn assess(
    snapshot: &SweepSnapshot,
) -> Result<Vec<OrganizationHealthScope>, OrganizationHealthError> {
    let identity = snapshot.identity();
    let accounts = identity.accounts();
    let regions = identity.regions();
    if !organization_scope_count_admitted(accounts.len(), regions.len()) {
        return Err(OrganizationHealthError::ScopeLimit);
    }
    let count = accounts
        .len()
        .checked_mul(regions.len())
        .ok_or(OrganizationHealthError::ScopeLimit)?;
    if count > e02::MAX_SCOPE_EVIDENCE || count > e02::MAX_OPERATIONS {
        return Err(OrganizationHealthError::QueryLimit);
    }
    let keys = scope_keys(accounts, regions, count)?;
    let event_evidence = scope_evidence(snapshot, &keys.events)?;
    let entity_evidence = scope_evidence(snapshot, &keys.entities)?;
    let event_rule = [rule(EVENTS_RULE_ID, &keys.events)];
    let entity_rule = [rule(ENTITIES_RULE_ID, &keys.entities)];
    let event_plan =
        e02::compile_requests(&ScopeOnlyOperations, &event_rule, &[], &event_evidence, &[])
            .map_err(map_plan_error)?;
    let entity_plan = e02::compile_requests(
        &ScopeOnlyOperations,
        &entity_rule,
        &[],
        &entity_evidence,
        &[],
    )
    .map_err(map_plan_error)?;
    collect_scopes(&event_plan, &entity_plan, &keys, accounts, regions, count)
}

fn rule<'a>(rule_id: &'a str, operations: &'a [ScopeKey]) -> RuleRequirements<'a> {
    RuleRequirements {
        rule_id,
        fields: &[],
        operations,
        details: &[],
    }
}

fn scope_keys(
    accounts: &[AccountId],
    regions: &[Region],
    count: usize,
) -> Result<HealthScopeKeys, OrganizationHealthError> {
    let service = ServiceId::parse(HEALTH_SERVICE)
        .map_err(|_| OrganizationHealthError::InvalidScopeEvidence)?;
    let mut events = Vec::new();
    let mut entities = Vec::new();
    events.try_reserve_exact(count)?;
    entities.try_reserve_exact(count)?;
    for account in accounts {
        for region in regions {
            events.push(scope_key(account, region, &service, EVENTS_OPERATION)?);
            entities.push(scope_key(account, region, &service, ENTITIES_OPERATION)?);
        }
    }
    Ok(HealthScopeKeys { events, entities })
}

fn scope_key(
    account: &AccountId,
    region: &Region,
    service: &ServiceId,
    operation_name: &str,
) -> Result<ScopeKey, OrganizationHealthError> {
    let operation = OperationId::parse(operation_name)
        .map_err(|_| OrganizationHealthError::InvalidScopeEvidence)?;
    ScopeKey::new(
        account.clone(),
        region.clone(),
        service.clone(),
        operation,
        None,
    )
    .map_err(|_| OrganizationHealthError::InvalidScopeEvidence)
}

fn scope_evidence<'a>(
    snapshot: &SweepSnapshot,
    keys: &'a [ScopeKey],
) -> Result<Vec<ScopeEvidence<'a>>, OrganizationHealthError> {
    let identity = snapshot.identity();
    let has_service = identity
        .services()
        .iter()
        .any(|service| service.as_str() == HEALTH_SERVICE);
    let mut evidence = crate::try_vec_exact(keys.len(), OrganizationHealthError::Allocation)?;
    append_scope_evidence(snapshot, keys, has_service, &mut evidence)?;
    Ok(evidence)
}

fn append_scope_evidence<'a>(
    snapshot: &SweepSnapshot,
    keys: &'a [ScopeKey],
    has_service: bool,
    evidence: &mut Vec<ScopeEvidence<'a>>,
) -> Result<(), OrganizationHealthError> {
    let identity = snapshot.identity();
    for key in keys {
        let observed = has_service
            && identity
                .operations()
                .iter()
                .any(|operation| operation == key.operation());
        let outcome = if observed {
            snapshot
                .coverage()
                .iter()
                .find(|entry| {
                    entry.account() == key.account()
                        && entry.region() == key.region()
                        && entry.service() == key.service()
                        && entry.operation() == key.operation()
                })
                .map_or(ScopeOutcome::Unobserved, |entry| entry.outcome())
        } else {
            ScopeOutcome::Unobserved
        };
        evidence.push(ScopeEvidence {
            scope: key,
            outcome,
        });
    }
    Ok(())
}

fn collect_scopes(
    event_plan: &EvidenceRequestPlan<'_>,
    entity_plan: &EvidenceRequestPlan<'_>,
    keys: &HealthScopeKeys,
    accounts: &[AccountId],
    regions: &[Region],
    count: usize,
) -> Result<Vec<OrganizationHealthScope>, OrganizationHealthError> {
    let mut scopes = crate::try_vec_exact(count, OrganizationHealthError::Allocation)?;
    let mut index = 0usize;
    for account in accounts {
        for region in regions {
            let events_key = keys
                .events
                .get(index)
                .ok_or(OrganizationHealthError::InvalidScopeEvidence)?;
            let entities_key = keys
                .entities
                .get(index)
                .ok_or(OrganizationHealthError::InvalidScopeEvidence)?;
            let events = planned_outcome(event_plan, events_key)?;
            let entities = planned_outcome(entity_plan, entities_key)?;
            let outcome = combine_scope_outcomes(events, entities);
            scopes.push(OrganizationHealthScope {
                account: account.clone(),
                region: region.clone(),
                outcome,
                status: super::decision::initial_scope_status(outcome),
            });
            index = index
                .checked_add(1)
                .ok_or(OrganizationHealthError::InvalidScopeEvidence)?;
        }
    }
    Ok(scopes)
}

fn combine_scope_outcomes(first: ScopeOutcome, second: ScopeOutcome) -> ScopeOutcome {
    use ScopeOutcome::{Complete, Failed, Inaccessible, Partial, Unobserved, Unsupported};
    match (first, second) {
        (Failed, _) | (_, Failed) => Failed,
        (Inaccessible, _) | (_, Inaccessible) => Inaccessible,
        (Unsupported, _) | (_, Unsupported) => Unsupported,
        (Partial, _) | (_, Partial) => Partial,
        (Unobserved, _) | (_, Unobserved) => Unobserved,
        (Complete, Complete) => Complete,
    }
}
fn planned_outcome(
    plan: &EvidenceRequestPlan<'_>,
    key: &ScopeKey,
) -> Result<ScopeOutcome, OrganizationHealthError> {
    let scope = plan
        .scopes
        .iter()
        .find(|assessment| assessment.scope == key)
        .ok_or(OrganizationHealthError::InvalidScopeEvidence)?;
    Ok(match scope.state {
        ScopeState::Verified => ScopeOutcome::Complete,
        ScopeState::Pending => ScopeOutcome::Unobserved,
        ScopeState::Unknown { reason, .. } => match reason {
            UnknownReason::Partial => ScopeOutcome::Partial,
            UnknownReason::Unsupported => ScopeOutcome::Unsupported,
            UnknownReason::Inaccessible => ScopeOutcome::Inaccessible,
            UnknownReason::Failed => ScopeOutcome::Failed,
            UnknownReason::Unobserved | UnknownReason::ConflictingScopeEvidence => {
                ScopeOutcome::Unobserved
            }
        },
    })
}

fn map_plan_error(error: e02::PlanError) -> OrganizationHealthError {
    match error {
        e02::PlanError::Allocation => OrganizationHealthError::Allocation,
        e02::PlanError::Limit { .. }
        | e02::PlanError::UnselectedResource
        | e02::PlanError::UnrequiredField
        | e02::PlanError::UnrequestedOperation
        | e02::PlanError::UnselectedBulkResource
        | e02::PlanError::UnrequiredBulkField
        | e02::PlanError::UnrequestedBulkOperation
        | e02::PlanError::IncompatibleDetailScope
        | e02::PlanError::IncompatibleBulkScope
        | e02::PlanError::UnrequestedScopeEvidence
        | e02::PlanError::InvalidRuleId
        | e02::PlanError::DetailRuleMismatch => OrganizationHealthError::InvalidScopeEvidence,
    }
}
