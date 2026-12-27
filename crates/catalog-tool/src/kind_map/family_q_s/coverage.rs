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

const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    QBusiness => [Index, Plugin, WebExperience, DataSource],
    QuickSight => [ActionConnector, Agent, ApprovalPolicy, Brand, DLPSetting, Flow,
        LimitsProfile, OAuthClientApplication, Space, Template, Topic, TopicV2, Group,
        RefreshSchedule],
    RAM => [Permission],
    Rbin => [Rule],
    Route53GlobalResolver => [GlobalResolver, AccessSource, FirewallDomainList,
        HostedZoneAssociation, DnsView, FirewallRule],
    Route53RecoveryControl => [SafetyRule],
    S3Files => [AccessPoint, FileSystem, MountTarget],
    SageMaker => [ImageVersion],
    SES => [EmailIdentityCertificate],
    SSM => [Document, MaintenanceWindowTarget, MaintenanceWindowTask],
    Wisdom => [AIPrompt, AIPromptVersion],
    S3Tables => [Namespace],
    SecurityLake => [DataLake],
    ServiceCatalog => [PortfolioPrincipalAssociation, LaunchRoleConstraint,
        LaunchNotificationConstraint, ResourceUpdateConstraint, StackSetConstraint,
        LaunchTemplateConstraint],
];

const API: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::QuickSightApp" => "Pinned QuickSight ListApps returns account-owned AppId/Arn/name/visibility/timestamps, not application contents. No App CFN type exists in the pinned catalog.",
    "AWS::ApiOnly::SWFDomain" => "SWF registered or deprecated account-owned domain metadata; returned ARN identifies the domain. No SWF domain CFN type exists in the pinned catalog.",
    "AWS::ApiOnly::SWFActivityType" => "SWF registered or deprecated activity type identified by bound domain plus type name/version; not an execution or activity payload.",
    "AWS::ApiOnly::SWFWorkflowType" => "SWF registered or deprecated workflow type identified by bound domain plus type name/version; not an execution or workflow history.",
];

const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "quicksight" => {
        QuickSight::ActionConnector => [ListActionConnectors],
        QuickSight::Agent => [ListAgents],
        ApiOnly::QuickSightApp => [ListApps],
        QuickSight::Brand => [ListBrands],
        QuickSight::DLPSetting => [ListDlpSettings],
        QuickSight::Flow => [ListFlows],
        QuickSight::LimitsProfile => [ListLimitsProfiles],
        QuickSight::OAuthClientApplication => [ListOAuthClientApplications],
        QuickSight::Space => [ListSpaces],
        QuickSight::Template => [ListTemplates],
        QuickSight::Topic => [ListTopics],
        QuickSight::TopicV2 => [ListTopicsV2],
        QuickSight::Group => [ListGroups],
        QuickSight::RefreshSchedule => [ListRefreshSchedules],
    },
    "qbusiness" => {
        QBusiness::Index => [ListIndices],
        QBusiness::Plugin => [ListPlugins],
        QBusiness::WebExperience => [ListWebExperiences],
        QBusiness::DataSource => [ListDataSources],
    },
    "swf" => {
        ApiOnly::SWFDomain => [ListDomains],
        ApiOnly::SWFActivityType => [ListActivityTypes],
        ApiOnly::SWFWorkflowType => [ListWorkflowTypes],
    },
    "route53globalresolver" => {
        Route53GlobalResolver::GlobalResolver => [ListGlobalResolvers],
        Route53GlobalResolver::AccessSource => [ListAccessSources],
        Route53GlobalResolver::FirewallDomainList => [ListFirewallDomainLists],
        Route53GlobalResolver::HostedZoneAssociation => [ListHostedZoneAssociations],
        Route53GlobalResolver::DnsView => [ListDNSViews],
        Route53GlobalResolver::FirewallRule => [ListFirewallRules],
    },
    "rbin" => { Rbin::Rule => [ListRules] },
    "ssm" => {
        SSM::Document => [ListDocuments],
        SSM::MaintenanceWindowTarget => [DescribeMaintenanceWindowTargets],
        SSM::MaintenanceWindowTask => [DescribeMaintenanceWindowTasks],
    },
    "s3files" => { S3Files::AccessPoint => [ListAccessPoints] },
    "sagemaker" => { SageMaker::ImageVersion => [ListImageVersions] },
    "sesv2" => { SES::EmailIdentityCertificate => [ListEmailIdentityCertificates] },
    "ram" => { RAM::Permission => [ListPermissions] },
    "route53-recovery-control-config" => {
        Route53RecoveryControl::SafetyRule => [ListSafetyRules],
    },
    "qconnect" => {
        Wisdom::AIPrompt => [ListAIPrompts],
        Wisdom::AIPromptVersion => [ListAIPromptVersions],
    },
    "s3tables" => { S3Tables::Namespace => [ListNamespaces] },
    "securitylake" => { SecurityLake::DataLake => [ListDataLakes] },
    "service-catalog" => {
        ServiceCatalog::PortfolioPrincipalAssociation => [ListPrincipalsForPortfolio],
        ServiceCatalog::LaunchRoleConstraint => [ListConstraintsForPortfolio],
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
