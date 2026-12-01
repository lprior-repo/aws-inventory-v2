use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("ssm", "ListResourceDataSync", "AWS::SSM::ResourceDataSync"),
    operation("ssm", "DescribeActivations", "AWS::ApiOnly::SSMActivation"),
    operation(
        "ssm",
        "ListCloudConnectors",
        "AWS::ApiOnly::SSMCloudConnector",
    ),
    operation(
        "ssm",
        "DescribeInventoryDeletions",
        "AWS::ApiOnly::SSMInventoryDeletion",
    ),
    operation("ssm", "DescribePatchGroups", "AWS::ApiOnly::SSMPatchGroup"),
    operation(
        "ssm",
        "ListComplianceSummaries",
        "AWS::ApiOnly::SSMComplianceSummary",
    ),
    operation(
        "ssm",
        "ListOpsItemRelatedItems",
        "AWS::ApiOnly::SSMOpsItemAssociation",
    ),
    operation(
        "ssm",
        "ListResourceComplianceSummaries",
        "AWS::ApiOnly::SSMResourceComplianceSummary",
    ),
    operation("ssm-contacts", "ListContacts", "AWS::SSMContacts::Contact"),
    operation(
        "ssm-contacts",
        "ListRotations",
        "AWS::SSMContacts::Rotation",
    ),
    operation(
        "ssm-contacts",
        "ListEngagements",
        "AWS::ApiOnly::SSMContactEngagement",
    ),
    operation(
        "ssm-contacts",
        "ListContactChannels",
        "AWS::ApiOnly::SSMContactChannel",
    ),
    operation(
        "ssm-contacts",
        "ListPageReceipts",
        "AWS::ApiOnly::SSMContactPageReceipt",
    ),
    operation(
        "ssm-contacts",
        "ListPageResolutions",
        "AWS::ApiOnly::SSMContactPageResolution",
    ),
    operation(
        "ssm-contacts",
        "ListPagesByContact",
        "AWS::ApiOnly::SSMContactPage",
    ),
    operation(
        "ssm-contacts",
        "ListPagesByEngagement",
        "AWS::ApiOnly::SSMContactPage",
    ),
    operation(
        "ssm-contacts",
        "ListRotationOverrides",
        "AWS::ApiOnly::SSMContactRotationOverride",
    ),
    operation(
        "ssm-contacts",
        "ListRotationShifts",
        "AWS::ApiOnly::SSMContactRotationShift",
    ),
    operation(
        "ssm-incidents",
        "ListResponsePlans",
        "AWS::SSMIncidents::ResponsePlan",
    ),
    operation(
        "ssm-incidents",
        "ListReplicationSets",
        "AWS::SSMIncidents::ReplicationSet",
    ),
    operation(
        "ssm-incidents",
        "ListIncidentRecords",
        "AWS::ApiOnly::SSMIncidentRecord",
    ),
    operation(
        "ssm-sap",
        "ListApplications",
        "AWS::SystemsManagerSAP::Application",
    ),
    operation("ssm-sap", "ListComponents", "AWS::ApiOnly::SAPComponent"),
    operation("ssm-sap", "ListDatabases", "AWS::ApiOnly::SAPDatabase"),
    operation("sso-admin", "ListInstances", "AWS::SSO::Instance"),
    operation("sso-admin", "ListPermissionSets", "AWS::SSO::PermissionSet"),
    operation("sso-admin", "ListApplications", "AWS::SSO::Application"),
];
