use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, MappingSource, OperationMapping, ParentRelationMapping,
    RelationMapping,
};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: CFN,
    api_only: API,
    operations: OPERATIONS,
    relations: RELATIONS,
    parent_relations: PARENTS,
    ..super::super::EMPTY
};

const PARENTS: &[ParentRelationMapping<'static>] = &[ParentRelationMapping {
    source_kind: "AWS::QBusiness::DataSource",
    target_kinds: &["AWS::QBusiness::Index"],
    relation: "FOR_INDEX",
    scope: "account_region",
}];

const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::QBusiness::Index"),
    CfnMapping::canonical("AWS::QBusiness::Plugin"),
    CfnMapping::canonical("AWS::QBusiness::WebExperience"),
    CfnMapping::canonical("AWS::QBusiness::DataSource"),
    CfnMapping::canonical("AWS::QuickSight::ActionConnector"),
    CfnMapping::canonical("AWS::QuickSight::Agent"),
    CfnMapping::canonical("AWS::QuickSight::ApprovalPolicy"),
    CfnMapping::canonical("AWS::QuickSight::Brand"),
    CfnMapping::canonical("AWS::QuickSight::DLPSetting"),
    CfnMapping::canonical("AWS::QuickSight::Flow"),
    CfnMapping::canonical("AWS::QuickSight::LimitsProfile"),
    CfnMapping::canonical("AWS::QuickSight::OAuthClientApplication"),
    CfnMapping::canonical("AWS::QuickSight::Space"),
    CfnMapping::canonical("AWS::QuickSight::Template"),
    CfnMapping::canonical("AWS::QuickSight::Topic"),
    CfnMapping::canonical("AWS::QuickSight::TopicV2"),
    CfnMapping::canonical("AWS::QuickSight::Group"),
    CfnMapping::canonical("AWS::QuickSight::RefreshSchedule"),
    CfnMapping::canonical("AWS::RAM::Permission"),
    CfnMapping::canonical("AWS::Rbin::Rule"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::GlobalResolver"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::AccessSource"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::FirewallDomainList"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::HostedZoneAssociation"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::DnsView"),
    CfnMapping::canonical("AWS::Route53GlobalResolver::FirewallRule"),
    CfnMapping::canonical("AWS::Route53RecoveryControl::SafetyRule"),
    CfnMapping::canonical("AWS::S3Files::AccessPoint"),
    CfnMapping::canonical("AWS::S3Files::FileSystem"),
    CfnMapping::canonical("AWS::S3Files::MountTarget"),
    CfnMapping::canonical("AWS::SageMaker::ImageVersion"),
    CfnMapping::canonical("AWS::SES::EmailIdentityCertificate"),
    CfnMapping::canonical("AWS::SSM::Document"),
    CfnMapping::canonical("AWS::SSM::MaintenanceWindowTarget"),
    CfnMapping::canonical("AWS::SSM::MaintenanceWindowTask"),
    CfnMapping::canonical("AWS::Wisdom::AIPrompt"),
    CfnMapping::canonical("AWS::Wisdom::AIPromptVersion"),
    CfnMapping::canonical("AWS::S3Tables::Namespace"),
    CfnMapping::canonical("AWS::SecurityLake::DataLake"),
    CfnMapping::canonical("AWS::ServiceCatalog::PortfolioPrincipalAssociation"),
    CfnMapping::canonical("AWS::ServiceCatalog::LaunchRoleConstraint"),
    CfnMapping::canonical("AWS::ServiceCatalog::LaunchNotificationConstraint"),
    CfnMapping::canonical("AWS::ServiceCatalog::ResourceUpdateConstraint"),
    CfnMapping::canonical("AWS::ServiceCatalog::StackSetConstraint"),
    CfnMapping::canonical("AWS::ServiceCatalog::LaunchTemplateConstraint"),
];

const API: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::QuickSightApp" => "Pinned QuickSight ListApps returns account-owned AppId/Arn/name/visibility/timestamps, not application contents. No App CFN type exists in the pinned catalog.",
    "AWS::ApiOnly::SWFDomain" => "SWF registered or deprecated account-owned domain metadata; returned ARN identifies the domain. No SWF domain CFN type exists in the pinned catalog.",
    "AWS::ApiOnly::SWFActivityType" => "SWF registered or deprecated activity type identified by bound domain plus type name/version; not an execution or activity payload.",
    "AWS::ApiOnly::SWFWorkflowType" => "SWF registered or deprecated workflow type identified by bound domain plus type name/version; not an execution or workflow history.",
];

