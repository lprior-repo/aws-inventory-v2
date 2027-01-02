use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CancelIngestionJob, CreateAccessPolicy,
        CreateCollection, CreateCollectionGroup, CreateIndex, CreateIngestionJob,
        CreateIngestionStream, CreateLifecyclePolicy, CreateSecurityConfig, CreateSecurityPolicy,
        CreateVpcEndpoint, DeleteAccessPolicy, DeleteCollection, DeleteCollectionGroup, DeleteIndex,
        DeleteIngestionStream, DeleteLifecyclePolicy, DeleteSecurityConfig, DeleteSecurityPolicy,
        DeleteVpcEndpoint, TagResource, UntagResource, UpdateAccessPolicy, UpdateAccountSettings,
        UpdateCollection, UpdateCollectionGroup, UpdateIndex, UpdateLifecyclePolicy,
        UpdateSecurityConfig, UpdateSecurityPolicy, UpdateVpcEndpoint,
    ],
    defer("Read-only batch lookups need explicit per-item ownership and result-error semantics before inventory emission.") => [BatchGetCollection, BatchGetCollectionGroup, BatchGetEffectiveLifecyclePolicy, BatchGetLifecyclePolicy, BatchGetVpcEndpoint],
    context("type, name") => [GetAccessPolicy, GetSecurityPolicy],
    summary => [GetAccountSettings, GetPoliciesStats],
    context("id, indexName") => [GetIndex],
    context("collectionId, ingestionJobId") => [GetIngestionJob],
    context("collectionId, ingestionStreamId") => [GetIngestionStream],
    context("id") => [GetSecurityConfig],
    context("collectionId") => [ListIngestionJobs, ListIngestionStreams],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListCollections", "collectionSummaries", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name", "status", "kmsKeyArn", "collectionGroupName"], page: 100),
    inventory!(Region "ListCollectionGroups", "collectionGroupSummaries", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name"], page: 100),
    inventory!(Region "ListVpcEndpoints", "vpcEndpointSummaries", Id::Key(&["id"]), LowerNext,
        &["id", "name", "status"], page: 100),
    inventory!(Region "ListAccessPolicies", "accessPolicySummaries", Id::Correlated(&["type"], &["name"]), LowerNext,
        &["type", "name", "policyVersion"], page: 100),
    inventory!(Region "ListLifecyclePolicies", "lifecyclePolicySummaries", Id::Correlated(&["type"], &["name"]), LowerNext,
        &["type", "name", "policyVersion"], page: 100),
    inventory!(Region "ListSecurityPolicies", "securityPolicySummaries", Id::Correlated(&["type"], &["name"]), LowerNext,
        &["type", "name", "policyVersion"], page: 100),
    inventory!(Region "ListSecurityConfigs", "securityConfigSummaries", Id::Key(&["id"]), LowerNext,
        &["id", "type", "configVersion"], page: 100),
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
