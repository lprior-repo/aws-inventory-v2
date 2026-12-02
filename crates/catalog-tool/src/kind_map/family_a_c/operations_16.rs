use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "codeguru-security" => {
        "ListScans" => "AWS::ApiOnly::CodeGuruSecurityScan",
    },
    "codeguruprofiler" => {
        "DescribeProfilingGroup" => "AWS::CodeGuruProfiler::ProfilingGroup",
        "ListProfilingGroups" => "AWS::CodeGuruProfiler::ProfilingGroup",
    },
    "codepipeline" => {
        "ListPipelines" => "AWS::CodePipeline::Pipeline",
        "ListWebhooks" => "AWS::CodePipeline::Webhook",
    },
    "codestar-connections" => {
        "GetConnection" => "AWS::CodeStarConnections::Connection",
        "GetRepositoryLink" => "AWS::CodeStarConnections::RepositoryLink",
        "ListConnections" => "AWS::CodeStarConnections::Connection",
        "ListHosts" => "AWS::ApiOnly::CodeStarConnectionsHost",
        "ListRepositoryLinks" => "AWS::CodeStarConnections::RepositoryLink",
    },
    "codestar-notifications" => {
        "DescribeNotificationRule" => "AWS::CodeStarNotifications::NotificationRule",
        "ListNotificationRules" => "AWS::CodeStarNotifications::NotificationRule",
    },
    "cognito-identity-provider" => {
        "ListUserPoolClients" => "AWS::Cognito::UserPoolClient",
        "ListUserPools" => "AWS::Cognito::UserPool",
        "ListCIMDPolicies" => "AWS::ApiOnly::CognitoCIMDPolicy",
        "ListClientMetadataURLs" => "AWS::ApiOnly::CognitoClientMetadataURL",
        "ListPointInTimeRecoveries" => "AWS::ApiOnly::CognitoPointInTimeRecovery",
    },
    "cognito-identity" => {
        "DescribeIdentityPool" => "AWS::Cognito::IdentityPool",
        "ListIdentityPools" => "AWS::Cognito::IdentityPool",
    },
    "cognito-sync" => {
        "ListIdentityPoolUsage" => "AWS::ApiOnly::CognitoSyncIdentityPoolUsage",
    },
    "comprehend" => {
        "ListDatasets" => "AWS::ApiOnly::ComprehendDataset",
        "ListDocumentClassificationJobs" => "AWS::ApiOnly::ComprehendDocumentClassificationJob",
        "ListDocumentClassifiers" => "AWS::Comprehend::DocumentClassifier",
    },
];
