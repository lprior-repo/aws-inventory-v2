use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    IoT => [Authorizer, CACertificate, Certificate, CertificateProvider, Command, FleetMetric,
        MitigationAction, JobTemplate, SoftwarePackage, SoftwarePackageVersion,
        ProvisioningTemplate, ScheduledAudit, Stream, TopicRule, OTAUpdate, Job],
];

pub(super) const API: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::IoTPolicyVersion" => "Pinned registry has no policy-version kind; metadata version is qualified by the actual bound local policy name, not a second Policy row.",
    "AWS::ApiOnly::IoTAuditSuppression" => "Pinned registry has no Device Defender audit suppression kind. A suppression belongs to the account and is identified by checkName plus the canonical typed resourceIdentifier structure, never by its referenced resource ARN alone.",
    "AWS::ApiOnly::IoTProvisioningTemplateVersion" => "Pinned CFN registry has no provisioning-template version kind. The integer version identifier is qualified by its actual bound account-owned template name; no template document is read.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "iot" => {
        IoT::Authorizer => [ListAuthorizers],
        IoT::CACertificate => [ListCACertificates],
        IoT::Certificate => [ListCertificates, ListCertificatesByCA, ListOutgoingCertificates],
        IoT::CertificateProvider => [ListCertificateProviders, DescribeCertificateProvider],
        IoT::Command => [ListCommands],
        IoT::FleetMetric => [ListFleetMetrics],
        IoT::MitigationAction => [ListMitigationActions],
        IoT::JobTemplate => [ListJobTemplates],
        IoT::SoftwarePackage => [ListPackages],
        IoT::SoftwarePackageVersion => [ListPackageVersions],
        IoT::ProvisioningTemplate => [ListProvisioningTemplates],
        IoT::ScheduledAudit => [ListScheduledAudits],
        IoT::Stream => [ListStreams],
        IoT::TopicRule => [ListTopicRules],
        IoT::OTAUpdate => [ListOTAUpdates],
        IoT::Job => [ListJobs],
        ApiOnly::IoTPolicyVersion => [ListPolicyVersions],
        ApiOnly::IoTProvisioningTemplateVersion => [ListProvisioningTemplateVersions],
        ApiOnly::IoTAuditSuppression => [ListAuditSuppressions],
        IoT::Authorizer => [DescribeAuthorizer],
        IoT::BillingGroup => [DescribeBillingGroup],
        IoT::Authorizer => [DescribeDefaultAuthorizer],
        IoT::Dimension => [DescribeDimension],
        IoT::DomainConfiguration => [DescribeDomainConfiguration],
        IoT::FleetMetric => [DescribeFleetMetric],
        IoT::MitigationAction => [DescribeMitigationAction],
        IoT::RoleAlias => [DescribeRoleAlias],
        IoT::ScheduledAudit => [DescribeScheduledAudit],
        IoT::SecurityProfile => [DescribeSecurityProfile],
        IoT::ThingGroup => [DescribeThingGroup],
    },
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = relation_rows![
    request_account_region => "AWS::IoT::SoftwarePackageVersion" => "packageName" => "AWS::IoT::SoftwarePackage" => "packageName" => "VERSION_OF",
    request_account_region => "AWS::ApiOnly::IoTPolicyVersion" => "policyName" => "AWS::IoT::Policy" => "policyName" => "VERSION_OF",
    request_account_region => "AWS::ApiOnly::IoTProvisioningTemplateVersion" => "templateName" => "AWS::IoT::ProvisioningTemplate" => "templateName" => "VERSION_OF",
];