const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "quicksight" => {
        "ListActionConnectors" => "AWS::QuickSight::ActionConnector",
        "ListAgents" => "AWS::QuickSight::Agent",
        "ListApps" => "AWS::ApiOnly::QuickSightApp",
        "ListBrands" => "AWS::QuickSight::Brand",
        "ListDlpSettings" => "AWS::QuickSight::DLPSetting",
        "ListFlows" => "AWS::QuickSight::Flow",
        "ListLimitsProfiles" => "AWS::QuickSight::LimitsProfile",
        "ListOAuthClientApplications" => "AWS::QuickSight::OAuthClientApplication",
        "ListSpaces" => "AWS::QuickSight::Space",
        "ListTemplates" => "AWS::QuickSight::Template",
        "ListTopics" => "AWS::QuickSight::Topic",
        "ListTopicsV2" => "AWS::QuickSight::TopicV2",
        "ListGroups" => "AWS::QuickSight::Group",
        "ListRefreshSchedules" => "AWS::QuickSight::RefreshSchedule",
    },
    "qbusiness" => {
        "ListIndices" => "AWS::QBusiness::Index",
        "ListPlugins" => "AWS::QBusiness::Plugin",
        "ListWebExperiences" => "AWS::QBusiness::WebExperience",
        "ListDataSources" => "AWS::QBusiness::DataSource",
    },
    "swf" => {
        "ListDomains" => "AWS::ApiOnly::SWFDomain",
        "ListActivityTypes" => "AWS::ApiOnly::SWFActivityType",
        "ListWorkflowTypes" => "AWS::ApiOnly::SWFWorkflowType",
    },
    "route53globalresolver" => {
        "ListGlobalResolvers" => "AWS::Route53GlobalResolver::GlobalResolver",
        "ListAccessSources" => "AWS::Route53GlobalResolver::AccessSource",
        "ListFirewallDomainLists" => "AWS::Route53GlobalResolver::FirewallDomainList",
        "ListHostedZoneAssociations" => "AWS::Route53GlobalResolver::HostedZoneAssociation",
        "ListDNSViews" => "AWS::Route53GlobalResolver::DnsView",
        "ListFirewallRules" => "AWS::Route53GlobalResolver::FirewallRule",
    },
    "rbin" => {
        "ListRules" => "AWS::Rbin::Rule",
    },
    "ssm" => {
        "ListDocuments" => "AWS::SSM::Document",
        "DescribeMaintenanceWindowTargets" => "AWS::SSM::MaintenanceWindowTarget",
        "DescribeMaintenanceWindowTasks" => "AWS::SSM::MaintenanceWindowTask",
    },
    "s3files" => {
        "ListAccessPoints" => "AWS::S3Files::AccessPoint",
    },
    "sagemaker" => {
        "ListImageVersions" => "AWS::SageMaker::ImageVersion",
    },
    "sesv2" => {
        "ListEmailIdentityCertificates" => "AWS::SES::EmailIdentityCertificate",
    },
    "ram" => {
        "ListPermissions" => "AWS::RAM::Permission",
    },
    "route53-recovery-control-config" => {
        "ListSafetyRules" => "AWS::Route53RecoveryControl::SafetyRule",
    },
    "qconnect" => {
        "ListAIPrompts" => "AWS::Wisdom::AIPrompt",
        "ListAIPromptVersions" => "AWS::Wisdom::AIPromptVersion",
    },
    "s3tables" => {
        "ListNamespaces" => "AWS::S3Tables::Namespace",
    },
    "securitylake" => {
        "ListDataLakes" => "AWS::SecurityLake::DataLake",
    },
    "service-catalog" => {
        "ListPrincipalsForPortfolio" => "AWS::ServiceCatalog::PortfolioPrincipalAssociation",
        "ListConstraintsForPortfolio" => "AWS::ServiceCatalog::LaunchRoleConstraint",
    },
];

