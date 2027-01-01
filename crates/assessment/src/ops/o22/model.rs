use crate::evidence::e03::{PageQueryStatus, SourceProvenance, StopReason};
use crate::ops::health_change::{HealthEventRecord, ScheduledChange};
use inventory_core::inventory::{AccountId, Region, ResourceKey, ScopeOutcome};
use thiserror::Error;

use super::decision::OrganizationHealthStatus;
use super::{ENTITIES_OPERATION, ENTITIES_RULE_ID, EVENTS_OPERATION, EVENTS_RULE_ID};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrganizationHealthScope {
    pub(super) account: AccountId,
    pub(super) region: Region,
    pub(super) outcome: ScopeOutcome,
    pub(super) status: OrganizationHealthStatus,
}

impl OrganizationHealthScope {
    read_fields! {
        borrow account: &AccountId;
        borrow region: &Region;
        value outcome: ScopeOutcome;
        value status: OrganizationHealthStatus;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OrganizationHealthQuery {
    pub(super) scope_index: usize,
    pub(super) account: AccountId,
    pub(super) region: Region,
    pub(super) operation: OrganizationHealthOperation,
    pub(super) event_arn: Option<String>,
}

impl OrganizationHealthQuery {
    read_fields! {
        value scope_index: usize;
        borrow account: &AccountId;
        borrow region: &Region;
        value operation: OrganizationHealthOperation;
    }
    #[must_use]
    pub fn event_arn(&self) -> Option<&str> {
        self.event_arn.as_deref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrganizationHealthOperation {
    Events,
    AffectedEntities,
}

impl OrganizationHealthOperation {
    #[must_use]
    pub fn service_operation(self) -> &'static str {
        match self {
            Self::Events => EVENTS_OPERATION,
            Self::AffectedEntities => ENTITIES_OPERATION,
        }
    }

    pub(super) fn rule_id(self) -> &'static str {
        match self {
            Self::Events => EVENTS_RULE_ID,
            Self::AffectedEntities => ENTITIES_RULE_ID,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OrganizationHealthValue {
    Event(HealthEventRecord),
    Entity(ResourceKey),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrganizationScheduledEvent {
    pub(super) account: AccountId,
    pub(super) region: Region,
    pub(super) change: ScheduledChange,
    pub(super) entities: Vec<ResourceKey>,
}

impl OrganizationScheduledEvent {
    read_fields! {
        borrow account: &AccountId;
        borrow region: &Region;
        borrow change: &ScheduledChange;
        borrow entities: &[ResourceKey];
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrganizationHealthPage {
    pub(super) scope_index: usize,
    pub(super) query_index: usize,
    pub(super) operation: OrganizationHealthOperation,
    pub(super) page_index: usize,
    pub(super) response_bytes: usize,
    pub(super) status: PageQueryStatus,
    pub(super) provenance: SourceProvenance,
}

impl OrganizationHealthPage {
    read_fields! {
        value scope_index: usize;
        value query_index: usize;
        value operation: OrganizationHealthOperation;
        value page_index: usize;
        value response_bytes: usize;
        value status: PageQueryStatus;
        borrow provenance: &SourceProvenance;
    }
}

#[derive(Debug)]
pub struct OrganizationHealthResult {
    pub(super) scopes: Vec<OrganizationHealthScope>,
    pub(super) events: Vec<OrganizationScheduledEvent>,
    pub(super) pages: Vec<OrganizationHealthPage>,
    pub(super) stop: Option<StopReason>,
    pub(super) calls_made: usize,
    pub(super) response_bytes: usize,
    pub(super) cost_spent_micros: u64,
}

impl OrganizationHealthResult {
    read_fields! {
        borrow scopes: &[OrganizationHealthScope];
        borrow events: &[OrganizationScheduledEvent];
        borrow pages: &[OrganizationHealthPage];
        value stop: Option<StopReason>;
        value calls_made: usize;
        value response_bytes: usize;
        value cost_spent_micros: u64;
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum OrganizationHealthError {
    #[error("organization Health scope expansion exceeds the snapshot bound")]
    ScopeLimit,
    #[error("organization Health read set exceeds the enrichment query bound")]
    QueryLimit,
    #[error("organization Health allocation failed")]
    Allocation,
    #[error("organization Health event batch is invalid")]
    InvalidEventBatch,
    #[error("organization Health budget exceeds enrichment limits")]
    InvalidBudget,
    #[error("organization Health retained event limit exceeded")]
    EventLimit,
    #[error("organization Health response contains an unexpected value type")]
    InvalidResponse,
    #[error("organization Health operation scope evidence is inconsistent")]
    InvalidScopeEvidence,
}

map_failure!(std::collections::TryReserveError => OrganizationHealthError::Allocation);
