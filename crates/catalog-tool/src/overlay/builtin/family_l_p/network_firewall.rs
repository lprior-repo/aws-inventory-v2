use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "AcceptNetworkFirewallTransitGatewayAttachment",
            "AssociateAvailabilityZones",
            "AssociateFirewallPolicy",
            "AssociateSubnets",
            "CreateContainerAssociation",
            "CreateFirewall",
            "CreateFirewallPolicy",
            "CreateFirewallPolicyV2",
            "CreateRuleGroup",
            "CreateTLSInspectionConfiguration",
            "CreateVpcEndpointAssociation",
            "DeleteContainerAssociation",
            "DeleteFirewall",
            "DeleteFirewallPolicy",
            "DeleteFirewallPolicyV2",
            "DeleteNetworkFirewallTransitGatewayAttachment",
            "DeleteProxy",
            "DeleteResourcePolicy",
            "DeleteRuleGroup",
            "DeleteTLSInspectionConfiguration",
            "DeleteVpcEndpointAssociation",
            "DisassociateAvailabilityZones",
            "DisassociateSubnets",
            "PutResourcePolicy",
            "RejectNetworkFirewallTransitGatewayAttachment",
            "StartAnalysisReport",
            "StartFlowCapture",
            "StartFlowFlush",
            "TagResource",
            "UntagResource",
            "UpdateAvailabilityZoneChangeProtection",
            "UpdateContainerAssociation",
            "UpdateFirewallAnalysisSettings",
            "UpdateFirewallDeleteProtection",
            "UpdateFirewallDescription",
            "UpdateFirewallEncryptionConfiguration",
            "UpdateFirewallPolicy",
            "UpdateFirewallPolicyChangeProtection",
            "UpdateFirewallPolicyV2",
            "UpdateLoggingConfiguration",
            "UpdateProxySettings",
            "UpdateRuleGroup",
            "UpdateSubnetChangeProtection",
            "UpdateTLSInspectionConfiguration",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "DescribeContainerAssociation",
            "DescribeFirewall",
            "DescribeFirewallMetadata",
            "DescribeFirewallPolicy",
            "DescribeFirewallPolicyV2",
            "DescribeLoggingConfiguration",
            "DescribeProxy",
            "DescribeRuleGroup",
            "DescribeRuleGroupMetadata",
            "DescribeRuleGroupSummary",
            "DescribeTLSInspectionConfiguration",
            "ListAnalysisReports",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["DescribeFlowOperation", "ListFlowOperationResults"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (FirewallArn, FlowOperationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["DescribeResourcePolicy", "ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["DescribeVpcEndpointAssociation"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (VpcEndpointAssociationArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetAnalysisReportResults"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (AnalysisReportId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListFlowOperations"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (FirewallArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListContextStores", "ListResourcesInContextStore"],
        class: OverlayClass::Defer,
        reason: Some("No ARN member or modeled identifiers provide a reviewed inventory identity."),
    },
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListFirewalls",
        "Firewalls",
        Id::Arn("FirewallArn"),
        Some(("NextToken", "NextToken")),
        &["FirewallArn", "FirewallName", "TransitGatewayAttachmentId"],
        None,
    ),
    Resource::regional_inventory(
        "ListFirewallPolicies",
        "FirewallPolicies",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name"],
        None,
    ),
    Resource::regional_inventory(
        "ListFirewallPoliciesV2",
        "FirewallPoliciesV2",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name"],
        None,
    ),
    Resource::regional_inventory(
        "ListContainerAssociations",
        "ContainerAssociations",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name"],
        None,
    ),
    Resource::regional_inventory(
        "ListRuleGroups",
        "RuleGroups",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name", "VendorName"],
        None,
    ),
    Resource::regional_inventory(
        "ListTLSInspectionConfigurations",
        "TLSInspectionConfigurations",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name"],
        None,
    ),
    Resource::regional_inventory(
        "ListVpcEndpointAssociations",
        "VpcEndpointAssociations",
        Id::Arn("VpcEndpointAssociationArn"),
        Some(("NextToken", "NextToken")),
        &["VpcEndpointAssociationArn"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("network-firewall", GROUPS, RESOURCES)
}
