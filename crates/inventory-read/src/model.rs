use crate::error::StoreError;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage};
use inventory_core::record::ContentHash;

pub const MAX_PAGE_LIMIT: usize = 1000;

pub fn is_postgres_url(target: &str) -> bool {
    target.split_once("://").is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("postgres") || scheme.eq_ignore_ascii_case("postgresql")
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResourceFilter {
    pub account: Option<String>,
    pub region: Option<String>,
    pub kind: Option<String>,
    pub text: Option<String>,
    pub tag: Option<TagFilter>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagFilter {
    pub key: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceTag {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredTagObservation {
    pub coverage: TagCoverage,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
    pub sweep_id: String,
    pub scope_key: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredResource {
    pub key: ResourceKey,
    pub name: Option<String>,
    pub content_hash: ContentHash,
    pub record: inventory_core::record::Record,
    /// Epoch milliseconds when this inventory resource was first observed.
    pub first_seen_ms: i64,
    /// Epoch milliseconds when its persisted content last changed.
    pub last_changed_ms: i64,
    pub tags: Vec<ResourceTag>,
    pub tags_truncated: bool,
    pub tag_observation: Option<StoredTagObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRow {
    pub key: ResourceKey,
    pub name: Option<String>,
    pub content_hash: ContentHash,
    pub record_bytes: usize,
    /// Epoch milliseconds when this inventory resource was first observed.
    pub first_seen_ms: i64,
    /// Epoch milliseconds when its persisted content last changed.
    pub last_changed_ms: i64,
    pub tags: Vec<ResourceTag>,
    pub tags_truncated: bool,
    pub tag_observation: Option<StoredTagObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCursor {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRequest {
    pub limit: usize,
    pub after: Option<PageCursor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourcePage {
    pub resources: Vec<StoredResource>,
    pub next: Option<PageCursor>,
    pub total_matching: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRowPage {
    pub rows: Vec<ResourceRow>,
    pub next: Option<PageCursor>,
    pub total_matching: u64,
    pub truncated: bool,
}

/// A bounded keyset slice without a matching-set count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRowSlice {
    pub rows: Vec<ResourceRow>,
    pub next: Option<PageCursor>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatabaseCounts {
    pub accounts: u64,
    pub regions: u64,
    pub services: u64,
    pub resources: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeCursor {
    pub edge: GraphEdge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgePageRequest {
    pub limit: usize,
    pub after: Option<EdgeCursor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgePage {
    pub edges: Vec<GraphEdge>,
    pub next: Option<EdgeCursor>,
    pub total_matching: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LodSummary {
    pub resources: u64,
    pub edges: u64,
    pub connected_resources: u64,
    pub isolated_resources: u64,
}

/// Reviewed operator hints. Never include free-form provider messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeIssue {
    ServiceError,
    NotFound,
    Throttled,
    Timeout,
    AccessDenied,
    NoEndpoint,
    Dns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeFailureReason {
    ConfirmedDisabled,
    Denied,
    Prerequisite,
    Absent,
    Throttled,
    Timeout,
    Transport,
    Decode,
    InputShape,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ScopeProviderCode {
    #[serde(rename = "OptInRequired")]
    OptInRequired,
    #[serde(rename = "OptInRequiredException")]
    OptInRequiredException,
    #[serde(rename = "AWSServiceNotEnabledException")]
    AwsServiceNotEnabledException,
    #[serde(rename = "ServiceNotEnabledException")]
    ServiceNotEnabledException,
    #[serde(rename = "SubscriptionRequiredException")]
    SubscriptionRequiredException,
    #[serde(rename = "AccessDenied")]
    AccessDenied,
    #[serde(rename = "AccessDeniedException")]
    AccessDeniedException,
    #[serde(rename = "Unauthorized")]
    Unauthorized,
    #[serde(rename = "UnauthorizedException")]
    UnauthorizedException,
    #[serde(rename = "UnauthorizedOperation")]
    UnauthorizedOperation,
    #[serde(rename = "UnrecognizedClient")]
    UnrecognizedClient,
    #[serde(rename = "UnrecognizedClientException")]
    UnrecognizedClientException,
    #[serde(rename = "InvalidClientTokenId")]
    InvalidClientTokenId,
    #[serde(rename = "ValidationException")]
    ValidationException,
    #[serde(rename = "InvalidParameter")]
    InvalidParameter,
    #[serde(rename = "InvalidParameterException")]
    InvalidParameterException,
    #[serde(rename = "InvalidParameterValue")]
    InvalidParameterValue,
    #[serde(rename = "MalformedQueryString")]
    MalformedQueryString,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ScopeFreshness {
    pub account: String,
    pub region: String,
    pub service: String,
    pub operation: String,
    pub has_parent: bool,
    pub sweep_id: String,
    #[serde(serialize_with = "serialize_outcome")]
    pub outcome: inventory_core::inventory::ScopeOutcome,
    /// Local display only. Keep the exported history format stable.
    #[serde(skip)]
    pub issue: Option<ScopeIssue>,
    pub failure_reason: Option<ScopeFailureReason>,
    pub provider_code: Option<ScopeProviderCode>,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
    pub age_ms: u64,
    pub complete_age_ms: Option<u64>,
}

fn serialize_outcome<S: serde::Serializer>(
    outcome: &inventory_core::inventory::ScopeOutcome,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(outcome.as_str())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct ScopeOutcomeCounts {
    pub complete: u64,
    pub partial: u64,
    pub inaccessible: u64,
    pub unsupported: u64,
    pub failed: u64,
    pub unobserved: u64,
}

/// Which latest scope outcomes a freshness query lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScopeOutcomeSelection {
    #[default]
    All,
    /// A collection attempt failed or completed only partially.
    FailedOrPartial,
    /// Unobserved because the service has no reviewed regional endpoint.
    Excluded,
    /// Unobserved after a direct or cached DNS lookup failure.
    DnsFailure,
    Only(inventory_core::inventory::ScopeOutcome),
}

/// Filters applied to every stored scope before the freshness page is cut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScopeFreshnessQuery {
    pub outcomes: ScopeOutcomeSelection,
    /// Case-insensitive substring of `account/region service:operation sweep`;
    /// blank matches every scope.
    pub search: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ScopeFreshnessReport {
    pub now_ms: i64,
    pub scopes: Vec<ScopeFreshness>,
    pub total_scopes: u64,
    /// Scopes matching the query; `scopes` holds at most the page limit of them.
    pub matching_scopes: u64,
    pub counts: ScopeOutcomeCounts,
}

/// Persisted work that still needs to settle, including work seeded before a
/// sweep manifest exists. A leased scope can still need to be reclaimed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PendingScopeCounts {
    pub queued: u64,
    pub leased: u64,
}

/// Active work and stored observations from the same database snapshot.
/// A scope can appear in both sections; these counts are not additive.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ScopeCoverageReport {
    pub observation_history: ScopeFreshnessReport,
    pub pending_work: PendingScopeCounts,
}

pub fn stored_hash(expected: &[u8]) -> Result<[u8; 32], StoreError> {
    expected.try_into().map_err(|_| StoreError::StoredRow)
}

pub fn resource_key([account, region, kind, id]: [&str; 4]) -> Result<ResourceKey, StoreError> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub fn validate_page_limit(limit: usize) -> Result<(), StoreError> {
    if limit == 0 || limit > MAX_PAGE_LIMIT {
        return Err(StoreError::PageLimit);
    }
    Ok(())
}

pub fn cursor_of(resource: &StoredResource) -> PageCursor {
    resource_cursor(&resource.key)
}

pub fn cursor_of_row(row: &ResourceRow) -> PageCursor {
    resource_cursor(&row.key)
}

fn resource_cursor(key: &ResourceKey) -> PageCursor {
    PageCursor {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
    }
}

pub fn edge_cursor(edge: &GraphEdge) -> EdgeCursor {
    EdgeCursor { edge: edge.clone() }
}

pub fn next_resource_cursor(resources: &[StoredResource], has_more: bool) -> Option<PageCursor> {
    resources.last().filter(|_| has_more).map(cursor_of)
}

pub fn next_row_cursor(rows: &[ResourceRow], has_more: bool) -> Option<PageCursor> {
    rows.last().filter(|_| has_more).map(cursor_of_row)
}

pub fn next_edge_cursor(edges: &[GraphEdge], has_more: bool) -> Option<EdgeCursor> {
    edges.last().filter(|_| has_more).map(edge_cursor)
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct GraphNode {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
}

impl GraphNode {
    pub fn resource_key(&self) -> Result<ResourceKey, StoreError> {
        resource_key([&self.account, &self.region, &self.kind, &self.id])
    }
}

impl From<&ResourceKey> for GraphNode {
    fn from(key: &ResourceKey) -> Self {
        Self {
            account: key.account.as_str().to_owned(),
            region: key.region.as_str().to_owned(),
            kind: key.kind.as_str().to_owned(),
            id: key.id.as_str().to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphEdge {
    pub from: GraphNode,
    pub to: GraphNode,
    pub relation: String,
    pub provenance: String,
}

/// Maximum endpoints read together by a topology search.
pub const FRONTIER_BATCH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeDirection {
    Incoming,
    Outgoing,
}
