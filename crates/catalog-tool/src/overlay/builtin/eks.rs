mod part_1;
mod part_2;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "eks",
        "2026-11-15",
        "Automated Sol model review",
        &[part_1::operations, part_2::operations],
        &[
            (
                DenyReason::Mutating,
                &[
                    "ActivateCertificateAuthority",
                    "AssociateAccessPolicy",
                    "AssociateEncryptionConfig",
                    "AssociateIdentityProviderConfig",
                    "CancelUpdate",
                    "CreateAccessEntry",
                    "CreateAddon",
                    "CreateCapability",
                    "CreateCertificateAuthority",
                    "CreateCluster",
                    "CreateEksAnywhereSubscription",
                    "CreateFargateProfile",
                    "CreateNodegroup",
                    "CreatePodIdentityAssociation",
                    "DeleteAccessEntry",
                    "DeleteAddon",
                    "DeleteCapability",
                    "DeleteCertificateAuthority",
                    "DeleteCluster",
                    "DeleteEksAnywhereSubscription",
                    "DeleteFargateProfile",
                    "DeleteNodegroup",
                    "DeletePodIdentityAssociation",
                    "DeregisterCluster",
                    "DisassociateAccessPolicy",
                    "DisassociateIdentityProviderConfig",
                    "RegisterCluster",
                    "StartInsightsRefresh",
                    "TagResource",
                    "UntagResource",
                    "UpdateAccessEntry",
                    "UpdateAddon",
                    "UpdateCapability",
                    "UpdateClusterConfig",
                    "UpdateClusterVersion",
                    "UpdateEksAnywhereSubscription",
                    "UpdateNodegroupConfig",
                    "UpdateNodegroupVersion",
                    "UpdatePodIdentityAssociation",
                ],
            ),
            (
                DenyReason::ReferenceData,
                &[
                    "DescribeAddonConfiguration",
                    "DescribeAddonVersions",
                    "DescribeClusterVersions",
                    "ListAccessPolicies",
                ],
            ),
        ],
        deferrals! {
            "DescribeCapability" => "GET managed capability configuration; output root $, identity capability.arn, no paginator. Required capabilityName comes from ListCapabilities.capabilities[].capabilityName, but that item lacks required clusterName. Need correlated originating cluster request context rather than independently joining capability names and cluster names. EKS Capability detail kind/relation mappings are absent.",
            "DescribeCertificateAuthority" => "The list summary contains the owned CA metadata needed for inventory; describing it additionally returns certificate data, which is content and excluded.",
            "DescribeInsight" => "GET cluster configuration/upgrade insight; output root $, no paginator. ListInsights.insights[].id supplies required id but not required clusterName. Insight has no ARN or clusterName, so insight.id needs a cluster-qualified identity from request provenance. Need correlated cluster context across ListInsights/DescribeInsight and an individually reviewed API-only insight kind.",
            "DescribeInsightsRefresh" => "GET latest refresh status only; does not initiate refresh. Output message/status/startedAt/endedAt has no ARN, clusterName, or stable item identity. Requires parent-cluster identity/enrichment from required clusterName request context; do not identify a refresh resource by status or timestamps. An enrichment-only plan with inherited request identity is not represented by the current overlay.",
            "DescribeUpdate" => "GET asynchronous resource update status/errors, not a mutation. Output root $, no paginator. Required name/updateId and optional nodegroupName/addonName/capabilityName must preserve the exact ListUpdates request context. update.id lacks resource context; request-qualified identity and correlated multi-variant parent context are unavailable. Cluster-only collection would silently omit child-resource update histories.",
            "ListInsights" => "Read-only modeled POST /clusters/{clusterName}/insights lists configuration/upgrade findings in insights[]; default filter covers every category/status. Token nextToken -> nextToken, maxResults (1..100). Required clusterName can bind from ListClusters scalar item $; selected id lacks owning cluster context. Need cluster-qualified identity/correlated DescribeInsight expansion and a reviewed API-only kind. No StartInsightsRefresh call is authorized.",
            "ListTagsForResource" => "GET resource tags; required resourceArn, output root has only tags map, no response ARN or stable per-resource identity, no paginator. Tags are inline on modeled resource descriptions, so do not create standalone tag-value identities. Need explicit multi-resource ARN source selection and request-context enrichment/deduplication; current overlay represents neither a polymorphic tag enrichment nor inherited identity.",
            "ListUpdates" => "GET update IDs in updateIds[], token nextToken -> nextToken, maxResults (1..100). Required name and optional nodegroupName/addonName/capabilityName select distinct resource histories. Scalar ID can be selected with $, but selected items omit all resource context. Need request-qualified identity and correlated multi-variant parent request provenance; a single cluster-only plan would omit node-group/add-on/capability histories.",
        },
    )
}
