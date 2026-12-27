use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{CfnMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::DMS::DataProvider"),
        CfnMapping::canonical("AWS::EMR::StudioSessionMapping"),
        CfnMapping::canonical("AWS::DirectConnect::DirectConnectGatewayAssociation"),
        CfnMapping::canonical("AWS::FMS::ApplicationsList"),
        CfnMapping::canonical("AWS::FMS::ProtocolsList"),
    ],
    api_only: api_only_rows![
        "AWS::ApiOnly::DataExchangeEventAction" => "Revision-publication automation event action is distinct from a DataExchange grant and has no pinned CFN type.",
        "AWS::ApiOnly::DirectoryServiceEventTopicSubscription" => "DirectoryId and TopicName identify a directory event subscription association, not an SNS Topic; no pinned CFN type.",
        "AWS::ApiOnly::ElastiCacheReservedCacheNode" => "Owned prepaid ElastiCache capacity reservation is not a cache cluster and has no pinned CFN type.",
        "AWS::ApiOnly::ElasticsearchReservedInstance" => "Owned prepaid Elasticsearch capacity reservation is not a search domain and has no pinned CFN type.",
        "AWS::ApiOnly::FraudDetectorBatchImportJob" => "Existing FraudDetector batch import job control metadata is distinct from imported records and has no pinned CFN type.",
        "AWS::ApiOnly::FraudDetectorBatchPredictionJob" => "Existing FraudDetector batch prediction job control metadata is distinct from prediction result contents and has no pinned CFN type.",
        "AWS::ApiOnly::FSxDataRepositoryTask" => "Existing FSx import, export or release execution metadata is not a data repository association definition; no pinned CFN type.",
        "AWS::ApiOnly::EMRNotebookExecution" => "EMR notebook execution summary is distinct from notebook source and has no pinned CFN type.",
        "AWS::ApiOnly::DataExchangeRevision" => "Published dataset revision metadata is distinct from revision assets and has no pinned CFN type; asset specification download URLs are excluded.",
        "AWS::ApiOnly::ECRImage" => "Private ECR digest summary keyed by registry, repository and digest is distinct from image layers or manifests and has no pinned CFN type.",
        "AWS::ApiOnly::ECRPublicImage" => "Public ECR digest summary keyed by registry, repository and digest is distinct from image layers or manifests and has no pinned CFN type.",
        "AWS::ApiOnly::DetectiveInvitation" => "Detective graph invitation access metadata keyed by graph ARN and account is not a graph definition and has no pinned CFN type.",
        "AWS::ApiOnly::DetectiveOrganizationAdministrator" => "Detective delegated administrator account registration is distinct from a graph or Organizations account and has no pinned CFN type.",
        "AWS::ApiOnly::DirectConnectGatewayAssociationProposal" => "Global Direct Connect gateway association proposal is not an accepted gateway association and has no pinned CFN type.",
        "AWS::ApiOnly::DirectConnectGatewayAttachment" => "Direct Connect gateway-to-virtual-interface attachment is distinct from an EC2 transit gateway VPC attachment and has no pinned CFN type.",
        "AWS::ApiOnly::EndUserMessagingJob" => "Asynchronous End User Messaging brand-synchronization job summary is distinct from message content and has no pinned CFN type.",
        "AWS::ApiOnly::DSQLStream" => "DSQL cluster change-stream metadata has its own stream ARN and is distinct from a DSQL cluster; no pinned CFN stream type.",
        "AWS::ApiOnly::EMRServerlessJobRun" => "Existing EMR Serverless job-run summary is distinct from an application and excludes executable driver or command content; no pinned CFN job-run type.",
        "AWS::ApiOnly::EMRServerlessSession" => "Existing EMR Serverless session summary has its own ARN and is distinct from an application or executable session content; no pinned CFN session type.",
        "AWS::ApiOnly::DetectiveGraphMembership" => "Graph and account identify Detective membership, including enabled organization accounts; this union is not the invitation-only AWS::Detective::MemberInvitation resource.",
        "AWS::ApiOnly::DRSRecoveryPlanStep" => "DRS recovery-plan step has its own ARN and is distinct from the containing recovery plan; no pinned CFN step type.",
        "AWS::ApiOnly::DRSRecoveryPlanExecutionStep" => "DRS recovery-plan execution-step status has its own ARN and is distinct from a plan step definition; no pinned CFN execution-step type.",
    ],
    operations: operation_rows![
        "dataexchange" => {
            "ListEventActions" => "AWS::ApiOnly::DataExchangeEventAction",
        },
        "directory-service" => {
            "DescribeEventTopics" => "AWS::ApiOnly::DirectoryServiceEventTopicSubscription",
        },
        "elasticache" => {
            "DescribeReservedCacheNodes" => "AWS::ApiOnly::ElastiCacheReservedCacheNode",
        },
        "elasticsearch-service" => {
            "DescribeReservedElasticsearchInstances" => "AWS::ApiOnly::ElasticsearchReservedInstance",
        },
        "frauddetector" => {
            "GetBatchImportJobs" => "AWS::ApiOnly::FraudDetectorBatchImportJob",
            "GetBatchPredictionJobs" => "AWS::ApiOnly::FraudDetectorBatchPredictionJob",
        },
        "fsx" => {
            "DescribeDataRepositoryTasks" => "AWS::ApiOnly::FSxDataRepositoryTask",
        },
        "emr" => {
            "ListNotebookExecutions" => "AWS::ApiOnly::EMRNotebookExecution",
            "ListStudioSessionMappings" => "AWS::EMR::StudioSessionMapping",
        },
        "dataexchange" => {
            "ListDataSetRevisions" => "AWS::ApiOnly::DataExchangeRevision",
        },
        "ecr" => {
            "DescribeImages" => "AWS::ApiOnly::ECRImage",
        },
        "ecr-public" => {
            "DescribeImages" => "AWS::ApiOnly::ECRPublicImage",
        },
        "detective" => {
            "ListInvitations" => "AWS::ApiOnly::DetectiveInvitation",
            "ListOrganizationAdminAccounts" => "AWS::ApiOnly::DetectiveOrganizationAdministrator",
        },
        "direct-connect" => {
            "DescribeDirectConnectGatewayAssociationProposals" => "AWS::ApiOnly::DirectConnectGatewayAssociationProposal",
            "DescribeDirectConnectGatewayAssociations" => "AWS::DirectConnect::DirectConnectGatewayAssociation",
            "DescribeDirectConnectGatewayAttachments" => "AWS::ApiOnly::DirectConnectGatewayAttachment",
        },
        "endusermessaging" => {
            "ListJobs" => "AWS::ApiOnly::EndUserMessagingJob",
        },
        "dsql" => {
            "ListStreams" => "AWS::ApiOnly::DSQLStream",
        },
        "emr-serverless" => {
            "ListJobRuns" => "AWS::ApiOnly::EMRServerlessJobRun",
            "ListSessions" => "AWS::ApiOnly::EMRServerlessSession",
        },
        "detective" => {
            "ListMembers" => "AWS::ApiOnly::DetectiveGraphMembership",
        },
        "fms" => {
            "ListAppsLists" => "AWS::FMS::ApplicationsList",
            "ListProtocolsLists" => "AWS::FMS::ProtocolsList",
        },
        "drs" => {
            "ListRecoveryPlanSteps" => "AWS::ApiOnly::DRSRecoveryPlanStep",
            "ListRecoveryPlanExecutionSteps" => "AWS::ApiOnly::DRSRecoveryPlanExecutionStep",
        },
    ],
    relations: relation_rows![
        selected_account_region => "AWS::ApiOnly::DSQLStream" => "clusterIdentifier" => "AWS::DSQL::Cluster" => "identifier" => "IN_CLUSTER",
        selected_account_region => "AWS::ApiOnly::EMRServerlessJobRun" => "applicationId" => "AWS::EMRServerless::Application" => "id" => "IN_APPLICATION",
        selected_account_region => "AWS::ApiOnly::EMRServerlessSession" => "applicationId" => "AWS::EMRServerless::Application" => "id" => "IN_APPLICATION",
        selected_account_region => "AWS::ApiOnly::DetectiveGraphMembership" => "GraphArn" => "AWS::Detective::Graph" => "Arn" => "MEMBER_OF",
        selected_account => "AWS::ApiOnly::EMRServerlessJobRun" => "executionRole" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
        selected_account => "AWS::ApiOnly::EMRServerlessSession" => "executionRoleArn" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
    ],
    ..super::super::EMPTY
};
