use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "ssm" => {
        "ListResourceDataSync" => "AWS::SSM::ResourceDataSync",
        "DescribeActivations" => "AWS::ApiOnly::SSMActivation",
        "ListCloudConnectors" => "AWS::ApiOnly::SSMCloudConnector",
        "DescribeInventoryDeletions" => "AWS::ApiOnly::SSMInventoryDeletion",
        "DescribePatchGroups" => "AWS::ApiOnly::SSMPatchGroup",
        "ListComplianceSummaries" => "AWS::ApiOnly::SSMComplianceSummary",
        "ListOpsItemRelatedItems" => "AWS::ApiOnly::SSMOpsItemAssociation",
        "ListResourceComplianceSummaries" => "AWS::ApiOnly::SSMResourceComplianceSummary",
    },
    "ssm-contacts" => {
        "ListContacts" => "AWS::SSMContacts::Contact",
        "ListRotations" => "AWS::SSMContacts::Rotation",
        "ListEngagements" => "AWS::ApiOnly::SSMContactEngagement",
        "ListContactChannels" => "AWS::ApiOnly::SSMContactChannel",
        "ListPageReceipts" => "AWS::ApiOnly::SSMContactPageReceipt",
        "ListPageResolutions" => "AWS::ApiOnly::SSMContactPageResolution",
        "ListPagesByContact" => "AWS::ApiOnly::SSMContactPage",
        "ListPagesByEngagement" => "AWS::ApiOnly::SSMContactPage",
        "ListRotationOverrides" => "AWS::ApiOnly::SSMContactRotationOverride",
        "ListRotationShifts" => "AWS::ApiOnly::SSMContactRotationShift",
    },
    "ssm-incidents" => {
        "ListResponsePlans" => "AWS::SSMIncidents::ResponsePlan",
        "ListReplicationSets" => "AWS::SSMIncidents::ReplicationSet",
        "ListIncidentRecords" => "AWS::ApiOnly::SSMIncidentRecord",
    },
    "ssm-sap" => {
        "ListApplications" => "AWS::SystemsManagerSAP::Application",
        "ListComponents" => "AWS::ApiOnly::SAPComponent",
        "ListDatabases" => "AWS::ApiOnly::SAPDatabase",
    },
    "sso-admin" => {
        "ListInstances" => "AWS::SSO::Instance",
        "ListPermissionSets" => "AWS::SSO::PermissionSet",
        "ListApplications" => "AWS::SSO::Application",
    },
];
