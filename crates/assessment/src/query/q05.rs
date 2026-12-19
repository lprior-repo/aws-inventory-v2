mod decision;

use crate::{
    evidence::{e02::FieldCoverageAssessment, e04::Finding},
    history::h01::FieldChange,
    ownership::u02::OwnerId,
};
use inventory_core::inventory::{Relation, ResourceKey};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};
use tokio_util::sync::CancellationToken;

pub const MAX_RESOURCES: usize = 16_384;
pub const MAX_RELATION_ROWS: usize = 65_536;
pub const MAX_EVIDENCE_ID_BYTES: usize = 256;

fn valid_period_syntax(bytes: &[u8]) -> bool {
    let [y0, y1, y2, y3, dash, month_tens, month_ones] = bytes else {
        return false;
    };
    *dash == b'-'
        && y0.is_ascii_digit()
        && y1.is_ascii_digit()
        && y2.is_ascii_digit()
        && y3.is_ascii_digit()
        && month_tens.is_ascii_digit()
        && month_ones.is_ascii_digit()
        && decision::valid_period_core(
            *y0 != b'0' || *y1 != b'0' || *y2 != b'0' || *y3 != b'0',
            *month_tens,
            *month_ones,
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeriodId<'a> {
    raw: &'a str,
    bytes: &'a [u8; 7],
}

impl<'a> PeriodId<'a> {
    pub fn parse(value: &'a str) -> Result<Self, JoinError> {
        if !valid_period_syntax(value.as_bytes()) {
            return Err(JoinError::InvalidPeriod);
        }
        let Ok(bytes) = <&[u8; 7]>::try_from(value.as_bytes()) else {
            return Err(JoinError::InvalidPeriod);
        };
        Ok(Self { raw: value, bytes })
    }

    pub const fn as_str(self) -> &'a str {
        self.raw
    }

    pub const fn bytes(self) -> &'a [u8; 7] {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceProvenance<'a> {
    source: &'a str,
    evidence_id: &'a str,
}

impl<'a> SourceProvenance<'a> {
    pub fn new(source: &'a str, evidence_id: &'a str) -> Result<Self, JoinError> {
        if !visible_identifier(source) || !visible_identifier(evidence_id) {
            return Err(JoinError::InvalidProvenance);
        }
        Ok(Self {
            source,
            evidence_id,
        })
    }

    pub const fn source(self) -> &'a str {
        self.source
    }
    pub const fn evidence_id(self) -> &'a str {
        self.evidence_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceRow<'a> {
    pub key: &'a ResourceKey,
    pub provenance: SourceProvenance<'a>,
}

impl<'a> ResourceRow<'a> {
    pub const fn new(key: &'a ResourceKey, provenance: SourceProvenance<'a>) -> Self {
        Self { key, provenance }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerDisposition<'a> {
    Owned(&'a OwnerId),
    Unowned,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipRow<'a> {
    pub resource: &'a ResourceKey,
    pub period: PeriodId<'a>,
    pub disposition: OwnerDisposition<'a>,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelationshipRow<'a> {
    pub from: &'a ResourceKey,
    pub to: &'a ResourceKey,
    pub relation: &'a Relation,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostRow<'a> {
    pub resource: &'a ResourceKey,
    pub period: PeriodId<'a>,
    pub amount: crate::prices::p01::Money,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeRow<'a> {
    pub change: &'a FieldChange,
    pub period: PeriodId<'a>,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindingRow<'a> {
    pub finding: &'a Finding<'a>,
    pub period: PeriodId<'a>,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverageRow<'a> {
    pub coverage: &'a FieldCoverageAssessment<'a>,
    pub period: PeriodId<'a>,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct AnalyticalInputs<'a> {
    pub ownership: &'a [OwnershipRow<'a>],
    pub relationships: &'a [RelationshipRow<'a>],
    pub costs: &'a [CostRow<'a>],
    pub changes: &'a [ChangeRow<'a>],
    pub findings: &'a [FindingRow<'a>],
    pub coverage: &'a [CoverageRow<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourcePeriodRow<'a> {
    pub resource: &'a ResourceKey,
    pub period: PeriodId<'a>,
    pub ownership: Option<&'a OwnershipRow<'a>>,
    pub cost: Option<&'a CostRow<'a>>,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnmatchedSpend<'a> {
    pub resource: &'a ResourceKey,
    pub period: PeriodId<'a>,
    pub amount: crate::prices::p01::Money,
    pub provenance: SourceProvenance<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyticalResult<'a> {
    pub period: PeriodId<'a>,
    pub resources: Vec<ResourcePeriodRow<'a>>,
    pub unmatched_ownership: Vec<&'a OwnershipRow<'a>>,
    pub unmatched_spend: Vec<UnmatchedSpend<'a>>,
    pub relationships: &'a [RelationshipRow<'a>],
    pub changes: Vec<&'a ChangeRow<'a>>,
    pub findings: Vec<&'a FindingRow<'a>>,
    pub coverage: Vec<&'a CoverageRow<'a>>,
    pub selected_ownership_count: usize,
    pub matched_ownership_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinError {
    InvalidPeriod,
    InvalidProvenance,
    ResourceLimit,
    RelationLimit,
    Cancelled,
    DuplicateResource,
    OwnerCardinality,
    CostCardinality,
    Allocation,
}

impl fmt::Display for JoinError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPeriod => formatter.write_str("period must be canonical YYYY-MM"),
            Self::InvalidProvenance => formatter.write_str("invalid analytical source provenance"),
            Self::ResourceLimit => formatter.write_str("resource relation exceeds its row limit"),
            Self::RelationLimit => formatter.write_str("analytical relation exceeds its row limit"),
            Self::Cancelled => formatter.write_str("analytical relation query was cancelled"),
            Self::DuplicateResource => formatter.write_str("duplicate full resource key"),
            Self::OwnerCardinality => {
                formatter.write_str("more than one ownership row for a resource and period")
            }
            Self::CostCardinality => {
                formatter.write_str("more than one cost row for a resource and period")
            }
            Self::Allocation => formatter.write_str("analytical relation allocation failed"),
        }
    }
}

