use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "sso-admin" => {
        "ListTrustedTokenIssuers" => "AWS::ApiOnly::SSOTrustedTokenIssuer",
    },
    "storage-gateway" => {
        "ListGateways" => "AWS::ApiOnly::StorageGateway",
        "ListFileShares" => "AWS::ApiOnly::StorageGatewayFileShare",
        "ListFileSystemAssociations" => "AWS::ApiOnly::StorageGatewayFileSystemAssociation",
        "ListTapePools" => "AWS::ApiOnly::StorageGatewayTapePool",
        "ListTapes" => "AWS::ApiOnly::StorageGatewayTape",
        "ListVolumes" => "AWS::ApiOnly::StorageGatewayVolume",
        "DescribeTapeArchives" => "AWS::ApiOnly::StorageGatewayTape",
        "ListAutomaticTapeCreationPolicies" => "AWS::ApiOnly::StorageGatewayAutomaticTapePolicy",
        "ListCacheReports" => "AWS::ApiOnly::StorageGatewayCacheReport",
    },
    "supplychain" => {
        "ListInstances" => "AWS::ApiOnly::SupplyChainInstance",
        "ListDataLakeNamespaces" => "AWS::ApiOnly::SupplyChainDataLakeNamespace",
        "ListDataLakeDatasets" => "AWS::ApiOnly::SupplyChainDataLakeDataset",
    },
    "support-app" => {
        "ListSlackChannelConfigurations" => "AWS::SupportApp::SlackChannelConfiguration",
        "ListSlackWorkspaceConfigurations" => "AWS::SupportApp::SlackWorkspaceConfiguration",
    },
    "synthetics" => {
        "ListGroups" => "AWS::Synthetics::Group",
    },
    "route-53-domains" => {
        "ListDomains" => "AWS::ApiOnly::Route53Domain",
    },
    "route53-recovery-readiness" => {
        "ListCells" => "AWS::Route53RecoveryReadiness::Cell",
        "GetCell" => "AWS::Route53RecoveryReadiness::Cell",
        "ListReadinessChecks" => "AWS::Route53RecoveryReadiness::ReadinessCheck",
        "GetReadinessCheck" => "AWS::Route53RecoveryReadiness::ReadinessCheck",
        "ListRecoveryGroups" => "AWS::Route53RecoveryReadiness::RecoveryGroup",
        "GetRecoveryGroup" => "AWS::Route53RecoveryReadiness::RecoveryGroup",
        "ListResourceSets" => "AWS::Route53RecoveryReadiness::ResourceSet",
        "GetResourceSet" => "AWS::Route53RecoveryReadiness::ResourceSet",
    },
    "s3-control" => {
        "ListMultiRegionAccessPoints" => "AWS::S3::MultiRegionAccessPoint",
        "ListAccessPointsForDirectoryBuckets" => "AWS::S3::AccessPoint",
    },
    "sqs" => {
        "ListQueues" => "AWS::SQS::Queue",
        "GetQueueAttributes" => "AWS::SQS::Queue",
    },
    "sns" => {
        "ListSubscriptions" => "AWS::SNS::Subscription",
        "ListSubscriptionsByTopic" => "AWS::SNS::Subscription",
        "GetSubscriptionAttributes" => "AWS::SNS::Subscription",
        "GetTopicAttributes" => "AWS::SNS::Topic",
        "GetDataProtectionPolicy" => "AWS::SNS::Topic",
    },
    "route-53" => {
        "GetHostedZone" => "AWS::Route53::HostedZone",
        "GetReusableDelegationSet" => "AWS::Route53::DelegationSet",
        "ListTrafficPolicyInstancesByHostedZone" => "AWS::Route53::TrafficPolicyInstance",
    },
    "sso-admin" => {
        "ListAccountsForProvisionedPermissionSet" => "AWS::ApiOnly::SSOProvisionedAccount",
        "ListApplicationAssignments" => "AWS::ApiOnly::SSOApplicationAssignment",
        "ListApplicationAccessScopes" => "AWS::ApiOnly::SSOApplicationAccessScope",
    },
    "resiliencehubv2" => {
        "ListTests" => "AWS::ApiOnly::ResilienceHubV2Test",
        "ListInputSources" => "AWS::ApiOnly::ResilienceHubV2InputSource",
    },
    "sso-admin" => {
        "ListAccountAssignments" => "AWS::ApiOnly::SSOAccountAssignment",
        "ListApplicationAuthenticationMethods" => "AWS::ApiOnly::SSOApplicationAuthenticationMethod",
    },
    "ssm" => {
        "ListAssociationVersions" => "AWS::ApiOnly::SSMAssociationVersion",
    },
    "route-53" => {
        "ListCidrLocations" => "AWS::ApiOnly::Route53CidrLocation",
    },
    "rds" => {
        "DescribeDBParameters" => "AWS::ApiOnly::RdsDBParameter",
        "DescribeDBClusterParameters" => "AWS::ApiOnly::RdsDBClusterParameter",
    },
];
