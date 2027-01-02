use std::collections::BTreeMap;

use inventory_core::inventory::{ScopeOutcome, TagCoverage, TagObservation};
use serde_json::Value;

use super::{CloudKeyError, CloudProvider, CloudResourceKey};
use inventory_core::inventory::{MAX_RESOURCE_TAGS, MAX_TAG_KEY_CHARS, MAX_TAG_VALUE_CHARS};

#[path = "m04/category.rs"]
pub mod category;
pub use category::ResourceCategory;
#[path = "m04/decision.rs"]
mod decision;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CloudScope {
    pub provider: CloudProvider,
    pub scope: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTag {
    pub provider: CloudProvider,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeField {
    pub provider: CloudProvider,
    pub key: String,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeTagSource {
    Aws(inventory_core::inventory::TagSource),
    AzureResourceGraph,
    GcpCloudAssetInventory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeResourceFacet {
    pub key: CloudResourceKey,
    pub tag_coverage: TagCoverage,
    pub tag_source: NativeTagSource,
    pub tags: Vec<NativeTag>,
    pub native_fields: Vec<NativeField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeUnmappedFacet {
    pub provider: CloudProvider,
    pub tag_coverage: TagCoverage,
    pub tag_source: NativeTagSource,
    pub scope: String,
    pub location: String,
    pub kind: String,
    pub id: String,
    pub reason: UnmappedReason,
    pub fields: Vec<NativeField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnmappedReason {
    UnknownKind,
    UnknownNativeField(String),
    MissingGroupTag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudFacetSnapshot {
    pub resources: Vec<NativeResourceFacet>,
    pub scopes: BTreeMap<CloudScope, ScopeOutcome>,
    pub errors: Vec<ProviderEvidenceError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderEvidenceError {
    AzureKey {
        scope: String,
        source: CloudKeyError,
    },
    AzureAdapter {
        scope: String,
        source: super::AzureAdapterError,
    },
    GcpKey {
        scope: String,
        source: CloudKeyError,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnassignedReason {
    MissingApplicationTag,
    IncompleteScope,
    IncompleteTags,
    NativeFieldsPresent,
    UnsupportedKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationGroup {
    pub application: String,
    pub category: ResourceCategory,
    pub resources: Vec<NativeResourceFacet>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnassignedFacet {
    pub reason: UnassignedReason,
    pub resource: NativeResourceFacet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationGroups {
    pub groups: Vec<ApplicationGroup>,
    pub unassigned: Vec<UnassignedFacet>,
    pub scopes: BTreeMap<CloudScope, ScopeOutcome>,
    pub errors: Vec<ProviderEvidenceError>,
    pub unmapped: Vec<NativeUnmappedFacet>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    InvalidApplicationTagKey,
    DuplicateResource(CloudResourceKey),
    MissingScopeCoverage(CloudScope),
    DuplicateTagKey {
        resource: CloudResourceKey,
        key: String,
    },
    InvalidTags(CloudResourceKey),
    InvalidNativeFields(CloudResourceKey),
    TagKeyMismatch {
        resource: CloudResourceKey,
        tag_provider: CloudProvider,
    },
    NativeFieldProviderMismatch {
        resource: CloudResourceKey,
        field_provider: CloudProvider,
    },
    TagSourceMismatch(CloudResourceKey),
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidApplicationTagKey => formatter.write_str("invalid application tag key"),
            Self::DuplicateResource(_) => formatter.write_str("duplicate cloud resource facet"),
            Self::MissingScopeCoverage(_) => formatter.write_str("missing cloud scope coverage"),
            Self::DuplicateTagKey { .. } => {
                formatter.write_str("resource contains duplicate tag keys")
            }
            Self::InvalidTags(_) => formatter.write_str("resource contains invalid tags"),
            Self::InvalidNativeFields(_) => {
                formatter.write_str("resource contains invalid native fields")
            }
            Self::TagKeyMismatch { .. } => {
                formatter.write_str("tag provider differs from resource provider")
            }
            Self::NativeFieldProviderMismatch { .. } => {
                formatter.write_str("native field provider differs from resource provider")
            }
            Self::TagSourceMismatch(_) => {
                formatter.write_str("tag source provider differs from resource provider")
            }
        }
    }
}

impl std::error::Error for ProjectionError {}

fn scope_for(resource: &CloudResourceKey) -> CloudScope {
    CloudScope {
        provider: resource.provider(),
        scope: resource.scope().to_owned(),
    }
}

fn validate_snapshot(snapshot: &CloudFacetSnapshot) -> Result<(), ProjectionError> {
    let mut resources = std::collections::BTreeSet::new();
    for resource in &snapshot.resources {
        if !resources.insert(&resource.key) {
            return Err(ProjectionError::DuplicateResource(resource.key.clone()));
        }
        let scope = scope_for(&resource.key);
        if !snapshot.scopes.contains_key(&scope) {
            return Err(ProjectionError::MissingScopeCoverage(scope));
        }
        validate_resource(resource)?;
    }
    Ok(())
}

fn validate_resource(resource: &NativeResourceFacet) -> Result<(), ProjectionError> {
    let provider = resource.key.provider();
    let source_provider = match resource.tag_source {
        NativeTagSource::Aws(_) => CloudProvider::Aws,
        NativeTagSource::AzureResourceGraph => CloudProvider::Azure,
        NativeTagSource::GcpCloudAssetInventory => CloudProvider::Gcp,
    };
    if source_provider != provider {
        return Err(ProjectionError::TagSourceMismatch(resource.key.clone()));
    }
    validate_tags(resource, provider)?;
    validate_native_fields(resource, provider)
}

fn validate_tags(
    resource: &NativeResourceFacet,
    provider: CloudProvider,
) -> Result<(), ProjectionError> {
    if resource.tags.len() > MAX_RESOURCE_TAGS {
        return Err(ProjectionError::InvalidTags(resource.key.clone()));
    }
    let mut tag_keys = std::collections::BTreeSet::new();
    for tag in &resource.tags {
        if !tag_key_valid(&tag.key) || !tag_value_valid(&tag.value) {
            return Err(ProjectionError::InvalidTags(resource.key.clone()));
        }
        if tag.provider != provider {
            return Err(ProjectionError::TagKeyMismatch {
                resource: resource.key.clone(),
                tag_provider: tag.provider,
            });
        }
        if !tag_keys.insert(tag.key.as_str()) {
            return Err(ProjectionError::DuplicateTagKey {
                resource: resource.key.clone(),
                key: tag.key.clone(),
            });
        }
    }
    Ok(())
}

fn validate_native_fields(
    resource: &NativeResourceFacet,
    provider: CloudProvider,
) -> Result<(), ProjectionError> {
    if resource.native_fields.len() > 32 {
        return Err(ProjectionError::InvalidNativeFields(resource.key.clone()));
    }
    for field in &resource.native_fields {
        if !native_field_key_valid(&field.key) {
            return Err(ProjectionError::InvalidNativeFields(resource.key.clone()));
        }
        if field.provider != provider {
            return Err(ProjectionError::NativeFieldProviderMismatch {
                resource: resource.key.clone(),
                field_provider: field.provider,
            });
        }
    }
    Ok(())
}

fn provider_error_key(error: &ProviderEvidenceError) -> (&str, u8) {
    match error {
        ProviderEvidenceError::AzureKey { scope, .. } => (scope, 0),
        ProviderEvidenceError::AzureAdapter { scope, .. } => (scope, 1),
        ProviderEvidenceError::GcpKey { scope, .. } => (scope, 2),
    }
}

fn has_scope_error(snapshot: &CloudFacetSnapshot, scope: &CloudScope) -> bool {
    snapshot.errors.iter().any(|error| match error {
        ProviderEvidenceError::AzureKey { scope: source, .. }
        | ProviderEvidenceError::AzureAdapter { scope: source, .. } => {
            scope.provider == CloudProvider::Azure && source == &scope.scope
        }
        ProviderEvidenceError::GcpKey { scope: source, .. } => {
            scope.provider == CloudProvider::Gcp && source == &scope.scope
        }
    })
}

fn coverage_for(snapshot: &CloudFacetSnapshot, resource: &NativeResourceFacet) -> (bool, bool) {
    let scope = scope_for(&resource.key);
    let scope_complete = snapshot.scopes.get(&scope) == Some(&ScopeOutcome::Complete)
        && !has_scope_error(snapshot, &scope);
    let tags_complete = resource.tag_coverage == TagCoverage::Complete;
    (scope_complete, tags_complete)
}

fn tag_key_valid(key: &str) -> bool {
    !key.is_empty()
        && key.chars().count() <= MAX_TAG_KEY_CHARS
        && !key.chars().any(char::is_control)
}
fn tag_value_valid(value: &str) -> bool {
    value.chars().count() <= MAX_TAG_VALUE_CHARS && !value.contains('\0')
}

fn native_field_key_valid(key: &str) -> bool {
    !key.is_empty() && key.chars().count() <= 128 && !key.chars().any(char::is_control)
}

fn app_value<'a>(resource: &'a NativeResourceFacet, tag_key: &str) -> Option<&'a str> {
    resource.tags.iter().find_map(|tag| {
        (tag.provider == resource.key.provider()
            && decision::application_tag_matches(tag_key, &tag.key)
            && !tag.value.is_empty())
        .then_some(tag.value.as_str())
    })
}

fn unmapped_facet(resource: &NativeResourceFacet, reason: UnmappedReason) -> NativeUnmappedFacet {
    let provider = resource.key.provider();
    let prefix = match provider {
        CloudProvider::Aws | CloudProvider::Azure => "tags",
        CloudProvider::Gcp => "labels",
    };
    let mut fields = resource.native_fields.clone();
    fields.extend(resource.tags.iter().map(|tag| NativeField {
        provider,
        key: format!("{prefix}.{}", tag.key),
        value: Value::String(tag.value.clone()),
    }));
    NativeUnmappedFacet {
        provider,
        tag_coverage: resource.tag_coverage,
        tag_source: resource.tag_source,
        scope: resource.key.scope().to_owned(),
        location: resource.key.location().to_owned(),
        kind: resource.key.kind().to_owned(),
        id: resource.key.id().to_owned(),
        reason,
        fields,
    }
}

fn category_kind(provider: CloudProvider, kind: &str) -> &str {
    if provider != CloudProvider::Azure {
        return kind;
    }
    [
        "Microsoft.Compute/virtualMachines",
        "Microsoft.Network/virtualNetworks",
        "Microsoft.Storage/storageAccounts",
    ]
    .into_iter()
    .find(|canonical| canonical.eq_ignore_ascii_case(kind))
    .unwrap_or(kind)
}

fn rejection_reason(
    scope_complete: bool,
    tags_complete: bool,
    native_fields_absent: bool,
    application_present: bool,
) -> Option<UnassignedReason> {
    if scope_complete && tags_complete && native_fields_absent && application_present {
        return None;
    }
    Some(
        match (scope_complete, tags_complete, native_fields_absent) {
            (false, _, _) => UnassignedReason::IncompleteScope,
            (true, false, _) => UnassignedReason::IncompleteTags,
            (true, true, false) => UnassignedReason::NativeFieldsPresent,
            (true, true, true) => UnassignedReason::MissingApplicationTag,
        },
    )
}

fn record_rejection(
    resource: NativeResourceFacet,
    reason: UnassignedReason,
    unassigned: &mut Vec<UnassignedFacet>,
    unmapped: &mut Vec<NativeUnmappedFacet>,
) {
    if reason == UnassignedReason::MissingApplicationTag {
        unmapped.push(unmapped_facet(&resource, UnmappedReason::MissingGroupTag));
    }
    unassigned.push(UnassignedFacet { reason, resource });
}

fn project_resource(
    resource: NativeResourceFacet,
    snapshot: &CloudFacetSnapshot,
    application_tag_key: &str,
    groups: &mut BTreeMap<(String, ResourceCategory), Vec<NativeResourceFacet>>,
    unassigned: &mut Vec<UnassignedFacet>,
    unmapped: &mut Vec<NativeUnmappedFacet>,
) {
    let category = decision::resource_category(
        resource.key.provider(),
        category_kind(resource.key.provider(), resource.key.kind()),
    );
    let Some(category_value) = category else {
        unmapped.push(unmapped_facet(&resource, UnmappedReason::UnknownKind));
        unassigned.push(UnassignedFacet {
            reason: UnassignedReason::UnsupportedKind,
            resource,
        });
        return;
    };
    let (scope_complete, tags_complete) = coverage_for(snapshot, &resource);
    let native_fields_absent = decision::native_fields_absent(!resource.native_fields.is_empty());
    if !native_fields_absent && let Some(field) = resource.native_fields.first() {
        unmapped.push(unmapped_facet(
            &resource,
            UnmappedReason::UnknownNativeField(field.key.clone()),
        ));
    }
    let application = app_value(&resource, application_tag_key);
    let admitted = decision::facet_inputs_admitted(
        scope_complete,
        tags_complete,
        native_fields_absent,
        category.is_some(),
        application.is_some(),
    );
    if admitted && let Some(present_application) = application {
        groups
            .entry((present_application.to_owned(), category_value))
            .or_default()
            .push(resource);
        return;
    }
    let Some(reason) = rejection_reason(
        scope_complete,
        tags_complete,
        native_fields_absent,
        application.is_some(),
    ) else {
        return;
    };
    record_rejection(resource, reason, unassigned, unmapped);
}

pub fn group_application_facets(
    mut snapshot: CloudFacetSnapshot,
    application_tag_key: &str,
) -> Result<ApplicationGroups, ProjectionError> {
    if !tag_key_valid(application_tag_key) {
        return Err(ProjectionError::InvalidApplicationTagKey);
    }
    validate_snapshot(&snapshot)?;
    let mut groups: BTreeMap<(String, ResourceCategory), Vec<NativeResourceFacet>> =
        BTreeMap::new();
    let mut unassigned = Vec::new();
    let mut unmapped = Vec::new();
    let resources = std::mem::take(&mut snapshot.resources);
    for resource in resources {
        project_resource(
            resource,
            &snapshot,
            application_tag_key,
            &mut groups,
            &mut unassigned,
            &mut unmapped,
        );
    }
    for current_resources in groups.values_mut() {
        current_resources.sort_by(|left, right| {
            left.key
                .provider()
                .cmp(&right.key.provider())
                .then_with(|| left.key.id().cmp(right.key.id()))
                .then_with(|| left.key.cmp(&right.key))
        });
    }
    unmapped.sort_by(|left, right| {
        left.provider
            .cmp(&right.provider)
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.id.cmp(&right.id))
            .then_with(|| left.scope.cmp(&right.scope))
            .then_with(|| left.location.cmp(&right.location))
    });
    Ok(ApplicationGroups {
        groups: groups
            .into_iter()
            .map(
                |((application, category), item_resources)| ApplicationGroup {
                    application,
                    category,
                    resources: item_resources,
                },
            )
            .collect(),
        unassigned,
        scopes: snapshot.scopes,
        errors: snapshot.errors,
        unmapped,
    })
}

#[must_use]
pub fn aws_snapshot(
    observations: &[TagObservation],
    scopes: &BTreeMap<String, ScopeOutcome>,
) -> CloudFacetSnapshot {
    let native_resources = observations
        .iter()
        .map(|observation| NativeResourceFacet {
            key: CloudResourceKey::from_legacy_aws(observation.resource().clone()),
            tag_coverage: observation.coverage(),
            tag_source: NativeTagSource::Aws(observation.source()),
            tags: observation
                .tags()
                .iter()
                .map(|tag| NativeTag {
                    provider: CloudProvider::Aws,
                    key: tag.key().to_owned(),
                    value: tag.value().to_owned(),
                })
                .collect(),
            native_fields: Vec::new(),
        })
        .collect::<Vec<_>>();
    let coverage = scopes
        .iter()
        .map(|(scope, outcome)| {
            (
                CloudScope {
                    provider: CloudProvider::Aws,
                    scope: scope.clone(),
                },
                *outcome,
            )
        })
        .collect();
    CloudFacetSnapshot {
        resources: native_resources,
        scopes: coverage,
        errors: Vec::new(),
    }
}

fn provider_scopes(
    provider: CloudProvider,
    scopes: &BTreeMap<String, ScopeOutcome>,
) -> BTreeMap<CloudScope, ScopeOutcome> {
    scopes
        .iter()
        .map(|(scope, outcome)| {
            (
                CloudScope {
                    provider,
                    scope: scope.clone(),
                },
                *outcome,
            )
        })
        .collect()
}

fn azure_facet(observed: &super::AzureObservedResource) -> NativeResourceFacet {
    let (tag_coverage, tags, mut native_fields) =
        tags_from_json(CloudProvider::Azure, observed.tags.as_ref());
    if observed.key.kind() == "Microsoft.Compute/virtualMachines"
        && let Some(value) = &observed.extended_location
    {
        native_fields.push(NativeField {
            provider: CloudProvider::Azure,
            key: "extendedLocation".to_owned(),
            value: value.clone(),
        });
    }
    NativeResourceFacet {
        key: observed.key.clone(),
        tag_coverage,
        tag_source: NativeTagSource::AzureResourceGraph,
        tags,
        native_fields,
    }
}

pub fn azure_snapshot(coverage: &super::AzureCoverage) -> CloudFacetSnapshot {
    let resources = coverage.resources.iter().map(azure_facet).collect();
    let mut errors = coverage
        .errors
        .iter()
        .map(|(scope, source)| ProviderEvidenceError::AzureKey {
            scope: scope.clone(),
            source: *source,
        })
        .chain(coverage.adapter_errors.iter().map(|(scope, source)| {
            ProviderEvidenceError::AzureAdapter {
                scope: scope.clone(),
                source: *source,
            }
        }))
        .collect::<Vec<_>>();
    errors.sort_by(|left, right| provider_error_key(left).cmp(&provider_error_key(right)));
    CloudFacetSnapshot {
        resources,
        scopes: provider_scopes(CloudProvider::Azure, &coverage.scopes),
        errors,
    }
}

fn gcp_facet(observed: &super::GcpObservedAsset) -> NativeResourceFacet {
    let (tag_coverage, tags, native_fields) =
        tags_from_json(CloudProvider::Gcp, observed.labels.as_ref());
    NativeResourceFacet {
        key: observed.key.clone(),
        tag_coverage,
        tag_source: NativeTagSource::GcpCloudAssetInventory,
        tags,
        native_fields,
    }
}

pub fn gcp_snapshot(coverage: &super::GcpCoverage) -> CloudFacetSnapshot {
    let resources = coverage.resources.iter().map(gcp_facet).collect();
    let mut errors = coverage
        .errors
        .iter()
        .map(|(scope, source)| ProviderEvidenceError::GcpKey {
            scope: scope.clone(),
            source: *source,
        })
        .collect::<Vec<_>>();
    errors.sort_by(|left, right| provider_error_key(left).cmp(&provider_error_key(right)));
    CloudFacetSnapshot {
        resources,
        scopes: provider_scopes(CloudProvider::Gcp, &coverage.scopes),
        errors,
    }
}

pub fn group_azure_applications(
    coverage: &super::AzureCoverage,
    application_tag_key: &str,
) -> Result<ApplicationGroups, ProjectionError> {
    group_application_facets(azure_snapshot(coverage), application_tag_key)
}

pub fn group_gcp_applications(
    coverage: &super::GcpCoverage,
    application_tag_key: &str,
) -> Result<ApplicationGroups, ProjectionError> {
    group_application_facets(gcp_snapshot(coverage), application_tag_key)
}

pub fn group_aws_applications(
    observations: &[TagObservation],
    scopes: &BTreeMap<String, ScopeOutcome>,
    application_tag_key: &str,
) -> Result<ApplicationGroups, ProjectionError> {
    group_application_facets(aws_snapshot(observations, scopes), application_tag_key)
}

#[must_use]
pub fn tags_from_json(
    provider: CloudProvider,
    raw: Option<&Value>,
) -> (TagCoverage, Vec<NativeTag>, Vec<NativeField>) {
    let Some(present_raw) = raw else {
        return (TagCoverage::Unobserved, Vec::new(), Vec::new());
    };
    let prefix = match provider {
        CloudProvider::Aws | CloudProvider::Azure => "tags",
        CloudProvider::Gcp => "labels",
    };
    let Some(values) = present_raw.as_object() else {
        return (
            TagCoverage::Failed,
            Vec::new(),
            vec![NativeField {
                provider,
                key: prefix.to_owned(),
                value: present_raw.clone(),
            }],
        );
    };
    let mut tags = Vec::new();
    let mut native_fields = Vec::new();
    for (key, value) in values {
        if let Some(present_value) = value.as_str() {
            tags.push(NativeTag {
                provider,
                key: key.clone(),
                value: present_value.to_owned(),
            });
        } else {
            native_fields.push(NativeField {
                provider,
                key: format!("{prefix}.{key}"),
                value: value.clone(),
            });
        }
    }
    let coverage = if native_fields.is_empty() {
        TagCoverage::Complete
    } else {
        TagCoverage::Partial
    };
    (coverage, tags, native_fields)
}