impl Error for JoinError {}

pub fn query_analytical_rows<'a>(
    resources: &'a [ResourceRow<'a>],
    inputs: AnalyticalInputs<'a>,
    period: PeriodId<'a>,
    cancel: &CancellationToken,
) -> Result<AnalyticalResult<'a>, JoinError> {
    if cancel.is_cancelled() {
        return Err(JoinError::Cancelled);
    }
    validate_input_sizes(resources.len(), inputs)?;
    let (mut rows, positions) = build_resources(resources, period, cancel)?;
    let (unmatched_ownership, selected_ownership_count, matched_ownership_count) =
        join_owners(&mut rows, &positions, inputs.ownership, period, cancel)?;
    let unmatched_spend = join_costs(&mut rows, &positions, inputs.costs, period, cancel)?;
    let result = AnalyticalResult {
        period,
        resources: rows,
        unmatched_ownership,
        unmatched_spend,
        relationships: inputs.relationships,
        changes: selected_rows(inputs.changes, period, cancel)?,
        findings: selected_rows(inputs.findings, period, cancel)?,
        coverage: selected_rows(inputs.coverage, period, cancel)?,
        selected_ownership_count,
        matched_ownership_count,
    };
    if cancel.is_cancelled() {
        return Err(JoinError::Cancelled);
    }
    Ok(result)
}

fn build_resources<'a>(
    resources: &'a [ResourceRow<'a>],
    period: PeriodId<'a>,
    cancel: &CancellationToken,
) -> Result<(Vec<ResourcePeriodRow<'a>>, BTreeMap<&'a ResourceKey, usize>), JoinError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(resources.len())
        .map_err(|_| JoinError::Allocation)?;
    let mut positions = BTreeMap::new();
    for (index, resource) in resources.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        if positions.insert(resource.key, index).is_some() {
            return Err(JoinError::DuplicateResource);
        }
        rows.push(ResourcePeriodRow {
            resource: resource.key,
            period,
            ownership: None,
            cost: None,
            provenance: resource.provenance,
        });
    }
    Ok((rows, positions))
}

fn join_owners<'a>(
    rows: &mut [ResourcePeriodRow<'a>],
    positions: &BTreeMap<&'a ResourceKey, usize>,
    owners: &'a [OwnershipRow<'a>],
    period: PeriodId<'a>,
    cancel: &CancellationToken,
) -> Result<(Vec<&'a OwnershipRow<'a>>, usize, usize), JoinError> {
    let mut selected = 0usize;
    for owner in owners {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        if decision::period_selected(owner.period.bytes(), period.bytes()) {
            selected = selected.checked_add(1).ok_or(JoinError::RelationLimit)?;
        }
    }
    let mut unmatched = Vec::new();
    if selected > 0 {
        unmatched
            .try_reserve_exact(selected)
            .map_err(|_| JoinError::Allocation)?;
    }
    let mut seen = BTreeSet::new();
    let mut matched = 0usize;
    for owner in owners {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        if !decision::period_selected(owner.period.bytes(), period.bytes()) {
            continue;
        }
        let duplicate = !seen.insert(owner.resource);
        match decision::owner_route(positions.contains_key(owner.resource), duplicate) {
            decision::OwnerRoute::Attach => {
                let index = positions
                    .get(owner.resource)
                    .copied()
                    .ok_or(JoinError::DuplicateResource)?;
                let row = rows.get_mut(index).ok_or(JoinError::DuplicateResource)?;
                row.ownership = Some(owner);
                matched = matched.checked_add(1).ok_or(JoinError::RelationLimit)?;
            }
            decision::OwnerRoute::Unmatched => unmatched.push(owner),
            decision::OwnerRoute::Duplicate => return Err(JoinError::OwnerCardinality),
        }
    }
    Ok((unmatched, selected, matched))
}

