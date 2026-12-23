//! `Select`'s estate: classify every record of the source, then keep the
//! `--account` selection. Pure.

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

/// One resource of the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selected<'a> {
    pub key: &'a ResourceKey,
    pub disposition: Disposition,
    pub reason: EstateReason,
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
    }
}

/// `classify_estate_report` over every record read (default VPC, security
/// group, role and alias evidence is gathered across records), then the
/// `--account` selection in `ResourceKey` order.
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
        _ => refuse(Reason::SourceTooLarge, error.to_string()),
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
        .filter(|((key, _), _)| account.is_none_or(|account| key.account == *account))
        .map(|((key, _), estate)| Selected {
            key,
            disposition: disposition(estate.disposition),
            reason: estate.reason,
        })
        .collect::<Vec<_>>();
    selected.sort_unstable_by(|left, right| left.key.cmp(right.key));
    Ok(selected)
}

/// `estate_counts`: deployed + excluded + unknown + unreadable = selected.
pub(crate) fn counts(selected: &[Selected<'_>]) -> Result<Counts, Refusal> {
    decision::count(selected.iter().map(|item| item.disposition))
        .ok_or_else(|| refuse(Reason::SourceTooLarge, "estate counts overflow"))
}

/// `stored_keys`: the candidate-join keys of every record read, before the
/// `--account` selection, so the cost section is the cost command's.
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
