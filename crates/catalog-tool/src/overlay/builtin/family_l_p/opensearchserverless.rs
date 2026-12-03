use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "BatchGetCollection",
            "BatchGetCollectionGroup",
            "BatchGetEffectiveLifecyclePolicy",
            "BatchGetLifecyclePolicy",
            "BatchGetVpcEndpoint",
            "CancelIngestionJob",
            "CreateAccessPolicy",
            "CreateCollection",
            "CreateCollectionGroup",
            "CreateIndex",
            "CreateIngestionJob",
            "CreateIngestionStream",
            "CreateLifecyclePolicy",
            "CreateSecurityConfig",
            "CreateSecurityPolicy",
            "CreateVpcEndpoint",
            "DeleteAccessPolicy",
            "DeleteCollection",
            "DeleteCollectionGroup",
            "DeleteIndex",
            "DeleteIngestionStream",
            "DeleteLifecyclePolicy",
            "DeleteSecurityConfig",
            "DeleteSecurityPolicy",
            "DeleteVpcEndpoint",
            "TagResource",
            "UntagResource",
            "UpdateAccessPolicy",
            "UpdateAccountSettings",
            "UpdateCollection",
            "UpdateCollectionGroup",
            "UpdateIndex",
            "UpdateLifecyclePolicy",
            "UpdateSecurityConfig",
            "UpdateSecurityPolicy",
            "UpdateVpcEndpoint",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["GetAccessPolicy", "GetSecurityPolicy"],
        "Expansion requires request context (type, name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAccountSettings", "GetPoliciesStats"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["GetIndex"],
        "Expansion requires request context (id, indexName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetIngestionJob"],
        "Expansion requires request context (collectionId, ingestionJobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetIngestionStream"],
        "Expansion requires request context (collectionId, ingestionStreamId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetSecurityConfig"],
        "Expansion requires request context (id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListIngestionJobs", "ListIngestionStreams"],
        "Expansion requires request context (collectionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListCollections",
        items: "collectionSummaries",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &[
            "arn",
            "id",
            "name",
            "status",
            "kmsKeyArn",
            "collectionGroupName",
        ],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListCollectionGroups",
        items: "collectionGroupSummaries",
        id: Id::Arn("arn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["arn", "id", "name"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListVpcEndpoints",
        items: "vpcEndpointSummaries",
        id: Id::Key(&["id"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["id", "name", "status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListAccessPolicies",
        items: "accessPolicySummaries",
        id: Id::Correlated(&["type"], &["name"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["type", "name", "policyVersion"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListLifecyclePolicies",
        items: "lifecyclePolicySummaries",
        id: Id::Correlated(&["type"], &["name"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["type", "name", "policyVersion"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListSecurityPolicies",
        items: "securityPolicySummaries",
        id: Id::Correlated(&["type"], &["name"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["type", "name", "policyVersion"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListSecurityConfigs",
        items: "securityConfigSummaries",
        id: Id::Key(&["id"]),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["id", "type", "configVersion"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    use super::super::{name, path};
    use crate::overlay::{ExecutionBranch, FixedValue};
    let mut service = compile("opensearchserverless", GROUPS, RESOURCES)?;
    [
        ("ListAccessPolicies", &["data"][..]),
        ("ListLifecyclePolicies", &["retention"][..]),
        ("ListSecurityPolicies", &["encryption", "network"][..]),
        (
            "ListSecurityConfigs",
            &["saml", "iamidentitycenter", "iamfederation"][..],
        ),
    ]
    .into_iter()
    .try_for_each(|(operation, types)| -> Result<(), NameError> {
        if let Some(plan) = service.operations.get_mut(&name(operation)?) {
            plan.branches = types
                .iter()
                .map(|kind| {
                    Ok(ExecutionBranch {
                        discriminator: (*kind).to_owned(),
                        fixed: [(path("type")?, FixedValue::String((*kind).to_owned()))]
                            .into_iter()
                            .collect(),
                        bind: Default::default(),
                        emission: None,
                        row_policy: None,
                        scope: Scope::Region,
                        request_region: None,
                    })
                })
                .collect::<Result<_, NameError>>()?;
        }
        Ok(())
    })?;
    Ok(service)
}