fn join_costs<'a>(
    rows: &mut [ResourcePeriodRow<'a>],
    positions: &BTreeMap<&'a ResourceKey, usize>,
    costs: &'a [CostRow<'a>],
    period: PeriodId<'a>,
    cancel: &CancellationToken,
) -> Result<Vec<UnmatchedSpend<'a>>, JoinError> {
    let mut unmatched_count = 0usize;
    for cost in costs {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        let selected_period = decision::period_selected(cost.period.bytes(), period.bytes());
        if decision::cost_route(
            positions.contains_key(cost.resource),
            selected_period,
            false,
        ) == decision::CostRoute::Unmatched
        {
            unmatched_count = unmatched_count
                .checked_add(1)
                .ok_or(JoinError::RelationLimit)?;
        }
    }
    let mut unmatched = Vec::new();
    if unmatched_count > 0 {
        unmatched
            .try_reserve_exact(unmatched_count)
            .map_err(|_| JoinError::Allocation)?;
    }
    let mut seen = BTreeSet::new();
    for cost in costs {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        let selected_period = decision::period_selected(cost.period.bytes(), period.bytes());
        let resource_exists = positions.contains_key(cost.resource);
        let duplicate = selected_period && resource_exists && !seen.insert(cost.resource);
        match decision::cost_route(resource_exists, selected_period, duplicate) {
            decision::CostRoute::Ignore => {}
            decision::CostRoute::Unmatched => unmatched.push(UnmatchedSpend {
                resource: cost.resource,
                period: cost.period,
                amount: cost.amount,
                provenance: cost.provenance,
            }),
            decision::CostRoute::Attach => {
                let index = positions
                    .get(cost.resource)
                    .copied()
                    .ok_or(JoinError::DuplicateResource)?;
                rows.get_mut(index)
                    .ok_or(JoinError::DuplicateResource)?
                    .cost = Some(cost);
            }
            decision::CostRoute::Duplicate => return Err(JoinError::CostCardinality),
        }
    }
    Ok(unmatched)
}

fn validate_input_sizes(resources: usize, inputs: AnalyticalInputs<'_>) -> Result<(), JoinError> {
    if resources > MAX_RESOURCES {
        return Err(JoinError::ResourceLimit);
    }
    if [
        inputs.ownership.len(),
        inputs.relationships.len(),
        inputs.costs.len(),
        inputs.changes.len(),
        inputs.findings.len(),
        inputs.coverage.len(),
    ]
    .into_iter()
    .any(|count| count > MAX_RELATION_ROWS)
    {
        return Err(JoinError::RelationLimit);
    }
    Ok(())
}

fn selected_rows<'a, T: PeriodRow<'a>>(
    source: &'a [T],
    period: PeriodId<'a>,
    cancel: &CancellationToken,
) -> Result<Vec<&'a T>, JoinError> {
    let mut count = 0usize;
    for row in source {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        if decision::period_selected(row.period().bytes(), period.bytes()) {
            count = count.checked_add(1).ok_or(JoinError::RelationLimit)?;
        }
    }
    let mut selected = Vec::new();
    if count > 0 {
        selected
            .try_reserve_exact(count)
            .map_err(|_| JoinError::Allocation)?;
    }
    for row in source {
        if cancel.is_cancelled() {
            return Err(JoinError::Cancelled);
        }
        if decision::period_selected(row.period().bytes(), period.bytes()) {
            selected.push(row);
        }
    }
    Ok(selected)
}

trait PeriodRow<'a> {
    fn period(&self) -> PeriodId<'a>;
}

impl<'a> PeriodRow<'a> for ChangeRow<'a> {
    fn period(&self) -> PeriodId<'a> {
        self.period
    }
}
impl<'a> PeriodRow<'a> for FindingRow<'a> {
    fn period(&self) -> PeriodId<'a> {
        self.period
    }
}
impl<'a> PeriodRow<'a> for CoverageRow<'a> {
    fn period(&self) -> PeriodId<'a> {
        self.period
    }
}

fn visible_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_EVIDENCE_ID_BYTES
        && value.bytes().all(|byte| !byte.is_ascii_control())
}

#[cfg(test)]
#[path = "q05/tests.rs"]
mod tests;
