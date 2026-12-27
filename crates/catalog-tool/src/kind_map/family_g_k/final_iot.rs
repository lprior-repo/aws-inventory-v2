use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::IoT::Authorizer"),
    CfnMapping::canonical("AWS::IoT::CACertificate"),
    CfnMapping::canonical("AWS::IoT::Certificate"),
    CfnMapping::canonical("AWS::IoT::CertificateProvider"),
    CfnMapping::canonical("AWS::IoT::Command"),
    CfnMapping::canonical("AWS::IoT::FleetMetric"),
    CfnMapping::canonical("AWS::IoT::MitigationAction"),
    CfnMapping::canonical("AWS::IoT::JobTemplate"),
    CfnMapping::canonical("AWS::IoT::SoftwarePackage"),
    CfnMapping::canonical("AWS::IoT::SoftwarePackageVersion"),
    CfnMapping::canonical("AWS::IoT::ProvisioningTemplate"),
    CfnMapping::canonical("AWS::IoT::ScheduledAudit"),
    CfnMapping::canonical("AWS::IoT::Stream"),
    CfnMapping::canonical("AWS::IoT::TopicRule"),
    CfnMapping::canonical("AWS::IoT::OTAUpdate"),
    CfnMapping::canonical("AWS::IoT::Job"),
];

pub(super) const API: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::IoTPolicyVersion" => "Pinned registry has no policy-version kind; metadata version is qualified by the actual bound local policy name, not a second Policy row.",
    "AWS::ApiOnly::IoTAuditSuppression" => "Pinned registry has no Device Defender audit suppression kind. A suppression belongs to the account and is identified by checkName plus the canonical typed resourceIdentifier structure, never by its referenced resource ARN alone.",
    "AWS::ApiOnly::IoTProvisioningTemplateVersion" => "Pinned CFN registry has no provisioning-template version kind. The integer version identifier is qualified by its actual bound account-owned template name; no template document is read.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "iot" => {
        "ListAuthorizers" => "AWS::IoT::Authorizer",
        "ListCACertificates" => "AWS::IoT::CACertificate",
        "ListCertificates" => "AWS::IoT::Certificate",
        "ListCertificatesByCA" => "AWS::IoT::Certificate",
        "ListOutgoingCertificates" => "AWS::IoT::Certificate",
        "ListCertificateProviders" => "AWS::IoT::CertificateProvider",
        "DescribeCertificateProvider" => "AWS::IoT::CertificateProvider",
        "ListCommands" => "AWS::IoT::Command",
        "ListFleetMetrics" => "AWS::IoT::FleetMetric",
        "ListMitigationActions" => "AWS::IoT::MitigationAction",
        "ListJobTemplates" => "AWS::IoT::JobTemplate",
        "ListPackages" => "AWS::IoT::SoftwarePackage",
        "ListPackageVersions" => "AWS::IoT::SoftwarePackageVersion",
        "ListProvisioningTemplates" => "AWS::IoT::ProvisioningTemplate",
        "ListScheduledAudits" => "AWS::IoT::ScheduledAudit",
        "ListStreams" => "AWS::IoT::Stream",
        "ListTopicRules" => "AWS::IoT::TopicRule",
        "ListOTAUpdates" => "AWS::IoT::OTAUpdate",
        "ListJobs" => "AWS::IoT::Job",
        "ListPolicyVersions" => "AWS::ApiOnly::IoTPolicyVersion",
        "ListProvisioningTemplateVersions" => "AWS::ApiOnly::IoTProvisioningTemplateVersion",
        "ListAuditSuppressions" => "AWS::ApiOnly::IoTAuditSuppression",
        "DescribeAuthorizer" => "AWS::IoT::Authorizer",
        "DescribeBillingGroup" => "AWS::IoT::BillingGroup",
        "DescribeDefaultAuthorizer" => "AWS::IoT::Authorizer",
        "DescribeDimension" => "AWS::IoT::Dimension",
        "DescribeDomainConfiguration" => "AWS::IoT::DomainConfiguration",
        "DescribeFleetMetric" => "AWS::IoT::FleetMetric",
        "DescribeMitigationAction" => "AWS::IoT::MitigationAction",
        "DescribeRoleAlias" => "AWS::IoT::RoleAlias",
        "DescribeScheduledAudit" => "AWS::IoT::ScheduledAudit",
        "DescribeSecurityProfile" => "AWS::IoT::SecurityProfile",
        "DescribeThingGroup" => "AWS::IoT::ThingGroup",
    },
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = relation_rows![
    request_account_region => "AWS::IoT::SoftwarePackageVersion" => "packageName" => "AWS::IoT::SoftwarePackage" => "packageName" => "VERSION_OF",
    request_account_region => "AWS::ApiOnly::IoTPolicyVersion" => "policyName" => "AWS::IoT::Policy" => "policyName" => "VERSION_OF",
    request_account_region => "AWS::ApiOnly::IoTProvisioningTemplateVersion" => "templateName" => "AWS::IoT::ProvisioningTemplate" => "templateName" => "VERSION_OF",
];
