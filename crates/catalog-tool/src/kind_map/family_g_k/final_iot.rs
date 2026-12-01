use crate::kind_map::source::operation;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping, RelationPath, RelationSource,
    RelationTarget,
};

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

pub(super) const API: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTPolicyVersion",
        reason: "Pinned registry has no policy-version kind; metadata version is qualified by the actual bound local policy name, not a second Policy row.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTAuditSuppression",
        reason: "Pinned registry has no Device Defender audit suppression kind. A suppression belongs to the account and is identified by checkName plus the canonical typed resourceIdentifier structure, never by its referenced resource ARN alone.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTProvisioningTemplateVersion",
        reason: "Pinned CFN registry has no provisioning-template version kind. The integer version identifier is qualified by its actual bound account-owned template name; no template document is read.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("iot", "ListAuthorizers", "AWS::IoT::Authorizer"),
    operation("iot", "ListCACertificates", "AWS::IoT::CACertificate"),
    operation("iot", "ListCertificates", "AWS::IoT::Certificate"),
    operation("iot", "ListCertificatesByCA", "AWS::IoT::Certificate"),
    operation("iot", "ListOutgoingCertificates", "AWS::IoT::Certificate"),
    operation(
        "iot",
        "ListCertificateProviders",
        "AWS::IoT::CertificateProvider",
    ),
    operation(
        "iot",
        "DescribeCertificateProvider",
        "AWS::IoT::CertificateProvider",
    ),
    operation("iot", "ListCommands", "AWS::IoT::Command"),
    operation("iot", "ListFleetMetrics", "AWS::IoT::FleetMetric"),
    operation("iot", "ListMitigationActions", "AWS::IoT::MitigationAction"),
    operation("iot", "ListJobTemplates", "AWS::IoT::JobTemplate"),
    operation("iot", "ListPackages", "AWS::IoT::SoftwarePackage"),
    operation(
        "iot",
        "ListPackageVersions",
        "AWS::IoT::SoftwarePackageVersion",
    ),
    operation(
        "iot",
        "ListProvisioningTemplates",
        "AWS::IoT::ProvisioningTemplate",
    ),
    operation("iot", "ListScheduledAudits", "AWS::IoT::ScheduledAudit"),
    operation("iot", "ListStreams", "AWS::IoT::Stream"),
    operation("iot", "ListTopicRules", "AWS::IoT::TopicRule"),
    operation("iot", "ListOTAUpdates", "AWS::IoT::OTAUpdate"),
    operation("iot", "ListJobs", "AWS::IoT::Job"),
    operation(
        "iot",
        "ListPolicyVersions",
        "AWS::ApiOnly::IoTPolicyVersion",
    ),
    operation(
        "iot",
        "ListProvisioningTemplateVersions",
        "AWS::ApiOnly::IoTProvisioningTemplateVersion",
    ),
    operation(
        "iot",
        "ListAuditSuppressions",
        "AWS::ApiOnly::IoTAuditSuppression",
    ),
    operation("iot", "DescribeAuthorizer", "AWS::IoT::Authorizer"),
    operation("iot", "DescribeBillingGroup", "AWS::IoT::BillingGroup"),
    operation("iot", "DescribeDefaultAuthorizer", "AWS::IoT::Authorizer"),
    operation("iot", "DescribeDimension", "AWS::IoT::Dimension"),
    operation(
        "iot",
        "DescribeDomainConfiguration",
        "AWS::IoT::DomainConfiguration",
    ),
    operation("iot", "DescribeFleetMetric", "AWS::IoT::FleetMetric"),
    operation(
        "iot",
        "DescribeMitigationAction",
        "AWS::IoT::MitigationAction",
    ),
    operation("iot", "DescribeRoleAlias", "AWS::IoT::RoleAlias"),
    operation("iot", "DescribeScheduledAudit", "AWS::IoT::ScheduledAudit"),
    operation(
        "iot",
        "DescribeSecurityProfile",
        "AWS::IoT::SecurityProfile",
    ),
    operation("iot", "DescribeThingGroup", "AWS::IoT::ThingGroup"),
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = &[
    RelationMapping {
        source_kind: "AWS::IoT::SoftwarePackageVersion",
        source: RelationSource::Request(RelationPath::Fields("packageName")),
        target_kind: "AWS::IoT::SoftwarePackage",
        target: RelationTarget::SelectedOutput(RelationPath::Fields("packageName")),
        relation: "VERSION_OF",
        scope: "account_region",
        guard: None,
    },
    RelationMapping {
        source_kind: "AWS::ApiOnly::IoTPolicyVersion",
        source: RelationSource::Request(RelationPath::Fields("policyName")),
        target_kind: "AWS::IoT::Policy",
        target: RelationTarget::SelectedOutput(RelationPath::Fields("policyName")),
        relation: "VERSION_OF",
        scope: "account_region",
        guard: None,
    },
    RelationMapping {
        source_kind: "AWS::ApiOnly::IoTProvisioningTemplateVersion",
        source: RelationSource::Request(RelationPath::Fields("templateName")),
        target_kind: "AWS::IoT::ProvisioningTemplate",
        target: RelationTarget::SelectedOutput(RelationPath::Fields("templateName")),
        relation: "VERSION_OF",
        scope: "account_region",
        guard: None,
    },
];
