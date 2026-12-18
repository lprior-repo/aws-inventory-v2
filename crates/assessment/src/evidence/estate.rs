#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use inventory_core::{
    catalog::{Catalog, CatalogError},
    record::{MAX_RECORD_BYTES, MapRef},
};
use inventory_deployment::{Deployment, Evidence, Stored, needs_evidence};
use std::collections::HashMap;

pub const MAX_ESTATE_ROWS: usize = 100_000;
pub const MAX_ESTATE_INPUT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EstateCounts {
    total: usize,
    deployed: usize,
    excluded: usize,
    unknown: usize,
    unreadable: usize,
}

impl EstateCounts {
    pub const fn total(self) -> usize {
        self.total
    }

    pub const fn deployed(self) -> usize {
        self.deployed
    }

    pub const fn excluded(self) -> usize {
        self.excluded
    }

    pub const fn unknown(self) -> usize {
        self.unknown
    }

    pub const fn unreadable(self) -> usize {
        self.unreadable
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EstateError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("estate has {actual} rows; the limit is {max}")]
    TooManyRows { actual: usize, max: usize },
    #[error("record body has {actual} bytes; the per-record limit is {max}")]
    RecordTooLarge { actual: usize, max: usize },
    #[error("estate input exceeds the {max}-byte limit")]
    InputBytesExceeded { max: usize },
    #[error("could not reserve bounded estate evidence state")]
    AllocationFailed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EstateDecision {
    #[cfg_attr(flux, flux::variant(EstateDecision[0]))]
    Deployed,
    #[cfg_attr(flux, flux::variant(EstateDecision[1]))]
    Excluded,
    #[cfg_attr(flux, flux::variant(EstateDecision[2]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(EstateDecision[3]))]
    Unreadable,
}

#[cfg_attr(flux, flux::sig(
    fn(
        classified: EstateDecision[@code],
        row_readable: bool,
        evidence_complete: bool,
        requires_evidence: bool
    ) -> EstateDecision[
        if !row_readable || (!evidence_complete && requires_evidence) { 3 } else { code }
    ]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!row_readable || (requires_evidence && !evidence_complete))
        ==> result == EstateDecision::Unreadable,
    row_readable && (!requires_evidence || evidence_complete) ==> result == classified,
    result == EstateDecision::Deployed ==> row_readable && (!requires_evidence || evidence_complete)
        && classified == EstateDecision::Deployed,
))]
fn decide(
    classified: EstateDecision,
    row_readable: bool,
    evidence_complete: bool,
    requires_evidence: bool,
) -> EstateDecision {
    if !row_readable || (requires_evidence && !evidence_complete) {
        EstateDecision::Unreadable
    } else {
        classified
    }
}

#[derive(Clone, Copy)]
enum EvidenceFamily {
    Vpc,
    SecurityGroup,
    Role,
    Alias,
}

#[derive(Default)]
struct IncompleteEvidence {
    vpc: bool,
    security_group: bool,
    role: bool,
    alias: bool,
}

impl IncompleteEvidence {
    fn mark_incomplete(&mut self, family: EvidenceFamily) {
        match family {
            EvidenceFamily::Vpc => self.vpc = true,
            EvidenceFamily::SecurityGroup => self.security_group = true,
            EvidenceFamily::Role => self.role = true,
            EvidenceFamily::Alias => self.alias = true,
        }
    }

    fn is_complete(&self, family: EvidenceFamily) -> bool {
        match family {
            EvidenceFamily::Vpc => !self.vpc,
            EvidenceFamily::SecurityGroup => !self.security_group,
            EvidenceFamily::Role => !self.role,
            EvidenceFamily::Alias => !self.alias,
        }
    }
}

fn evidence_family(kind: &str) -> Option<EvidenceFamily> {
    match kind {
        "AWS::EC2::VPC" => Some(EvidenceFamily::Vpc),
        "AWS::EC2::SecurityGroup" => Some(EvidenceFamily::SecurityGroup),
        "AWS::IAM::Role" => Some(EvidenceFamily::Role),
        "AWS::KMS::Alias" => Some(EvidenceFamily::Alias),
        _ => None,
    }
}

fn required_evidence_family(kind: &str) -> Option<EvidenceFamily> {
    match kind {
        "AWS::EC2::InternetGateway" | "AWS::EC2::RouteTable" => Some(EvidenceFamily::Vpc),
        "AWS::ApiOnly::Ec2SecurityGroupRule" => Some(EvidenceFamily::SecurityGroup),
        "AWS::IAM::RolePolicy" => Some(EvidenceFamily::Role),
        "AWS::KMS::Key" => Some(EvidenceFamily::Alias),
        _ => None,
    }
}

