use inventory_core::inventory::{AccountId, Region};

use super::{
    CapacityCoverageState, CapacityInventory, CapacityMeasure, CapacityRelationshipTotal,
    CapacityResource, CapacityTotalState, CapacityUnit, MAX_CAPACITY_SCOPE_ROWS,
    UnresolvedCapacity,
};

pub const MAX_CAPACITY_REPORT_ROWS: usize = MAX_CAPACITY_SCOPE_ROWS * 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityReportState {
    Complete,
    Partial,
    Overflow,
    Unsupported,
    Unobserved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapacityReportRow<'a> {
    account: &'a AccountId,
    region: &'a Region,
    unit: CapacityUnit,
    measure: CapacityMeasure,
    state: CapacityReportState,
    observed: Option<u64>,
    known_resources: usize,
    scope: CapacityCoverageState,
    resource_count: usize,
    unresolved_count: usize,
}

impl<'a> CapacityReportRow<'a> {
    pub fn account(&self) -> &'a AccountId {
        self.account
    }

    pub fn region(&self) -> &'a Region {
        self.region
    }

    pub const fn unit(&self) -> CapacityUnit {
        self.unit
    }

    pub const fn measure(&self) -> CapacityMeasure {
        self.measure
    }

    pub const fn semantics(&self) -> &'static str {
        self.unit.semantics()
    }

    pub const fn state(&self) -> CapacityReportState {
        self.state
    }

    pub const fn observed(&self) -> Option<u64> {
        self.observed
    }

    pub const fn known_resources(&self) -> usize {
        self.known_resources
    }

    pub const fn scope(&self) -> CapacityCoverageState {
        self.scope
    }

    pub const fn resource_count(&self) -> usize {
        self.resource_count
    }

    pub const fn unresolved_count(&self) -> usize {
        self.unresolved_count
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapacityInventoryReport<'a> {
    rows: Vec<CapacityReportRow<'a>>,
    resources: &'a [CapacityResource],
    relationships: &'a [CapacityRelationshipTotal],
    unresolved: &'a [UnresolvedCapacity],
    capacity_complete: bool,
    relationships_complete: bool,
    complete: bool,
}

impl<'a> CapacityInventoryReport<'a> {
    pub fn rows(&self) -> &[CapacityReportRow<'a>] {
        &self.rows
    }

    pub fn resources(&self) -> &'a [CapacityResource] {
        self.resources
    }

    pub fn relationships(&self) -> &'a [CapacityRelationshipTotal] {
        self.relationships
    }

    pub fn unresolved(&self) -> &'a [UnresolvedCapacity] {
        self.unresolved
    }

    pub const fn is_complete(&self) -> bool {
        self.complete
    }

    pub const fn is_capacity_complete(&self) -> bool {
        self.capacity_complete
    }

    pub const fn are_relationships_complete(&self) -> bool {
        self.relationships_complete
    }

    pub fn has_unsupported_scope(&self) -> bool {
        self.rows
            .iter()
            .any(|row| row.scope == CapacityCoverageState::Unsupported)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CapacityReportError {
    #[error("capacity report row bound exceeded")]
    InputLimitExceeded,
    #[error("capacity report allocation failed")]
    Allocation,
    #[error("capacity report scoped count exceeded its bounded input")]
    CountOverflow,
}

pub fn render_capacity_inventory_report(
    inventory: &CapacityInventory,
) -> Result<CapacityInventoryReport<'_>, CapacityReportError> {
    if inventory.totals().len() > MAX_CAPACITY_REPORT_ROWS {
        return Err(CapacityReportError::InputLimitExceeded);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(inventory.totals().len())
        .map_err(|_| CapacityReportError::Allocation)?;
    for total in inventory.totals() {
        let scope = scope_state(inventory, total.account(), total.region(), total.unit());
        rows.push(CapacityReportRow {
            account: total.account(),
            region: total.region(),
            unit: total.unit(),
            measure: total.measure(),
            state: report_state(total.state()),
            observed: total.observed(),
            known_resources: total.known_resources(),
            scope,
            resource_count: 0,
            unresolved_count: 0,
        });
    }
    for resource in inventory.resources() {
        increment_scope_count(
            &mut rows,
            &resource.key().account,
            &resource.key().region,
            Some(resource.unit()),
            true,
        )?;
    }
    for unknown in inventory.unresolved() {
        increment_scope_count(
            &mut rows,
            &unknown.resource().account,
            &unknown.resource().region,
            unknown.unit(),
            false,
        )?;
    }
    Ok(CapacityInventoryReport {
        rows,
        resources: inventory.resources(),
        relationships: inventory.relationships(),
        unresolved: inventory.unresolved(),
        capacity_complete: inventory.is_capacity_complete(),
        relationships_complete: inventory.are_relationships_complete(),
        complete: inventory.is_complete(),
    })
}

fn scope_state(
    inventory: &CapacityInventory,
    account: &AccountId,
    region: &Region,
    unit: CapacityUnit,
) -> CapacityCoverageState {
    let sought = (account, region, unit);
    inventory
        .coverage()
        .binary_search_by(|coverage| {
            (coverage.account(), coverage.region(), coverage.unit()).cmp(&sought)
        })
        .ok()
        .and_then(|index| inventory.coverage().get(index))
        .map_or(CapacityCoverageState::Unobserved, |row| row.state())
}

fn increment_scope_count(
    rows: &mut [CapacityReportRow<'_>],
    account: &AccountId,
    region: &Region,
    unit: Option<CapacityUnit>,
    resources: bool,
) -> Result<(), CapacityReportError> {
    let Some(unit) = unit else {
        let sought = (account, region);
        let start = rows.partition_point(|row| (row.account, row.region) < sought);
        for row in rows
            .iter_mut()
            .skip(start)
            .take_while(|row| row.account == account && row.region == region)
        {
            add_scope_count(row, resources)?;
        }
        return Ok(());
    };
    let sought = (account, region, unit);
    let start = rows.partition_point(|row| (row.account, row.region, row.unit) < sought);
    for row in rows
        .iter_mut()
        .skip(start)
        .take_while(|row| (row.account, row.region, row.unit) == sought)
    {
        add_scope_count(row, resources)?;
    }
    Ok(())
}

fn add_scope_count(
    row: &mut CapacityReportRow<'_>,
    resources: bool,
) -> Result<(), CapacityReportError> {
    let count = if resources {
        &mut row.resource_count
    } else {
        &mut row.unresolved_count
    };
    *count = count
        .checked_add(1)
        .ok_or(CapacityReportError::CountOverflow)?;
    Ok(())
}

fn report_state(state: CapacityTotalState) -> CapacityReportState {
    match state {
        CapacityTotalState::Complete => CapacityReportState::Complete,
        CapacityTotalState::Partial => CapacityReportState::Partial,
        CapacityTotalState::Overflow => CapacityReportState::Overflow,
        CapacityTotalState::Unsupported => CapacityReportState::Unsupported,
        CapacityTotalState::Unobserved => CapacityReportState::Unobserved,
    }
}
