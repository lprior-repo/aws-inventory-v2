use super::{EndpointEvidenceSet, Observation, OperationScope};

impl<'a> EndpointEvidenceSet<'a> {
    pub(crate) fn operation_census<'query>(
        &'query self,
        operation_scope: &OperationScope<'query>,
    ) -> Option<impl Iterator<Item = &'a Observation> + Clone + 'query> {
        let OperationScope {
            account,
            region,
            service,
            operation,
            sweep_id,
        } = *operation_scope;
        let operation_key = (account, region, service, operation);
        let authority = self.native_authority.as_ref()?;
        if !operation_scopes_complete(authority, self, operation_scope) {
            return None;
        }
        Some(
            authority
                .retirement_members
                .iter()
                .filter_map(move |member| {
                    let authority_scope = usize::try_from(member.scope)
                        .ok()
                        .and_then(|index| authority.scopes.get(index))?;
                    let identity =
                        super::super::s06::persisted_root_operation_identity(authority_scope.key)?;
                    if !super::super::s06::root_operation_identity_matches(
                        &identity,
                        &operation_key,
                    ) {
                        return None;
                    }
                    let latest = authority_scope
                        .sweeps
                        .iter()
                        .max_by_key(|sweep| sweep.sequence)?;
                    let index = usize::try_from(member.resource).ok()?;
                    let entry = self.entries.get(index)?;
                    (operation_sweep_is_complete(latest, sweep_id)
                        && member.evidence.missing_complete == 0
                        && member.evidence.observed_sweep == latest.sweep_id
                        && entry.observation.key().account.as_str() == account
                        && entry.observation.key().region.as_str() == region
                        && self.native_member_index(&entry.endpoint()) == Some(member.resource))
                    .then_some(entry.observation)
                }),
        )
    }

    pub(crate) fn operation_scope_is_complete(&self, operation_scope: &OperationScope<'_>) -> bool {
        let Some(authority) = self.native_authority.as_ref() else {
            return false;
        };
        operation_scopes_complete(authority, self, operation_scope)
    }
}

fn operation_scopes_complete(
    authority: &super::super::s06::AuthoritySnapshot<'_>,
    evidence: &EndpointEvidenceSet<'_>,
    operation_scope: &OperationScope<'_>,
) -> bool {
    let OperationScope {
        account,
        region,
        service,
        operation,
        sweep_id,
    } = *operation_scope;
    let operation_key = (account, region, service, operation);
    let mut found = false;
    for (ordinal, authority_scope) in authority.scopes.iter().enumerate() {
        if !super::super::s06::persisted_root_operation_identity(authority_scope.key).is_some_and(
            |identity| {
                super::super::s06::root_operation_identity_matches(&identity, &operation_key)
            },
        ) {
            continue;
        }
        found = true;
        let Ok(scope_index) = u32::try_from(ordinal) else {
            return false;
        };
        let Some(latest) = authority_scope
            .sweeps
            .iter()
            .max_by_key(|sweep| sweep.sequence)
        else {
            return false;
        };
        if !operation_scope_members_complete(
            authority,
            evidence,
            scope_index,
            &(latest, sweep_id),
            &(account, region),
        ) {
            return false;
        }
    }
    found
}

fn operation_scope_members_complete(
    authority: &super::super::s06::AuthoritySnapshot<'_>,
    evidence: &EndpointEvidenceSet<'_>,
    scope: u32,
    &(latest, sweep_id): &(&super::super::s06::SweepOutcome<'_>, &str),
    &(account, region): &(&str, &str),
) -> bool {
    operation_sweep_is_complete(latest, sweep_id)
        && authority
            .retirement_members
            .iter()
            .filter(|member| member.scope == scope)
            .all(|member| {
                operation_member_is_current(evidence, member, latest.sweep_id, account, region)
            })
}

fn operation_sweep_is_complete(
    sweep: &super::super::s06::SweepOutcome<'_>,
    sweep_id: &str,
) -> bool {
    sweep.sweep_id == sweep_id
        && sweep.outcome == super::super::s06::RecordOutcome::Complete
        && sweep.authority_complete
        && sweep
            .selected_prefixes
            .iter()
            .any(|prefix| !prefix.is_empty())
        && sweep.generation == sweep.authority_generation
}

fn operation_member_is_current(
    evidence: &EndpointEvidenceSet<'_>,
    member: &super::super::s06::ResourceScope<'_>,
    sweep_id: &str,
    account: &str,
    region: &str,
) -> bool {
    let Ok(resource_index) = usize::try_from(member.resource) else {
        return false;
    };
    let Some(entry) = evidence.entries.get(resource_index) else {
        return false;
    };
    member.evidence.observed_sweep == sweep_id
        && member.evidence.missing_complete == 0
        && entry.observation.key().account.as_str() == account
        && entry.observation.key().region.as_str() == region
        && evidence.native_member_index(&entry.endpoint()) == Some(member.resource)
}
