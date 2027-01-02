use super::decision::{self, Counts, Disposition, Reason, Refusal, refuse};
use aws_inventory::cost_command::report::CandidateKey;
use inventory_assessment::evidence::estate::{
    EstateDisposition, EstateError, EstateReason, classify_estate_report,
};
use inventory_core::{
    inventory::{AccountId, ResourceKey},
    record::Record,
};
use inventory_deployment::Stored;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selected<'a> {
    pub key: &'a ResourceKey,
    pub disposition: Disposition,
    pub reason: EstateReason,
    pub exclusion: Option<&'static str>,
}

pub(crate) const fn disposition(value: EstateDisposition) -> Disposition {
    match value {
        EstateDisposition::Deployed => Disposition::Deployed,
        EstateDisposition::Excluded => Disposition::Excluded,
        EstateDisposition::Unknown => Disposition::Unknown,
        EstateDisposition::Unreadable => Disposition::Unreadable,
    }
}

pub(crate) const fn disposition_name(value: Disposition) -> &'static str {
    match value {
        Disposition::Deployed => "deployed",
        Disposition::Excluded => "excluded",
        Disposition::Unknown => "unknown",
        Disposition::Unreadable => "unreadable",
    }
}

pub(crate) const fn reason_name(reason: EstateReason) -> &'static str {
    match reason {
        EstateReason::OwnerCreated => "owner_created",
        EstateReason::DefaultVpc => "default_vpc",
        EstateReason::MainRouteTable => "main_route_table",
        EstateReason::MissingVpcEvidence => "missing_vpc_evidence",
        EstateReason::MissingSecurityGroupEvidence => "missing_security_group_evidence",
        EstateReason::MissingRoleEvidence => "missing_role_evidence",
        EstateReason::MissingKmsAliasEvidence => "missing_kms_alias_evidence",
        EstateReason::AmbiguousVpcEvidence => "ambiguous_vpc_evidence",
        EstateReason::IncompleteVpcEvidence => "incomplete_vpc_evidence",
        EstateReason::IncompleteResource => "incomplete_resource",
        EstateReason::UnresolvedField => "unresolved_field",
        EstateReason::NoDeploymentRule => "no_deployment_rule",
        EstateReason::InvalidRecord => "invalid_record",
        EstateReason::IncompleteEvidence => "incomplete_evidence",
        EstateReason::IdentityMismatch => "identity_mismatch",
        EstateReason::RuleExcluded => "rule_excluded",
        EstateReason::MissingParentEvidence => "missing_parent_evidence",
    }
}

pub(crate) fn classify<'a>(
    records: &'a [(ResourceKey, Record)],
    catalog: &[u8],
    account: Option<&AccountId>,
) -> Result<Vec<Selected<'a>>, Refusal> {
    let rows = records
        .iter()
        .map(|(key, record)| Stored {
            account: key.account.as_str(),
            region: key.region.as_str(),
            kind: key.kind.as_str(),
            id: key.id.as_str(),
            record: record.as_bytes(),
        })
        .collect::<Vec<_>>();
    let report = classify_estate_report(&rows, catalog).map_err(|error| match error {
        EstateError::Catalog(_) => refuse(Reason::Catalog, error.to_string()),
        EstateError::Classification(_) => refuse(Reason::HistoryInvalid, error.to_string()),
        EstateError::TooManyRows { .. }
        | EstateError::RecordTooLarge { .. }
        | EstateError::InputBytesExceeded { .. }
        | EstateError::InputChanged
        | EstateError::AllocationFailed => refuse(Reason::SourceTooLarge, error.to_string()),
    })?;
    if report.records.len() != records.len() {
        return Err(refuse(
            Reason::SourceTooLarge,
            "the estate classifier did not classify every record",
        ));
    }
    let mut selected = records
        .iter()
        .zip(report.records)
        .filter(|((key, _), _)| account.is_none_or(|item_account| key.account == *item_account))
        .map(|((key, _), estate)| Selected {
            key,
            disposition: disposition(estate.disposition),
            reason: estate.reason,
            exclusion: estate.exclusion,
        })
        .collect::<Vec<_>>();
    selected.sort_unstable_by(|left, right| left.key.cmp(right.key));
    Ok(selected)
}

pub(crate) fn counts(selected: &[Selected<'_>]) -> Result<Counts, Refusal> {
    decision::count(selected.iter().map(|item| item.disposition))
        .ok_or_else(|| refuse(Reason::SourceTooLarge, "estate counts overflow"))
}

pub(crate) fn stored_keys(records: &[(ResourceKey, Record)]) -> BTreeSet<CandidateKey> {
    records
        .iter()
        .map(|(key, _)| {
            (
                key.account.as_str().to_owned(),
                key.region.as_str().to_owned(),
                key.id.as_str().to_owned(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