const RELATIONS: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::SageMaker::ImageVersion" => "ImageArn" => "AWS::SageMaker::Image" => "ImageArn" => "VERSION_OF",
    selected_account_region => "AWS::SES::EmailIdentityCertificate" => "CertificateArn" => "AWS::CertificateManager::Certificate" => "CertificateArn" => "USES_CERTIFICATE",
    selected_account_region => "AWS::Wisdom::AIPromptVersion" => "aiPromptSummary.aiPromptArn" => "AWS::Wisdom::AIPrompt" => "aiPromptArn" => "VERSION_OF",
    selected_account => "AWS::Route53GlobalResolver::AccessSource" => "dnsViewId" => "AWS::Route53GlobalResolver::DnsView" => "id" => "FOR_DNS_VIEW",
    selected_account => "AWS::Route53GlobalResolver::FirewallDomainList" => "globalResolverId" => "AWS::Route53GlobalResolver::GlobalResolver" => "id" => "FOR_GLOBAL_RESOLVER",
    selected_account => "AWS::Route53GlobalResolver::FirewallRule" => "firewallDomainListId" => "AWS::Route53GlobalResolver::FirewallDomainList" => "id" => "USES_DOMAIN_LIST",
    request_account_region => "AWS::QBusiness::Index" => "applicationId" => "AWS::QBusiness::Application" => "applicationId" => "FOR_APPLICATION",
    request_account_region => "AWS::QBusiness::Plugin" => "applicationId" => "AWS::QBusiness::Application" => "applicationId" => "FOR_APPLICATION",
    request_account_region => "AWS::QBusiness::WebExperience" => "applicationId" => "AWS::QBusiness::Application" => "applicationId" => "FOR_APPLICATION",
    request_account_region => "AWS::QBusiness::DataSource" => "applicationId" => "AWS::QBusiness::Application" => "applicationId" => "FOR_APPLICATION",
    request_account_region => "AWS::ApiOnly::SWFActivityType" => "domain" => "AWS::ApiOnly::SWFDomain" => "name" => "REGISTERED_IN",
    request_account_region => "AWS::ApiOnly::SWFWorkflowType" => "domain" => "AWS::ApiOnly::SWFDomain" => "name" => "REGISTERED_IN",
    request_account_region => "AWS::S3Files::AccessPoint" => "fileSystemId" => "AWS::S3Files::FileSystem" => "fileSystemArn" => "FOR_FILE_SYSTEM",
    request_account_region => "AWS::SES::EmailIdentityCertificate" => "EmailIdentity" => "AWS::SES::EmailIdentity" => "IdentityName" => "FOR_EMAIL_IDENTITY",
    request_account_region => "AWS::SSM::MaintenanceWindowTarget" => "WindowId" => "AWS::SSM::MaintenanceWindow" => "WindowId" => "FOR_WINDOW",
    request_account_region => "AWS::SSM::MaintenanceWindowTask" => "WindowId" => "AWS::SSM::MaintenanceWindow" => "WindowId" => "FOR_WINDOW",
    request_account_region => "AWS::QuickSight::Group" => "Namespace" => "AWS::ApiOnly::QuickSightNamespace" => "Name" => "IN_NAMESPACE",
    request_account_region => "AWS::QuickSight::RefreshSchedule" => "DataSetId" => "AWS::QuickSight::DataSet" => "DataSetId" => "FOR_DATASET",
    request_account_region => "AWS::Route53RecoveryControl::SafetyRule" => "ControlPanelArn" => "AWS::Route53RecoveryControl::ControlPanel" => "ControlPanelArn" => "FOR_CONTROL_PANEL",
    request_account_region => "AWS::S3Tables::Namespace" => "tableBucketARN" => "AWS::S3Tables::TableBucket" => "arn" => "IN_TABLE_BUCKET",
    request_account_region => "AWS::Wisdom::AIPrompt" => "assistantId" => "AWS::Wisdom::Assistant" => "assistantId" => "FOR_ASSISTANT",
    request_account_region => "AWS::ServiceCatalog::PortfolioPrincipalAssociation" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account_region => "AWS::ServiceCatalog::LaunchRoleConstraint" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account_region => "AWS::ServiceCatalog::LaunchNotificationConstraint" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account_region => "AWS::ServiceCatalog::ResourceUpdateConstraint" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account_region => "AWS::ServiceCatalog::StackSetConstraint" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account_region => "AWS::ServiceCatalog::LaunchTemplateConstraint" => "PortfolioId" => "AWS::ServiceCatalog::Portfolio" => "Id" => "FOR_PORTFOLIO",
    request_account => "AWS::Route53GlobalResolver::DnsView" => "globalResolverId" => "AWS::Route53GlobalResolver::GlobalResolver" => "id" => "FOR_GLOBAL_RESOLVER",
    request_account => "AWS::Route53GlobalResolver::FirewallRule" => "dnsViewId" => "AWS::Route53GlobalResolver::DnsView" => "id" => "FOR_DNS_VIEW",
];
