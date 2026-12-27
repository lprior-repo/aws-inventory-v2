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
    Group::context(&["GetAccessPolicy", "GetSecurityPolicy"], "type, name"),
    Group::summary(&["GetAccountSettings", "GetPoliciesStats"]),
    Group::context(&["GetIndex"], "id, indexName"),
    Group::context(&["GetIngestionJob"], "collectionId, ingestionJobId"),
    Group::context(&["GetIngestionStream"], "collectionId, ingestionStreamId"),
    Group::context(&["GetSecurityConfig"], "id"),
    Group::context(
        &["ListIngestionJobs", "ListIngestionStreams"],
        "collectionId",
    ),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListCollections",
        "collectionSummaries",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &[
            "arn",
            "id",
            "name",
            "status",
            "kmsKeyArn",
            "collectionGroupName",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListCollectionGroups",
        "collectionGroupSummaries",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListVpcEndpoints",
        "vpcEndpointSummaries",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "name", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListAccessPolicies",
        "accessPolicySummaries",
        Id::Correlated(&["type"], &["name"]),
        Some(("nextToken", "nextToken")),
        &["type", "name", "policyVersion"],
        None,
    ),
    Resource::regional_inventory(
        "ListLifecyclePolicies",
        "lifecyclePolicySummaries",
        Id::Correlated(&["type"], &["name"]),
        Some(("nextToken", "nextToken")),
        &["type", "name", "policyVersion"],
        None,
    ),
    Resource::regional_inventory(
        "ListSecurityPolicies",
        "securityPolicySummaries",
        Id::Correlated(&["type"], &["name"]),
        Some(("nextToken", "nextToken")),
        &["type", "name", "policyVersion"],
        None,
    ),
    Resource::regional_inventory(
        "ListSecurityConfigs",
        "securityConfigSummaries",
        Id::Key(&["id"]),
        Some(("nextToken", "nextToken")),
        &["id", "type", "configVersion"],
        None,
    ),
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
