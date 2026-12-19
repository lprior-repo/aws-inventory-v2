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
    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn outcome(&self) -> ScopeOutcome {
        self.outcome
    }
    pub fn status(&self) -> OrganizationHealthStatus {
        self.status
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
    pub fn scope_index(&self) -> usize {
        self.scope_index
    }
    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn operation(&self) -> OrganizationHealthOperation {
        self.operation
    }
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
    pub fn account(&self) -> &AccountId {
        &self.account
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub fn change(&self) -> &ScheduledChange {
        &self.change
    }
    pub fn entities(&self) -> &[ResourceKey] {
        &self.entities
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
    pub fn scope_index(&self) -> usize {
        self.scope_index
    }
    pub fn query_index(&self) -> usize {
        self.query_index
    }
    pub fn operation(&self) -> OrganizationHealthOperation {
        self.operation
    }
    pub fn page_index(&self) -> usize {
        self.page_index
    }
    pub fn response_bytes(&self) -> usize {
        self.response_bytes
    }
    pub fn status(&self) -> PageQueryStatus {
        self.status
    }
    pub fn provenance(&self) -> &SourceProvenance {
        &self.provenance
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
    pub fn scopes(&self) -> &[OrganizationHealthScope] {
        &self.scopes
    }
    pub fn events(&self) -> &[OrganizationScheduledEvent] {
        &self.events
    }
    pub fn pages(&self) -> &[OrganizationHealthPage] {
        &self.pages
    }
    pub fn stop(&self) -> Option<StopReason> {
        self.stop
    }
    pub fn calls_made(&self) -> usize {
        self.calls_made
    }
    pub fn response_bytes(&self) -> usize {
        self.response_bytes
    }
    pub fn cost_spent_micros(&self) -> u64 {
        self.cost_spent_micros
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
