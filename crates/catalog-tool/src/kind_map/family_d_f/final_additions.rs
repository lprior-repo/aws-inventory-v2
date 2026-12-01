use crate::kind_map::source::operation;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, MappingSource, OperationMapping, RelationMapping, RelationPath,
    RelationSource, RelationTarget,
};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::DMS::DataProvider"),
        CfnMapping::canonical("AWS::EMR::StudioSessionMapping"),
        CfnMapping::canonical("AWS::DirectConnect::DirectConnectGatewayAssociation"),
        CfnMapping::canonical("AWS::FMS::ApplicationsList"),
        CfnMapping::canonical("AWS::FMS::ProtocolsList"),
    ],
    api_only: &[
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DataExchangeEventAction",
            reason: "Revision-publication automation event action is distinct from a DataExchange grant and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DirectoryServiceEventTopicSubscription",
            reason: "DirectoryId and TopicName identify a directory event subscription association, not an SNS Topic; no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ElastiCacheReservedCacheNode",
            reason: "Owned prepaid ElastiCache capacity reservation is not a cache cluster and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ElasticsearchReservedInstance",
            reason: "Owned prepaid Elasticsearch capacity reservation is not a search domain and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FraudDetectorBatchImportJob",
            reason: "Existing FraudDetector batch import job control metadata is distinct from imported records and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FraudDetectorBatchPredictionJob",
            reason: "Existing FraudDetector batch prediction job control metadata is distinct from prediction result contents and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FSxDataRepositoryTask",
            reason: "Existing FSx import, export or release execution metadata is not a data repository association definition; no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EMRNotebookExecution",
            reason: "EMR notebook execution summary is distinct from notebook source and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DataExchangeRevision",
            reason: "Published dataset revision metadata is distinct from revision assets and has no pinned CFN type; asset specification download URLs are excluded.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ECRImage",
            reason: "Private ECR digest summary keyed by registry, repository and digest is distinct from image layers or manifests and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::ECRPublicImage",
            reason: "Public ECR digest summary keyed by registry, repository and digest is distinct from image layers or manifests and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DetectiveInvitation",
            reason: "Detective graph invitation access metadata keyed by graph ARN and account is not a graph definition and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DetectiveOrganizationAdministrator",
            reason: "Detective delegated administrator account registration is distinct from a graph or Organizations account and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DirectConnectGatewayAssociationProposal",
            reason: "Global Direct Connect gateway association proposal is not an accepted gateway association and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DirectConnectGatewayAttachment",
            reason: "Direct Connect gateway-to-virtual-interface attachment is distinct from an EC2 transit gateway VPC attachment and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EndUserMessagingJob",
            reason: "Asynchronous End User Messaging brand-synchronization job summary is distinct from message content and has no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DSQLStream",
            reason: "DSQL cluster change-stream metadata has its own stream ARN and is distinct from a DSQL cluster; no pinned CFN stream type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EMRServerlessJobRun",
            reason: "Existing EMR Serverless job-run summary is distinct from an application and excludes executable driver or command content; no pinned CFN job-run type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EMRServerlessSession",
            reason: "Existing EMR Serverless session summary has its own ARN and is distinct from an application or executable session content; no pinned CFN session type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DetectiveGraphMembership",
            reason: "Graph and account identify Detective membership, including enabled organization accounts; this union is not the invitation-only AWS::Detective::MemberInvitation resource.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DRSRecoveryPlanStep",
            reason: "DRS recovery-plan step has its own ARN and is distinct from the containing recovery plan; no pinned CFN step type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DRSRecoveryPlanExecutionStep",
            reason: "DRS recovery-plan execution-step status has its own ARN and is distinct from a plan step definition; no pinned CFN execution-step type.",
        },
    ],
    operations: &[
        operation(
            "dataexchange",
            "ListEventActions",
            "AWS::ApiOnly::DataExchangeEventAction",
        ),
        operation(
            "directory-service",
            "DescribeEventTopics",
            "AWS::ApiOnly::DirectoryServiceEventTopicSubscription",
        ),
        operation(
            "elasticache",
            "DescribeReservedCacheNodes",
            "AWS::ApiOnly::ElastiCacheReservedCacheNode",
        ),
        operation(
            "elasticsearch-service",
            "DescribeReservedElasticsearchInstances",
            "AWS::ApiOnly::ElasticsearchReservedInstance",
        ),
        operation(
            "frauddetector",
            "GetBatchImportJobs",
            "AWS::ApiOnly::FraudDetectorBatchImportJob",
        ),
        operation(
            "frauddetector",
            "GetBatchPredictionJobs",
            "AWS::ApiOnly::FraudDetectorBatchPredictionJob",
        ),
        operation(
            "fsx",
            "DescribeDataRepositoryTasks",
            "AWS::ApiOnly::FSxDataRepositoryTask",
        ),
        operation(
            "emr",
            "ListNotebookExecutions",
            "AWS::ApiOnly::EMRNotebookExecution",
        ),
        operation(
            "emr",
            "ListStudioSessionMappings",
            "AWS::EMR::StudioSessionMapping",
        ),
        operation(
            "dataexchange",
            "ListDataSetRevisions",
            "AWS::ApiOnly::DataExchangeRevision",
        ),
        operation("ecr", "DescribeImages", "AWS::ApiOnly::ECRImage"),
        operation(
            "ecr-public",
            "DescribeImages",
            "AWS::ApiOnly::ECRPublicImage",
        ),
        operation(
            "detective",
            "ListInvitations",
            "AWS::ApiOnly::DetectiveInvitation",
        ),
        operation(
            "detective",
            "ListOrganizationAdminAccounts",
            "AWS::ApiOnly::DetectiveOrganizationAdministrator",
        ),
        operation(
            "direct-connect",
            "DescribeDirectConnectGatewayAssociationProposals",
            "AWS::ApiOnly::DirectConnectGatewayAssociationProposal",
        ),
        operation(
            "direct-connect",
            "DescribeDirectConnectGatewayAssociations",
            "AWS::DirectConnect::DirectConnectGatewayAssociation",
        ),
        operation(
            "direct-connect",
            "DescribeDirectConnectGatewayAttachments",
            "AWS::ApiOnly::DirectConnectGatewayAttachment",
        ),
        operation(
            "endusermessaging",
            "ListJobs",
            "AWS::ApiOnly::EndUserMessagingJob",
        ),
        operation("dsql", "ListStreams", "AWS::ApiOnly::DSQLStream"),
        operation(
            "emr-serverless",
            "ListJobRuns",
            "AWS::ApiOnly::EMRServerlessJobRun",
        ),
        operation(
            "emr-serverless",
            "ListSessions",
            "AWS::ApiOnly::EMRServerlessSession",
        ),
        operation(
            "detective",
            "ListMembers",
            "AWS::ApiOnly::DetectiveGraphMembership",
        ),
        operation("fms", "ListAppsLists", "AWS::FMS::ApplicationsList"),
        operation("fms", "ListProtocolsLists", "AWS::FMS::ProtocolsList"),
        operation(
            "drs",
            "ListRecoveryPlanSteps",
            "AWS::ApiOnly::DRSRecoveryPlanStep",
        ),
        operation(
            "drs",
            "ListRecoveryPlanExecutionSteps",
            "AWS::ApiOnly::DRSRecoveryPlanExecutionStep",
        ),
    ],
    relations: &[
        RelationMapping {
            source_kind: "AWS::ApiOnly::DSQLStream",
            source: RelationSource::SelectedOutput(RelationPath::Fields("clusterIdentifier")),
            target_kind: "AWS::DSQL::Cluster",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("identifier")),
            relation: "IN_CLUSTER",
            scope: "account_region",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::EMRServerlessJobRun",
            source: RelationSource::SelectedOutput(RelationPath::Fields("applicationId")),
            target_kind: "AWS::EMRServerless::Application",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("id")),
            relation: "IN_APPLICATION",
            scope: "account_region",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::EMRServerlessSession",
            source: RelationSource::SelectedOutput(RelationPath::Fields("applicationId")),
            target_kind: "AWS::EMRServerless::Application",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("id")),
            relation: "IN_APPLICATION",
            scope: "account_region",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::DetectiveGraphMembership",
            source: RelationSource::SelectedOutput(RelationPath::Fields("GraphArn")),
            target_kind: "AWS::Detective::Graph",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("Arn")),
            relation: "MEMBER_OF",
            scope: "account_region",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::EMRServerlessJobRun",
            source: RelationSource::SelectedOutput(RelationPath::Fields("executionRole")),
            target_kind: "AWS::IAM::Role",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("Arn")),
            relation: "ASSUMES_ROLE",
            scope: "account",
            guard: None,
        },
        RelationMapping {
            source_kind: "AWS::ApiOnly::EMRServerlessSession",
            source: RelationSource::SelectedOutput(RelationPath::Fields("executionRoleArn")),
            target_kind: "AWS::IAM::Role",
            target: RelationTarget::SelectedOutput(RelationPath::Fields("Arn")),
            relation: "ASSUMES_ROLE",
            scope: "account",
            guard: None,
        },
    ],
    ..super::super::EMPTY
};
