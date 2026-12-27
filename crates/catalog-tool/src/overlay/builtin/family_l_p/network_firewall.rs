use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptNetworkFirewallTransitGatewayAttachment, AssociateAvailabilityZones,
        AssociateFirewallPolicy, AssociateSubnets, CreateContainerAssociation, CreateFirewall,
        CreateFirewallPolicy, CreateFirewallPolicyV2, CreateRuleGroup,
        CreateTLSInspectionConfiguration, CreateVpcEndpointAssociation, DeleteContainerAssociation,
        DeleteFirewall, DeleteFirewallPolicy, DeleteFirewallPolicyV2,
        DeleteNetworkFirewallTransitGatewayAttachment, DeleteProxy, DeleteResourcePolicy,
        DeleteRuleGroup, DeleteTLSInspectionConfiguration, DeleteVpcEndpointAssociation,
        DisassociateAvailabilityZones, DisassociateSubnets, PutResourcePolicy,
        RejectNetworkFirewallTransitGatewayAttachment, StartAnalysisReport, StartFlowCapture,
        StartFlowFlush, TagResource, UntagResource, UpdateAvailabilityZoneChangeProtection,
        UpdateContainerAssociation, UpdateFirewallAnalysisSettings, UpdateFirewallDeleteProtection,
        UpdateFirewallDescription, UpdateFirewallEncryptionConfiguration, UpdateFirewallPolicy,
        UpdateFirewallPolicyChangeProtection, UpdateFirewallPolicyV2, UpdateLoggingConfiguration,
        UpdateProxySettings, UpdateRuleGroup, UpdateSubnetChangeProtection,
        UpdateTLSInspectionConfiguration,
    ],
    summary => [
        DescribeContainerAssociation, DescribeFirewall, DescribeFirewallMetadata,
        DescribeFirewallPolicy, DescribeFirewallPolicyV2, DescribeLoggingConfiguration,
        DescribeProxy, DescribeRuleGroup, DescribeRuleGroupMetadata, DescribeRuleGroupSummary,
        DescribeTLSInspectionConfiguration, ListAnalysisReports,
    ],
    context("FirewallArn, FlowOperationId") => [DescribeFlowOperation, ListFlowOperationResults],
    context("ResourceArn") => [DescribeResourcePolicy, ListTagsForResource],
    context("VpcEndpointAssociationArn") => [DescribeVpcEndpointAssociation],
    context("AnalysisReportId") => [GetAnalysisReportResults],
    context("FirewallArn") => [ListFlowOperations],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListContextStores, ListResourcesInContextStore,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListFirewalls", "Firewalls", Id::Arn("FirewallArn"), Next,
        &["FirewallArn", "FirewallName", "TransitGatewayAttachmentId"]),
    inventory!(Region "ListFirewallPolicies", "FirewallPolicies", Id::Arn("Arn"), Next,
        &["Arn", "Name"]),
    inventory!(Region "ListFirewallPoliciesV2", "FirewallPoliciesV2", Id::Arn("Arn"), Next,
        &["Arn", "Name"]),
    inventory!(Region "ListContainerAssociations", "ContainerAssociations", Id::Arn("Arn"), Next,
        &["Arn", "Name"]),
    inventory!(Region "ListRuleGroups", "RuleGroups", Id::Arn("Arn"), Next,
        &["Arn", "Name", "VendorName"]),
    inventory!(Region "ListTLSInspectionConfigurations", "TLSInspectionConfigurations", Id::Arn("Arn"), Next,
        &["Arn", "Name"]),
    inventory!(Region "ListVpcEndpointAssociations", "VpcEndpointAssociations", Id::Arn("VpcEndpointAssociationArn"), Next,
        &["VpcEndpointAssociationArn"]),
];

define_overlay!("network-firewall", GROUPS, RESOURCES);
