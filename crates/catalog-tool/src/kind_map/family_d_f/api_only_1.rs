use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSRecoveryInstance",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSRecoveryPlan",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSRecoveryPlanExecution",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSSourceNetwork",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSSourceServer",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DynamoDBStream",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ECRPublicRegistry",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ECRReplicationBackfill",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EFSReplicationConfiguration",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElastiCacheServerlessCacheSnapshot",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElastiCacheSnapshot",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElasticsearchInboundCrossClusterConnection",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElasticsearchOutboundCrossClusterConnection",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElasticsearchPackage",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElasticsearchVpcEndpoint",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EKSAssociatedAccessPolicy",
        reason: "An EKS access-policy association is a cluster/access-entry-owned configuration relationship without a CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EKSClusterCertificateAuthority",
        reason: "EKS cluster certificate-authority summary is a cluster-owned API resource with no separate CloudFormation resource type; only its public metadata is enumerated.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ELBv2TrustStoreAssociation",
        reason: "A trust-store association is a distinct account-owned relationship between a trust store and resource ARN; no CloudFormation resource type exists for the association.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ELBProxyCertificateAssociation",
        reason: "A proxy certificate association is an account-owned relationship between a proxy and ACM certificate; no CloudFormation resource type exists for the association.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceDictionary",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceFeed",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceFunction",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceQuestionSet",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceQuestionSetVersion",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ElementalInferenceScheduleAction",
        reason: "A feed-owned scheduled configuration action has no corresponding CloudFormation resource type; this inventory selects only its unique name and status, not the scheduled operations.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EMRContainersSecurityConfiguration",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EMRServerlessJobRunAttempt",
        reason: "An EMR Serverless execution attempt is a distinct job-run resource identified by its parent job run and attempt number; it has no corresponding CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EndUserMessagingBrandProfile",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EndUserMessagingRegistration",
        reason: "A brand-profile-owned registration summary has no standalone CloudFormation resource type; it is identified by its brand profile and registration id.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EndUserMessagingBrandProfileAttribute",
        reason: "A brand-profile-owned attribute summary has no standalone CloudFormation resource type; listed attributes exclude user-supplied values.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::EventBridgeV2EventBus",
        reason: "Pinned API resource has no equivalent CFN resource or is an unspecialized polymorphic summary; do not invent a CFN kind.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentAsset",
        reason: "An account-owned DevOps Agent asset has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentAssetFile",
        reason: "An account-owned DevOps Agent asset file has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentAssetVersion",
        reason: "An account-owned DevOps Agent asset version has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentAssociation",
        reason: "An account-owned DevOps Agent service association has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentBacklogTask",
        reason: "An account-owned DevOps Agent backlog task has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentGoal",
        reason: "An account-owned DevOps Agent goal has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DevOpsAgentTrigger",
        reason: "An account-owned DevOps Agent trigger has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DocDBClusterParameter",
        reason: "A DocumentDB cluster parameter setting has no standalone CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DRSRecoverySnapshot",
        reason: "An AWS Elastic Disaster Recovery recovery snapshot has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ECRPublicImageTag",
        reason: "An Amazon ECR Public image tag has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DocDBPendingMaintenanceAction",
        reason: "A DocumentDB resource's pending maintenance state has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DocDBElasticPendingMaintenanceAction",
        reason: "A DocumentDB Elastic resource's pending maintenance state has no CloudFormation resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ECRReplicationBackfillResult",
        reason: "An ECR replication backfill image result has no CloudFormation resource type.",
    },
];