fn mark_incomplete_evidence<'a>(
    incomplete_evidence: &mut HashMap<(&'a str, &'a str), IncompleteEvidence>,
    stored: Stored<'a>,
    family: EvidenceFamily,
) -> Result<(), EstateError> {
    let scope = (stored.account, stored.region);
    if !incomplete_evidence.contains_key(&scope) {
        incomplete_evidence
            .try_reserve(1)
            .map_err(|_| EstateError::AllocationFailed)?;
    }
    incomplete_evidence
        .entry(scope)
        .or_default()
        .mark_incomplete(family);
    Ok(())
}

fn evidence_complete_for(
    incomplete_evidence: &HashMap<(&str, &str), IncompleteEvidence>,
    stored: Stored<'_>,
) -> bool {
    match required_evidence_family(stored.kind) {
        Some(family) => match incomplete_evidence.get(&(stored.account, stored.region)) {
            Some(incomplete) => incomplete.is_complete(family),
            None => true,
        },
        None => !needs_evidence(stored.kind),
    }
}

pub fn classify_estate(
    rows: &[Stored<'_>],
    catalog_bytes: &[u8],
) -> Result<EstateCounts, EstateError> {
    validate_bounds(rows)?;
    let catalog = Catalog::borrow(catalog_bytes)?;
    let mut row_evidence_readable = Vec::new();
    row_evidence_readable
        .try_reserve_exact(rows.len())
        .map_err(|_| EstateError::AllocationFailed)?;
    row_evidence_readable.resize(rows.len(), true);
    let mut evidence = Evidence::default();
    let mut incomplete_evidence = HashMap::new();
    for (stored, readable) in rows.iter().copied().zip(row_evidence_readable.iter_mut()) {
        let payload_invalid = MapRef::from_bytes(stored.record).is_err();
        let observation_failed = evidence.observe(stored, catalog).is_err();
        let incomplete_role = stored.kind == "AWS::IAM::Role"
            && classify_row(stored, catalog, &evidence).0 == EstateDecision::Unreadable;
        if payload_invalid || observation_failed {
            *readable = false;
        }
        if (observation_failed || incomplete_role)
            && let Some(family) = evidence_family(stored.kind)
        {
            mark_incomplete_evidence(&mut incomplete_evidence, stored, family)?;
        }
    }
    let mut counts = EstateCounts { total: rows.len(), ..EstateCounts::default() };
    for (stored, readable) in rows
        .iter()
        .copied()
        .zip(row_evidence_readable.iter().copied())
    {
        let (classified, row_readable) = if readable {
            classify_row(stored, catalog, &evidence)
        } else {
            (EstateDecision::Unreadable, false)
        };
        let evidence_complete = evidence_complete_for(&incomplete_evidence, stored);
        let decision = decide(
            classified,
            row_readable,
            evidence_complete,
            needs_evidence(stored.kind),
        );
        let bucket = match decision {
            EstateDecision::Deployed => &mut counts.deployed,
            EstateDecision::Excluded => &mut counts.excluded,
            EstateDecision::Unknown => &mut counts.unknown,
            EstateDecision::Unreadable => &mut counts.unreadable,
        };
        *bucket = bucket.saturating_add(1);
    }
    Ok(counts)
}

fn validate_bounds(rows: &[Stored<'_>]) -> Result<(), EstateError> {
    if rows.len() > MAX_ESTATE_ROWS {
        return Err(EstateError::TooManyRows {
            actual: rows.len(),
            max: MAX_ESTATE_ROWS,
        });
    }
    let mut record_bytes = 0usize;
    for stored in rows {
        record_bytes = record_bytes
            .checked_add(stored.account.len())
            .and_then(|bytes| bytes.checked_add(stored.region.len()))
            .and_then(|bytes| bytes.checked_add(stored.kind.len()))
            .and_then(|bytes| bytes.checked_add(stored.id.len()))
            .filter(|&bytes| bytes <= MAX_ESTATE_INPUT_BYTES)
            .ok_or(EstateError::InputBytesExceeded {
                max: MAX_ESTATE_INPUT_BYTES,
            })?;
        if stored.record.len() > MAX_RECORD_BYTES {
            return Err(EstateError::RecordTooLarge {
                actual: stored.record.len(),
                max: MAX_RECORD_BYTES,
            });
        }
        record_bytes = record_bytes
            .checked_add(stored.record.len())
            .filter(|&bytes| bytes <= MAX_ESTATE_INPUT_BYTES)
            .ok_or(EstateError::InputBytesExceeded {
                max: MAX_ESTATE_INPUT_BYTES,
            })?;
    }
    Ok(())
}

fn classify_row(
    stored: Stored<'_>,
    catalog: Catalog<'_>,
    evidence: &Evidence,
) -> (EstateDecision, bool) {
    match inventory_deployment::classify(stored, catalog, evidence) {
        Ok(Deployment::Deployed) => (EstateDecision::Deployed, true),
        Ok(Deployment::Excluded) => (EstateDecision::Excluded, true),
        Ok(Deployment::Unclassified) => (EstateDecision::Unknown, true),
        Err(_) => (EstateDecision::Unreadable, false),
    }
}
