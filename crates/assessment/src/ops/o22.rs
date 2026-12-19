mod decision;
mod flow;
mod model;
mod scope;

pub use decision::{
    ListingDecision, OrganizationHealthStatus, OrganizationHealthUnknownReason, ScopeClass,
};
pub use flow::{
    fetch_organization_health, organization_health_scopes, organization_scope_count_admitted,
};
pub use model::{
    OrganizationHealthError, OrganizationHealthOperation, OrganizationHealthPage,
    OrganizationHealthQuery, OrganizationHealthResult, OrganizationHealthScope,
    OrganizationHealthValue, OrganizationScheduledEvent,
};

pub const EVENTS_OPERATION: &str = "DescribeEventsForOrganization";
pub const ENTITIES_OPERATION: &str = "DescribeAffectedEntitiesForOrganization";
pub const HEALTH_SERVICE: &str = "health";
pub const HEALTH_SOURCE_ID: &str = "aws-health";
pub const EVENTS_RULE_ID: &str = "organization-health-scheduled-events";
pub const ENTITIES_RULE_ID: &str = "organization-health-affected-entities";
pub const MAX_ORGANIZATION_HEALTH_PAGE_COST_MICROS: u64 = 0;
pub const MAX_ORGANIZATION_HEALTH_SCOPES: usize = crate::evidence::e03::MAX_NEEDS;
pub const MAX_ORGANIZATION_HEALTH_EVENTS: usize =
    crate::ops::health_change::MAX_HEALTH_BATCH_RECORDS;
pub const MAX_ORGANIZATION_HEALTH_ENTITIES: usize =
    crate::ops::health_change::MAX_HEALTH_BATCH_TARGETS;
pub const MAX_ORGANIZATION_HEALTH_PAGES: usize = 64;
