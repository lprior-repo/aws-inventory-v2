use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::Wisdom::AssistantAssociation" => "assistantArn" => "AWS::Wisdom::Assistant" => "assistantArn" => "FOR_ASSISTANT",
    selected_account_region => "AWS::Wisdom::AssistantAssociation" => "associationData.knowledgeBaseAssociation.knowledgeBaseArn" => "AWS::Wisdom::KnowledgeBase" => "knowledgeBaseArn" => "USES_KNOWLEDGE_BASE",
    selected_account_region => "AWS::ApiOnly::RedshiftSnapshot" => "ClusterIdentifier" => "AWS::Redshift::Cluster" => "ClusterIdentifier" => "SNAPSHOT_OF",
    selected_account_region => "AWS::Route53Profiles::ProfileAssociation" => "ProfileId" => "AWS::Route53Profiles::Profile" => "Id" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Profiles::ProfileAssociation" => "ResourceId" => "AWS::EC2::VPC" => "VpcId" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::ResolverRule" => "ResolverEndpointId" => "AWS::Route53Resolver::ResolverEndpoint" => "Id" => "USES_ENDPOINT",
    selected_account_region => "AWS::Route53Resolver::ResolverRuleAssociation" => "ResolverRuleId" => "AWS::Route53Resolver::ResolverRule" => "Id" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::ResolverRuleAssociation" => "VPCId" => "AWS::EC2::VPC" => "VpcId" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation" => "ResolverQueryLogConfigId" => "AWS::Route53Resolver::ResolverQueryLoggingConfig" => "Id" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation" => "ResourceId" => "AWS::EC2::VPC" => "VpcId" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::FirewallRuleGroupAssociation" => "FirewallRuleGroupId" => "AWS::Route53Resolver::FirewallRuleGroup" => "Id" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::Route53Resolver::FirewallRuleGroupAssociation" => "VpcId" => "AWS::EC2::VPC" => "VpcId" => "ASSOCIATED_WITH",
    selected_account_region => "AWS::SageMaker::Device" => "DeviceFleetName" => "AWS::SageMaker::DeviceFleet" => "DeviceFleetName" => "MEMBER_OF",
    selected_account_region => "AWS::SageMaker::ModelPackage" => "ModelPackageGroupName" => "AWS::SageMaker::ModelPackageGroup" => "ModelPackageGroupName" => "MEMBER_OF",
    selected_account => "AWS::S3::AccessGrantsLocation" => "IAMRoleArn" => "AWS::IAM::Role" => "Arn" => "ASSUMES_ROLE",
];
