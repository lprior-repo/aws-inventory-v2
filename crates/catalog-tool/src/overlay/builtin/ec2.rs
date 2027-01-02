mod part_15;

use super::lowering::{cursor, from_binding, keys, operations, plan};
use super::{empty, lowering, path};
use crate::overlay::{
    FixedValue, Identity, IdentityBranch, IdentityChoice, IdentityField, IdentityLeaf,
    IdentityPredicate, ItemSelector, NameError, NestedItems, OperationOverlay, OverlayClass,
    Paginator, Scope,
};

super::lowering::reviewed_service! {
    "ec2", "2026-11-15", "Automated Sol (openai-codex/gpt-6.1-sol) model review; no human approval; not protocol/emulator verified";
    plans {
        let mut plans = operations! {
            "DescribeVpcs" => tagged_list_paged("Vpcs", "VpcId", 1000)?,
            "DescribeSubnets" => tagged_list_paged("Subnets", "SubnetId", 1000)?,
            "DescribeRegions" => plan!(Enumerate HomeRegion "Regions", keys(&["RegionName"])?, Paginator::None,
                fixed: [(path("AllRegions")?, FixedValue::Boolean(false))].into_iter().collect()),
            "DescribeInstances" => OperationOverlay {
            class: Some(OverlayClass::Enumerate),
            scope: Some(Scope::Region),
            items: Some(ItemSelector::Nested(NestedItems {
                parents: path("Reservations")?,
                items: path("Instances")?,
                owner: path("OwnerId")?,
            })),
            page_size: Some(1000),
            tags: Some(path("Tags")?),
            identity: Some(keys(&["InstanceId"])?),
            paginator: Some(cursor("NextToken", "NextToken")?),
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect(),
            ..empty()
        },
            "DescribeInternetGateways" => tagged_list_paged("InternetGateways", "InternetGatewayId", 1000)?,
            "DescribeNatGateways" => tagged_list_paged("NatGateways", "NatGatewayId", 1000)?,
            "DescribeNetworkAcls" => tagged_list_paged("NetworkAcls", "NetworkAclId", 1000)?,
            "DescribeNetworkInterfaces" => plan!(
                Enumerate Region "NetworkInterfaces", keys(&["NetworkInterfaceId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("TagSet")?),
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeRouteTables" => tagged_list_paged("RouteTables", "RouteTableId", 100)?,
            "DescribeSecurityGroups" => tagged_list_paged("SecurityGroups", "GroupId", 1000)?,
            "DescribeVolumes" => plan!(
                Enumerate Region "Volumes", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeVpcEndpoints" => tagged_list("VpcEndpoints", "VpcEndpointId")?,
            "DescribeVpcPeeringConnections" => tagged_list_paged("VpcPeeringConnections", "VpcPeeringConnectionId", 1000)?,
            "DescribeAccountAttributes" => plan!(
                Enumerate Region "AccountAttributes", keys(&["AttributeName"])?, Paginator::None),
            "DescribeAddressTransfers" => plan!(
                Enumerate Region "AddressTransfers", keys(&["AllocationId"])?, cursor("NextToken", "NextToken")?,
                page_size: Some(10)),
            "DescribeAddresses" => plan!(
                Enumerate Region "Addresses", Identity::Choice(IdentityChoice::Discriminated(vec![
                    IdentityBranch::new(
                        IdentityPredicate::Present(path("AllocationId")?),
                        IdentityLeaf::Key(vec![path("AllocationId")?]),
                    )?,
                    IdentityBranch::new(
                        IdentityPredicate::Present(path("PublicIp")?),
                        IdentityLeaf::Key(vec![path("PublicIp")?]),
                    )?,
                ])), Paginator::None, tags: Some(path("Tags")?)),
            "DescribeAddressesAttribute" => regional_list("Addresses", "AllocationId")?,
            "DescribeApplicationStatusChecks" => tagged_list_paged("ApplicationStatusChecks", "ApplicationStatusCheckId", 100)?,
            "DescribeBundleTasks" => plan!(Enumerate Region "BundleTasks", keys(&["BundleId"])?, Paginator::None,
                exclude_response_members: vec![
                    path("BundleTasks.Storage.S3.UploadPolicy")?,
                    path("BundleTasks.Storage.S3.UploadPolicySignature")?,
        ]),
            "DescribeByoipCidrs" => plan!(
                Enumerate Region "ByoipCidrs", keys(&["Cidr"])?, cursor("NextToken", "NextToken")?,
                page_size: Some(100)),
            "DescribeCapacityBlockStatus" => regional_list_paged("CapacityBlockStatuses", "CapacityBlockId", 1000)?,
            "DescribeCapacityBlocks" => tagged_list_paged("CapacityBlocks", "CapacityBlockId", 1000)?,
            "DescribeCapacityManagerDataExports" => tagged_list("CapacityManagerDataExports", "CapacityManagerDataExportId")?,
            "DescribeCapacityReservationCancellationQuotes" => tagged_list("CapacityReservationCancellationQuotes", "CapacityReservationCancellationQuoteId")?,
            "DescribeCapacityReservationDateChangeQuotes" => tagged_list("CapacityReservationModificationQuotes", "CapacityReservationModificationQuoteId")?,
            "DescribeCapacityReservationFleets" => tagged_list_paged("CapacityReservationFleets", "CapacityReservationFleetId", 100)?,
            "DescribeCapacityReservationTopology" => regional_list_paged("CapacityReservations", "CapacityReservationId", 10)?,
            "DescribeCapacityReservations" => tagged_list_paged("CapacityReservations", "CapacityReservationId", 1000)?,
            "DescribeCarrierGateways" => tagged_list("CarrierGateways", "CarrierGatewayId")?,
            "DescribeClassicLinkInstances" => regional_list_paged("Instances", "InstanceId", 1000)?,
            "DescribeClientVpnConnections" => plan!(
                Expand Region "Connections", keys(&["ClientVpnEndpointId", "ConnectionId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
            "DescribeClientVpnEndpoints" => tagged_list("ClientVpnEndpoints", "ClientVpnEndpointId")?,
            "DescribeClientVpnTargetNetworks" => plan!(
                Expand Region "ClientVpnTargetNetworks", keys(&["AssociationId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
            "DescribeCoipPools" => paged_tagged_list("CoipPools", "PoolId", 255)?,
            "DescribeCustomerGateways" => plan!(
                Enumerate Region "CustomerGateways", keys(&["CustomerGatewayId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "DescribeDeclarativePoliciesReports" => tagged_list("Reports", "ReportId")?,
            "DescribeDhcpOptions" => tagged_list_paged("DhcpOptions", "DhcpOptionsId", 1000)?,
            "DescribeEgressOnlyInternetGateways" => tagged_list_paged("EgressOnlyInternetGateways", "EgressOnlyInternetGatewayId", 255)?,
            "DescribeElasticGpus" => tagged_list_paged("ElasticGpuSet", "ElasticGpuId", 1000)?,
            "DescribeExportImageTasks" => tagged_list_paged("ExportImageTasks", "ExportImageTaskId", 500)?,
            "DescribeExportTasks" => plan!(
                Enumerate Region "ExportTasks", keys(&["ExportTaskId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "DescribeFastLaunchImages" => regional_list("FastLaunchImages", "ImageId")?,
            "DescribeFastSnapshotRestores" => plan!(
                Enumerate Region "FastSnapshotRestores", keys(&["SnapshotId", "AvailabilityZone"])?, cursor("NextToken", "NextToken")?),
            "DescribeFlowLogs" => tagged_list("FlowLogs", "FlowLogId")?,
            "DescribeFpgaImages" => plan!(
                Enumerate Region "FpgaImages", keys(&["FpgaImageId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect()),
            "DescribeHostReservations" => tagged_list_paged("HostReservationSet", "HostReservationId", 500)?,
            "DescribeHosts" => tagged_list("Hosts", "HostId")?,
            "DescribeIamInstanceProfileAssociations" => regional_list_paged("IamInstanceProfileAssociations", "AssociationId", 1000)?,
            "DescribeIdFormat" => plan!(Enumerate Region "Statuses", keys(&["Resource"])?, Paginator::None),
            "DescribeImageUsageReportEntries" => plan!(
                Enumerate Region "ImageUsageReportEntries", keys(&["ReportId", "AccountId", "ImageId", "ResourceType"])?, cursor("NextToken", "NextToken")?),
            "DescribeImageUsageReports" => tagged_list("ImageUsageReports", "ReportId")?,
            "DescribeImages" => plan!(
                Enumerate Region "Images", keys(&["ImageId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("Owners")?, FixedValue::Strings(vec!["self".to_owned()])), (path("IncludeDeprecated")?, FixedValue::Boolean(true)), (path("IncludeDisabled")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeInstanceConnectEndpoints" => tagged_list("InstanceConnectEndpoints", "InstanceConnectEndpointId")?,
            "DescribeInstanceCreditSpecifications" => regional_list_paged("InstanceCreditSpecifications", "InstanceId", 1000)?,
            "DescribeInstanceEventWindows" => tagged_list("InstanceEventWindows", "InstanceEventWindowId")?,
            "DescribeInstanceImageMetadata" => tagged_list_paged("InstanceImageMetadata", "InstanceId", 1000)?,
            "DescribeInstanceSqlHaStates" => regional_list("Instances", "InstanceId")?,
            "DescribeInstanceStatus" => plan!(
                Enumerate Region "InstanceStatuses", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?,
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true)), (path("IncludeAllInstances")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeInstanceTopology" => regional_list_paged("Instances", "InstanceId", 100)?,
            "DescribeIpamByoasn" => plan!(
                Enumerate Region "Byoasns", keys(&["IpamId", "Asn"])?, cursor("NextToken", "NextToken")?),
            "DescribeIpamInternetRegistryAssociations" => tagged_list("IpamInternetRegistryAssociations", "IpamInternetRegistryAssociationId")?,
            "DescribeIpamPolicies" => tagged_list("IpamPolicies", "IpamPolicyId")?,
            "DescribeIpamPoolAllocations" => tagged_list_paged("IpamPoolAllocations", "IpamPoolAllocationId", 100000)?,
            "DescribeIpamPools" => paged_tagged_list("IpamPools", "IpamPoolId", 100)?,
            "DescribeIpamPrefixListResolverTargets" => paged_tagged_list("IpamPrefixListResolverTargets", "IpamPrefixListResolverTargetId", 100)?,
            "DescribeIpamPrefixListResolvers" => paged_tagged_list("IpamPrefixListResolvers", "IpamPrefixListResolverId", 100)?,
            "DescribeIpamResourceDiscoveries" => paged_tagged_list("IpamResourceDiscoveries", "IpamResourceDiscoveryId", 100)?,
            "DescribeIpamResourceDiscoveryAssociations" => paged_tagged_list("IpamResourceDiscoveryAssociations", "IpamResourceDiscoveryAssociationId", 100)?,
            "DescribeIpamScopes" => paged_tagged_list("IpamScopes", "IpamScopeId", 100)?,
            "DescribeIpams" => paged_tagged_list("Ipams", "IpamId", 100)?,
            "DescribeIpv6Pools" => paged_tagged_list("Ipv6Pools", "PoolId", 10)?,
            "DescribeKeyPairs" => plan!(Enumerate Region "KeyPairs", keys(&["KeyPairId"])?, Paginator::None,
                tags: Some(path("Tags")?),
                fixed: [(path("IncludePublicKey")?, FixedValue::Boolean(false))].into_iter().collect()),
            "DescribeLaunchTemplates" => plan!(
                Enumerate Region "LaunchTemplates", keys(&["LaunchTemplateId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" => tagged_list("LocalGatewayRouteTableVirtualInterfaceGroupAssociations", "LocalGatewayRouteTableVirtualInterfaceGroupAssociationId")?,
            "DescribeLocalGatewayRouteTableVpcAssociations" => tagged_list("LocalGatewayRouteTableVpcAssociations", "LocalGatewayRouteTableVpcAssociationId")?,
            "DescribeLocalGatewayRouteTables" => tagged_list("LocalGatewayRouteTables", "LocalGatewayRouteTableId")?,
            "DescribeLocalGatewayVirtualInterfaceGroups" => tagged_list("LocalGatewayVirtualInterfaceGroups", "LocalGatewayVirtualInterfaceGroupId")?,
            "DescribeLocalGatewayVirtualInterfaces" => tagged_list("LocalGatewayVirtualInterfaces", "LocalGatewayVirtualInterfaceId")?,
            "DescribeLocalGateways" => tagged_list("LocalGateways", "LocalGatewayId")?,
            "DescribeLockedSnapshots" => regional_list_paged("Snapshots", "SnapshotId", 1000)?,
            "DescribeMacHosts" => regional_list("MacHosts", "HostId")?,
            "DescribeMacModificationTasks" => tagged_list_paged("MacModificationTasks", "MacModificationTaskId", 500)?,
            "DescribeManagedPrefixLists" => tagged_list("PrefixLists", "PrefixListId")?,
            "DescribeMetricCategories" => tagged_list_paged("MetricCategories", "MetricCategoryId", 100)?,
            "DescribeMovingAddresses" => regional_list_paged("MovingAddressStatuses", "PublicIp", 1000)?,
            "DescribeNetworkInsightsAccessScopeAnalyses" => tagged_list("NetworkInsightsAccessScopeAnalyses", "NetworkInsightsAccessScopeAnalysisId")?,
            "DescribeNetworkInsightsAccessScopes" => tagged_list("NetworkInsightsAccessScopes", "NetworkInsightsAccessScopeId")?,
            "DescribeNetworkInsightsAnalyses" => plan!(
                Expand Region "NetworkInsightsAnalyses", keys(&["NetworkInsightsAnalysisId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                bind: from_binding("NetworkInsightsPathId", "DescribeNetworkInsightsPaths", "NetworkInsightsPathId")?),
            "DescribeNetworkInsightsPaths" => tagged_list("NetworkInsightsPaths", "NetworkInsightsPathId")?,
            "DescribeNetworkInterfacePermissions" => regional_list_paged("NetworkInterfacePermissions", "NetworkInterfacePermissionId", 255)?,
            "DescribeNetworkingFlexCostAllocationPolicies" => tagged_list("FlexCostAllocationPolicies", "FcaPolicyId")?,
            "DescribeNetworkingFlexCostAllocationPolicyAssociations" => regional_list("FcaPolicyAssociations", "FcaPolicyAssociationId")?,
            "DescribeOutpostLags" => tagged_list("OutpostLags", "OutpostLagId")?,
            "DescribePlacementGroups" => plan!(
                Enumerate Region "PlacementGroups", keys(&["GroupId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "DescribePrincipalIdFormat" => regional_list_paged("Principals", "Arn", 1000)?,
            "DescribePublicIpv4Pools" => tagged_list("PublicIpv4Pools", "PoolId")?,
            "DescribeReplaceRootVolumeTasks" => plan!(
                Enumerate Region "ReplaceRootVolumeTasks", keys(&["ReplaceRootVolumeTaskId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?)),
            "DescribeReservedInstances" => plan!(
                Enumerate Region "ReservedInstances", keys(&["ReservedInstancesId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "DescribeReservedInstancesListings" => plan!(
                Enumerate Region "ReservedInstancesListings", keys(&["ReservedInstancesListingId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "DescribeReservedInstancesModifications" => regional_list("ReservedInstancesModifications", "ReservedInstancesModificationId")?,
            "DescribeRouteServerEndpoints" => tagged_list("RouteServerEndpoints", "RouteServerEndpointId")?,
            "DescribeRouteServerPeers" => tagged_list("RouteServerPeers", "RouteServerPeerId")?,
            "DescribeRouteServers" => tagged_list("RouteServers", "RouteServerId")?,
            "DescribeScheduledInstances" => regional_list("ScheduledInstanceSet", "ScheduledInstanceId")?,
            "DescribeSecondaryInterfaces" => tagged_list_paged("SecondaryInterfaces", "SecondaryInterfaceId", 1000)?,
            "DescribeSecondaryNetworks" => tagged_list_paged("SecondaryNetworks", "SecondaryNetworkId", 1000)?,
            "DescribeSecondarySubnets" => tagged_list_paged("SecondarySubnets", "SecondarySubnetId", 1000)?,
            "DescribeSecurityGroupRules" => tagged_list_paged("SecurityGroupRules", "SecurityGroupRuleId", 1000)?,
            "DescribeSecurityGroupVpcAssociations" => plan!(
                Enumerate Region "SecurityGroupVpcAssociations", keys(&["GroupId", "VpcId"])?, cursor("NextToken", "NextToken")?),
            "DescribeServiceLinkVirtualInterfaces" => tagged_list("ServiceLinkVirtualInterfaces", "ServiceLinkVirtualInterfaceId")?,
            "DescribeSnapshotTierStatus" => regional_list("SnapshotTierStatuses", "SnapshotId")?,
            "DescribeSnapshots" => plan!(
                Enumerate Region "Snapshots", keys(&["SnapshotId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("OwnerIds")?, FixedValue::Strings(vec!["self".to_owned()]))].into_iter().collect()),
            "DescribeSpotDatafeedSubscription" => plan!(
                Enumerate Region "$", keys(&["SpotDatafeedSubscription.OwnerId"])?, Paginator::None),
            "DescribeStaleSecurityGroups" => plan!(
                Expand Region "StaleSecurityGroupSet", keys(&["GroupId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
            "DescribeTags" => plan!(
                Enumerate Region "Tags", keys(&["ResourceId", "Key"])?, cursor("NextToken", "NextToken")?),
            "DescribeTrafficMirrorFilterRules" => tagged_list("TrafficMirrorFilterRules", "TrafficMirrorFilterRuleId")?,
            "DescribeTrafficMirrorFilters" => tagged_list("TrafficMirrorFilters", "TrafficMirrorFilterId")?,
            "DescribeTrafficMirrorSessions" => tagged_list("TrafficMirrorSessions", "TrafficMirrorSessionId")?,
            "DescribeTrafficMirrorTargets" => tagged_list("TrafficMirrorTargets", "TrafficMirrorTargetId")?,
            "DescribeTransitGatewayAttachments" => tagged_list("TransitGatewayAttachments", "TransitGatewayAttachmentId")?,
            "DescribeTransitGatewayConnectPeers" => tagged_list("TransitGatewayConnectPeers", "TransitGatewayConnectPeerId")?,
            "DescribeTransitGatewayConnects" => tagged_list("TransitGatewayConnects", "TransitGatewayAttachmentId")?,
            "DescribeTransitGatewayMeteringPolicies" => tagged_list("TransitGatewayMeteringPolicies", "TransitGatewayMeteringPolicyId")?,
            "DescribeTransitGatewayMulticastDomains" => tagged_list("TransitGatewayMulticastDomains", "TransitGatewayMulticastDomainId")?,
            "DescribeTransitGatewayPeeringAttachments" => tagged_list("TransitGatewayPeeringAttachments", "TransitGatewayAttachmentId")?,
            "DescribeTransitGatewayPolicyTables" => tagged_list("TransitGatewayPolicyTables", "TransitGatewayPolicyTableId")?,
            "DescribeTransitGatewayRouteTableAnnouncements" => tagged_list("TransitGatewayRouteTableAnnouncements", "TransitGatewayRouteTableAnnouncementId")?,
            "DescribeTransitGatewayRouteTables" => tagged_list("TransitGatewayRouteTables", "TransitGatewayRouteTableId")?,
            "DescribeTransitGatewayVpcAttachments" => tagged_list("TransitGatewayVpcAttachments", "TransitGatewayAttachmentId")?,
            "DescribeTransitGateways" => tagged_list("TransitGateways", "TransitGatewayId")?,
            "DescribeTrunkInterfaceAssociations" => tagged_list_paged("InterfaceAssociations", "AssociationId", 255)?,
            "DescribeVerifiedAccessEndpoints" => paged_tagged_list("VerifiedAccessEndpoints", "VerifiedAccessEndpointId", 200)?,
            "DescribeVerifiedAccessGroups" => paged_tagged_list("VerifiedAccessGroups", "VerifiedAccessGroupId", 200)?,
            "DescribeVerifiedAccessInstanceLoggingConfigurations" => regional_list_paged("LoggingConfigurations", "VerifiedAccessInstanceId", 10)?,
            "DescribeVerifiedAccessInstances" => tagged_list_paged("VerifiedAccessInstances", "VerifiedAccessInstanceId", 200)?,
            "DescribeVolumeStatus" => plan!(
                Enumerate Region "VolumeStatuses", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeVolumesModifications" => plan!(
                Enumerate Region "VolumesModifications", keys(&["VolumeId"])?, cursor("NextToken", "NextToken")?,
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true))].into_iter().collect()),
            "DescribeVpcBlockPublicAccessExclusions" => plan!(
                Enumerate Region "VpcBlockPublicAccessExclusions", keys(&["ExclusionId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                fixed: [(path("MaxResults")?, FixedValue::Integer(100))].into_iter().collect()),
            "DescribeVpcBlockPublicAccessOptions" => plan!(
                Enumerate Region "$", keys(&["VpcBlockPublicAccessOptions.AwsAccountId", "VpcBlockPublicAccessOptions.AwsRegion"])?, Paginator::None),
            "DescribeVpcClassicLink" => plan!(Enumerate Region "Vpcs", keys(&["VpcId"])?, Paginator::None),
            "DescribeVpcClassicLinkDnsSupport" => regional_list_paged("Vpcs", "VpcId", 255)?,
            "DescribeVpcEncryptionControls" => tagged_list_paged("VpcEncryptionControls", "VpcEncryptionControlId", 1000)?,
            "DescribeVpcEndpointAssociations" => tagged_list("VpcEndpointAssociations", "Id")?,
            "DescribeVpcEndpointConnectionNotifications" => regional_list("ConnectionNotificationSet", "ConnectionNotificationId")?,
            "DescribeVpcEndpointConnections" => tagged_list("VpcEndpointConnections", "VpcEndpointConnectionId")?,
            "DescribeVpcEndpointServiceConfigurations" => tagged_list("ServiceConfigurations", "ServiceId")?,
            "DescribeVpcEndpointServicePermissions" => plan!(
                Expand Region "AllowedPrincipals", keys(&["ServiceId", "ServicePermissionId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                bind: from_binding("ServiceId", "DescribeVpcEndpointServiceConfigurations", "ServiceId")?),
            "DescribeVpnConcentrators" => tagged_list("VpnConcentrators", "VpnConcentratorId")?,
            "DescribeVpnConnections" => plan!(
                Enumerate Region "VpnConnections", keys(&["VpnConnectionId"])?, Paginator::None,
                tags: Some(path("Tags")?),
                exclude_response_members: vec![
                    path("VpnConnections.CustomerGatewayConfiguration")?,
                    path("VpnConnections.Options.TunnelOptions.PreSharedKey")?,
            ]),
            "DescribeVpnGateways" => plan!(
                Enumerate Region "VpnGateways", keys(&["VpnGatewayId"])?, Paginator::None, tags: Some(path("Tags")?)),
            "GetAssociatedIpv6PoolCidrs" => plan!(
                Expand Region "Ipv6CidrAssociations", Identity::CorrelatedKey(vec![IdentityField::Request(path("PoolId")?), IdentityField::Selected(path("Ipv6Cidr")?)]), cursor("NextToken", "NextToken")?,
                bind: from_binding("PoolId", "DescribeIpv6Pools", "PoolId")?),
            "GetClientVpnEndpointAuthorizationPolicy" => plan!(Expand Region "$", keys(&["ClientVpnEndpointId"])?, Paginator::None,
                bind: from_binding("ClientVpnEndpointId", "DescribeClientVpnEndpoints", "ClientVpnEndpointId")?),
            "GetDeclarativePoliciesReportSummary" => plan!(Expand Region "$", keys(&["ReportId"])?, Paginator::None,
                bind: from_binding("ReportId", "DescribeDeclarativePoliciesReports", "ReportId")?),
            "GetGroupsForCapacityReservation" => plan!(
                Expand Region "CapacityReservationGroups", Identity::CorrelatedKey(vec![IdentityField::Request(path("CapacityReservationId")?), IdentityField::Selected(path("GroupArn")?)]), cursor("NextToken", "NextToken")?,
                bind: from_binding("CapacityReservationId", "DescribeCapacityReservations", "CapacityReservationId")?),
            "GetIpamPoolAllocations" => plan!(
                Expand Region "IpamPoolAllocations", keys(&["IpamPoolAllocationId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                bind: from_binding("IpamPoolId", "DescribeIpamPools", "IpamPoolId")?),
            "GetIpamPoolCidrs" => plan!(
                Expand Region "IpamPoolCidrs", keys(&["IpamPoolCidrId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("IpamPoolId", "DescribeIpamPools", "IpamPoolId")?),
            "GetIpamResourceCidrs" => plan!(
                Expand Region "IpamResourceCidrs", keys(&["IpamScopeId", "ResourceRegion", "ResourceOwnerId", "ResourceId", "ResourceCidr"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("IpamScopeId", "DescribeIpamScopes", "IpamScopeId")?),
            "GetNetworkInsightsAccessScopeAnalysisFindings" => plan!(
                Expand Region "AnalysisFindings", keys(&["NetworkInsightsAccessScopeAnalysisId", "FindingId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("NetworkInsightsAccessScopeAnalysisId", "DescribeNetworkInsightsAccessScopeAnalyses", "NetworkInsightsAccessScopeAnalysisId")?),
            "GetNetworkInsightsAccessScopeContent" => plan!(
                Expand Region "$", keys(&["NetworkInsightsAccessScopeContent.NetworkInsightsAccessScopeId"])?, Paginator::None,
                bind: from_binding("NetworkInsightsAccessScopeId", "DescribeNetworkInsightsAccessScopes", "NetworkInsightsAccessScopeId")?),
            "GetNetworkingFlexCostAllocationPolicyVersions" => plan!(
                Expand Region "FcaPolicyVersions", keys(&["FcaPolicyId", "Version"])?, Paginator::None,
                bind: from_binding("FcaPolicyId", "DescribeNetworkingFlexCostAllocationPolicies", "FcaPolicyId")?),
            "GetRouteServerAssociations" => plan!(
                Expand Region "RouteServerAssociations", keys(&["RouteServerId", "VpcId"])?, Paginator::None,
                bind: from_binding("RouteServerId", "DescribeRouteServers", "RouteServerId")?),
            "GetRouteServerPropagations" => plan!(
                Expand Region "RouteServerPropagations", keys(&["RouteServerId", "RouteTableId"])?, Paginator::None,
                bind: from_binding("RouteServerId", "DescribeRouteServers", "RouteServerId")?),
            "GetSecurityGroupsForVpc" => plan!(
                Expand Region "SecurityGroupForVpcs", keys(&["GroupId"])?, cursor("NextToken", "NextToken")?,
                tags: Some(path("Tags")?),
                bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
            "GetTransitGatewayAttachmentNatConfiguration" => plan!(Expand Region "$", keys(&["TransitGatewayAttachmentId"])?, Paginator::None,
                bind: from_binding("TransitGatewayAttachmentId", "DescribeTransitGatewayAttachments", "TransitGatewayAttachmentId")?),
            "GetTransitGatewayAttachmentPropagations" => plan!(
                Expand Region "TransitGatewayAttachmentPropagations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TransitGatewayAttachmentId")?), IdentityField::Selected(path("TransitGatewayRouteTableId")?)]), cursor("NextToken", "NextToken")?,
                bind: from_binding("TransitGatewayAttachmentId", "DescribeTransitGatewayAttachments", "TransitGatewayAttachmentId")?),
            "GetTransitGatewayPolicyTableAssociations" => plan!(
                Expand Region "Associations", keys(&["TransitGatewayPolicyTableId", "TransitGatewayAttachmentId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("TransitGatewayPolicyTableId", "DescribeTransitGatewayPolicyTables", "TransitGatewayPolicyTableId")?),
            "GetTransitGatewayPrefixListReferences" => plan!(
                Expand Region "TransitGatewayPrefixListReferences", keys(&["TransitGatewayRouteTableId", "PrefixListId"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("TransitGatewayRouteTableId", "DescribeTransitGatewayRouteTables", "TransitGatewayRouteTableId")?),
            "GetTransitGatewayRouteTableAssociations" => plan!(
                Expand Region "Associations", Identity::CorrelatedKey(vec![IdentityField::Request(path("TransitGatewayRouteTableId")?), IdentityField::Selected(path("TransitGatewayAttachmentId")?)]), cursor("NextToken", "NextToken")?,
                bind: from_binding("TransitGatewayRouteTableId", "DescribeTransitGatewayRouteTables", "TransitGatewayRouteTableId")?),
            "GetVpcResourcesBlockingEncryptionEnforcement" => plan!(
                Expand Region "NonCompliantResources", keys(&["Id"])?, cursor("NextToken", "NextToken")?,
                bind: from_binding("VpcId", "DescribeVpcs", "VpcId")?),
            "ListImagesInRecycleBin" => regional_list("Images", "ImageId")?,
            "ListSnapshotsInRecycleBin" => regional_list("Snapshots", "SnapshotId")?,
            "ListVolumesInRecycleBin" => regional_list("Volumes", "VolumeId")?,
            "DescribeVerifiedAccessTrustProviders" => plan!(
                Enumerate Region "VerifiedAccessTrustProviders", keys(&["VerifiedAccessTrustProviderId"])?, cursor("NextToken", "NextToken")?,
                exclude_response_members: vec![path(
                        "VerifiedAccessTrustProviders.OidcOptions.ClientSecret",
                    )?],
                tags: Some(path("Tags")?)),
        }?;
        plans.extend(part_15::operations()?);
        plans
    };
    deny {
        Content => [
            DescribeConversionTasks, DescribeImportImageTasks, DescribeImportSnapshotTasks,
            DescribeLaunchTemplateVersions, DescribeSpotFleetRequests, DescribeSpotInstanceRequests,
            GetAwsNetworkPerformanceData, GetCapacityManagerMetricData,
            GetCapacityManagerMetricDimensions, GetConsoleOutput, GetConsoleScreenshot,
            GetInstanceUefiData, GetLaunchTemplateData,
        ],
        ReferenceData => [
            DescribeAvailabilityZones, DescribeCapacityBlockExtensionOfferings,
            DescribeCapacityBlockOfferings, DescribeHostReservationOfferings,
            DescribeInstanceTypeOfferings, DescribeInstanceTypes, DescribePrefixLists,
            DescribeReservedInstancesOfferings, DescribeScheduledInstanceAvailability,
            DescribeSpotPriceHistory, DescribeVpcEndpointServices,
            GetCapacityManagerSupportabilityScores, GetHostReservationPurchasePreview,
            GetInstanceTypesFromInstanceRequirements, GetReservedInstancesExchangeQuote,
            GetSpotPlacementScores, GetVpnConnectionDeviceTypes,
        ],
        Secret => [
            DescribeIpamExternalResourceVerificationTokens, GetPasswordData,
            GetVpnConnectionDeviceSampleConfiguration,
        ],
    }
    defer {
        "DescribeAccountVpcEncryptionControl" => "AccountVpcEncryptionControl contains State, Mode and Exclusions but no stable identifier; requires account/region-context identity rather than hashing mutable settings.",
        "DescribeAggregateIdFormat" => "Statuses[] needs Resource identity while UseLongIdsAggregated is a separate account-level result; requires independently identified projections to retain both without content-derived identity.",
        "DescribeApplicationStatus" => "ApplicationStatuses.Instances[] requires nested selection plus instance/application-check identity review; selecting the ApplicationStatuses wrapper does not enumerate instances.",
        "DescribeApplicationStatusCheckAssociations" => "Associations[] combines ApplicationStatusCheckId, AssociationType, Key and Value; AssociationType is enum-valued and identity validation currently accepts only string/integer/boolean.",
        "DescribeAwsNetworkPerformanceMetricSubscriptions" => "Subscriptions[] requires Source, Destination, Metric, Statistic and Period identity; Metric/Statistic/Period are enum shapes rejected by current identity validation.",
        "DescribeCapacityBlockExtensionHistory" => "CapacityBlockExtensions[] is extension history identified by reservation/offering and CapacityBlockExtensionPurchaseDate; identity validation rejects timestamp keys and no unique extension ID is returned.",
        "DescribeCapacityReservationBillingRequests" => "Required Role distinguishes odcr-owner and unused-reservation-billing-owner views; one fixed Role silently drops the other view and overlay cannot fan out an enum input.",
        "DescribeClientVpnAuthorizationRules" => "AuthorizationRules[] identity needs ClientVpnEndpointId, DestinationCidr and either GroupId or AccessAll; all-users rules omit GroupId and overlay cannot express conditional identity.",
        "DescribeClientVpnRoutes" => "Routes[] identity depends on ClientVpnEndpointId, DestinationCidr and either TargetSubnet or TransitGatewayAttachmentId; requires conditional identity for both route target kinds.",
        "DescribeFleetHistory" => "Required FleetId lacks a complete discovery source because DescribeFleets omits instant fleets without supplied IDs; StartTime additionally needs a history-window policy and HistoryRecords[] lacks a stable event ID.",
        "DescribeFleetInstances" => "Required FleetId has only a parent DescribeFleets that cannot fully enumerate instant fleets without supplied IDs; ActiveInstances[] also omits the fleet context needed to retain memberships.",
        "DescribeFleets" => "FleetIds is model-optional, but its documentation explicitly excludes instant fleets unless their IDs are supplied; no complete instant-fleet ID enumeration source exists, so enabling an unbound list would silently omit that fleet class.",
        "DescribeFpgaImageAttribute" => "Requires FpgaImageId and Attribute; safe permission/product-code/description attributes require enum-input fanout and contextual singleton identity rather than selecting one attribute only.",
        "DescribeIdentityIdFormat" => "Required PrincipalArn is not enumerated by EC2 and Statuses[] omits that principal; needs cross-service principal enumeration and request-context identity.",
        "DescribeImageAttribute" => "Requires ImageId and Attribute; UefiData can expose variable-store contents, so complete safe metadata coverage requires bounded attribute fanout excluding uefiData and contextual result identity.",
        "DescribeImageReferences" => "Required ImageIds is a list but DescribeImages emits scalar ImageId per item; needs reviewed scalar-to-list batching and cross-region/cross-account reference ownership from ImageReferences[].Arn.",
        "DescribeInstanceAttribute" => "Requires InstanceId and Attribute; UserData is startup content, so requires non-userData attribute fanout and per-attribute contextual identity after nested instance enumeration is supported.",
        "DescribeInstanceEventNotificationAttributes" => "InstanceTagAttribute is an account/region settings singleton with no stable output identifier; requires context-derived identity.",
        "DescribeInstanceSqlHaHistoryStates" => "Instances[] repeats InstanceId over historical LastUpdatedTime states; using only InstanceId would collapse history and including mutable state would manufacture resource identities.",
        "DescribeNetworkInterfaceAttribute" => "NetworkInterfaceId can bind from DescribeNetworkInterfaces, but Attribute is required by its documentation despite lacking smithy.required; description/groupSet/sourceDestCheck/attachment/associatePublicIpAddress require bounded enum-input fanout rather than one selected attribute.",
        "DescribeSecurityGroupReferences" => "Required GroupId is a list of group IDs; SecurityGroupReferenceSet[] also needs referencing VPC/peering/transit gateway conditional identity and source-to-list batching.",
        "DescribeSnapshotAttribute" => "Requires SnapshotId and Attribute; createVolumePermission and productCodes require enum-input fanout and parent snapshot identity, not a single arbitrarily selected attribute.",
        "DescribeSpotFleetInstances" => "Required SpotFleetRequestId has only a content-bearing parent DescribeSpotFleetRequests, which remains denied because LaunchSpecifications[].UserData is returned; needs a safe parent-ID projection before expansion.",
        "DescribeSpotFleetRequestHistory" => "Required SpotFleetRequestId has a denied content-bearing parent and StartTime requires an explicit history window; HistoryRecords[] also lacks a stable event ID.",
        "DescribeStoreImageTasks" => "StoreImageTaskResults[] can contain multiple tasks per AmiId with Bucket, TaskStartTime and S3ObjectKey; requires task-history identity instead of collapsing distinct tasks under the AMI ID.",
        "DescribeVolumeAttribute" => "Requires VolumeId and Attribute; autoEnableIO and productCodes require bounded attribute-input fanout and per-attribute identity to avoid dropping one result.",
        "DescribeVpcAttribute" => "Requires VpcId and Attribute; enableDnsSupport, enableDnsHostnames and enableNetworkAddressUsageMetrics require bounded enum-input fanout and contextual attribute identity.",
        "GetActiveVpnTunnelStatus" => "Requires VpnConnectionId and VpnTunnelOutsideIpAddress; DescribeVpnConnections can safely discover connection IDs, but TunnelOptions lacks stable tunnel outside-IP identity needed for correlated status lookup.",
        "GetAllowedImagesSettings" => "State, ImageCriteria[] and ManagedBy describe an account/region singleton without an output resource identifier; requires context-derived identity.",
        "GetAssociatedEnclaveCertificateIamRoles" => "Requires CertificateArn from ACM/IAM rather than an EC2 enumeration; AssociatedRoles[] also omits the certificate parent needed for association identity.",
        "GetCapacityManagerAttributes" => "CapacityManagerStatus, OrganizationsAccess and IngestionStatus are mutable account settings without an output identifier; requires contextual singleton identity and home-region handling.",
        "GetCapacityManagerMonitoredTagKeys" => "CapacityManagerTagKeys[] contains scalar strings; item identity currently requires structure-member paths and cannot identify a scalar item or account-scoped tag-key setting.",
        "GetCapacityReservationUsage" => "Required CapacityReservationId can bind from DescribeCapacityReservations, but paginated InstanceUsages[] omits the reservation ID; root selection would repeatedly overwrite the same reservation per page.",
        "GetCoipPoolUsage" => "Required PoolId can bind from DescribeCoipPools, but CoipAddressUsages[] omits CoipPoolId; needs parent-aware usage identity without losing page data under a root singleton.",
        "GetDefaultCreditSpecification" => "Required InstanceFamily must derive from owned instance types; DescribeInstances is blocked on contextual flattening, and InstanceFamilyCreditSpecification lacks a stable context-free identity.",
        "GetEbsDefaultKmsKeyId" => "KmsKeyId is a mutable regional account setting, not the setting identity; requires account/region-context singleton identity so changing the key updates rather than replaces the resource.",
        "GetEbsEncryptionByDefault" => "EbsEncryptionByDefault and SseType are mutable regional account settings with no stable output identifier; requires account/region-context singleton identity.",
        "GetEnabledIpamPolicy" => "IpamPolicyId is absent when disabled and changes when policy changes; requires stable account/region settings identity rather than optional policy ID identity.",
        "GetFlowLogsIntegrationTemplate" => "Generates a CloudFormation integration template from required FlowLogId, ConfigDeliveryS3DestinationArn and IntegrateServices; output Result is generated template content, not resource inventory, and no arbitrary delivery destination is supplied.",
        "GetImageAncestry" => "Required ImageId can bind from DescribeImages, but ImageAncestryEntries[] can refer to ancestors in SourceImageRegion; needs cross-region lineage identity and edge preservation rather than reclassifying ancestors as locally owned AMIs.",
        "GetImageBlockPublicAccessState" => "ImageBlockPublicAccessState and ManagedBy are account/region settings without an output identifier; requires context-derived singleton identity.",
        "GetImageFindings" => "Required ImageId can bind from DescribeImages, but ImageFindings[] needs the parent image plus snapshot/finding identity; requires parent context and reviewed finding-version semantics.",
        "GetInstanceMetadataDefaults" => "AccountLevel is mutable regional metadata-default configuration and has no stable output key; requires account/region-context singleton identity.",
        "GetInstanceTpmEkPub" => "Requires InstanceId, KeyType and KeyFormat; returns public rather than private key material, but full RSA/ECC and encoding coverage requires enum-input fanout and stable instance/key-type identity.",
        "GetIpamAddressHistory" => "Requires Cidr and IpamScopeId; a complete CIDR query domain and temporal HistoryRecords[] identity are not available from a single parent binding.",
        "GetIpamDiscoveredAccounts" => "Requires IpamResourceDiscoveryId plus DiscoveryRegion; DiscoveryRegion must fan out the discovery operating regions, not blindly reuse request region, and child rows omit the discovery parent.",
        "GetIpamDiscoveredPublicAddresses" => "Requires IpamResourceDiscoveryId plus AddressRegion; needs operating-region fanout and ownership propagation from AddressOwnerId, not treating discovered remote addresses as request-account resources.",
        "GetIpamDiscoveredResourceCidrs" => "Requires IpamResourceDiscoveryId plus ResourceRegion; needs operating-region fanout and ownership propagation from ResourceOwnerId with discovery-parent context.",
        "GetIpamDiscoveredRoutes" => "Requires IpamResourceDiscoveryId plus ResourceRegion; requires operating-region fanout, route-destination identity and discovered owner propagation.",
        "GetIpamInternetRegistryAssociationAsns" => "Required IpamInternetRegistryAssociationId can bind from DescribeIpamInternetRegistryAssociations but IpamInternetRegistryAssociationAsns[] omits the parent association and requires ASN identity compatible with long scalars.",
        "GetIpamInternetRegistryAssociationCidrs" => "Required association ID has a source in DescribeIpamInternetRegistryAssociations, but IpamInternetRegistryAssociationCidrs[].Cidr needs the parent association in its identity.",
        "GetIpamPolicyAllocationRules" => "IpamPolicyId has a parent in DescribeIpamPolicies, but IpamPolicyDocuments[] requires rule/document identity beyond the repeated policy ID to avoid collapsing multiple allocation rules.",
        "GetIpamPolicyOrganizationTargets" => "IpamPolicyId has a parent in DescribeIpamPolicies, but OrganizationTargets[].OrganizationTargetId omits the policy parent; requires parent-aware association identity.",
        "GetIpamPrefixListResolverRules" => "Required resolver ID has a source in DescribeIpamPrefixListResolvers but Rules[] can be static CIDR or IPAM-scope selections; requires parent-context conditional rule identity.",
        "GetIpamPrefixListResolverVersionEntries" => "Requires resolver ID and version; Entries[].Cidr omits both and needs resolver/version context plus dependent version enumeration.",
        "GetIpamPrefixListResolverVersions" => "Required resolver ID has a source in DescribeIpamPrefixListResolvers, but version rows omit it; needs resolver-scoped version identity rather than global version numbers.",
        "GetIpamRouteOriginAuthorizations" => "Required registry association ID has a source, but IpamRouteOriginAuthorizations[] omits that parent; CIDR/ASN authorizations need parent-aware composite identity.",
        "GetIpamRouteProtectionFindings" => "Required IpamId has a source in DescribeIpams; RouteProtectionFindings[] requires remote ResourceOwnerId/ResourceRegion identity and finding-specific composite fields rather than local ownership.",
        "GetIpamRoutingPolicyRegistrationDeltas" => "Required registry association ID has a source, but IpamRoutingPolicyRegistrationDeltas[].DeltaId needs registry context and stable change-history semantics.",
        "GetIpamRoutingPolicyRegistrations" => "Required registry association ID has a source, but IpamRoutingPolicyRegistrations[].Cidr omits its registry parent; requires association/CIDR/ASN composite identity.",
        "GetManagedPrefixListAssociations" => "PrefixListId can bind from DescribeManagedPrefixLists, but PrefixListAssociations[].ResourceId omits PrefixListId; needs parent-aware association identity and ResourceOwner propagation.",
        "GetManagedPrefixListEntries" => "PrefixListId can bind from DescribeManagedPrefixLists, but Entries[].Cidr omits PrefixListId; using CIDR alone collides across lists and identity cannot reference request context.",
        "GetManagedResourceVisibility" => "Visibility is mutable regional account configuration without an output identifier; requires account/region-context singleton identity.",
        "GetRouteServerRoutingDatabase" => "RouteServerId can bind from DescribeRouteServers, but Routes[] omits it and contains route/source-path variants; requires parent-aware route identity and full multi-page handling.",
        "GetSerialConsoleAccessStatus" => "SerialConsoleAccessEnabled and ManagedBy are regional account settings without an output identifier; requires account/region-context singleton identity.",
        "GetSnapshotBlockPublicAccessState" => "State and ManagedBy are regional account settings without an output identifier; requires account/region-context singleton identity.",
        "GetSubnetCidrReservations" => "SubnetId can bind from DescribeSubnets, but output splits SubnetIpv4CidrReservations[] and SubnetIpv6CidrReservations[]; one items selector cannot retain both address families.",
        "GetTransitGatewayMeteringPolicyEntries" => "Metering policy ID can bind from DescribeTransitGatewayMeteringPolicies, but TransitGatewayMeteringPolicyEntries[] omits the policy parent and needs parent-scoped rule identity.",
        "GetTransitGatewayMulticastDomainAssociations" => "Domain ID can bind from DescribeTransitGatewayMulticastDomains, but MulticastDomainAssociations[] omits it and has nested Subnet identity; requires parent-aware association flattening.",
        "GetTransitGatewayPolicyTableEntries" => "Policy table ID can bind from DescribeTransitGatewayPolicyTables, but TransitGatewayPolicyTableEntries[] omits it and has rule-number/match variants requiring contextual identity.",
        "GetTransitGatewayRouteTablePropagations" => "Route table ID can bind from DescribeTransitGatewayRouteTables, but TransitGatewayRouteTablePropagations[] omits the table and includes attachment/announcement variants requiring contextual identity.",
        "GetVerifiedAccessEndpointPolicy" => "Endpoint ID can bind from DescribeVerifiedAccessEndpoints, but PolicyEnabled and PolicyDocument omit it; requires parent-context singleton identity without hashing mutable policy contents.",
        "GetVerifiedAccessEndpointTargets" => "Endpoint ID can bind from DescribeVerifiedAccessEndpoints, but VerifiedAccessEndpointTargets[] contains multiple destination variants; endpoint ID alone would collapse targets and requires variant-aware destination identity.",
        "GetVerifiedAccessGroupPolicy" => "Group ID can bind from DescribeVerifiedAccessGroups, but PolicyEnabled and PolicyDocument omit it; requires parent-context singleton identity without hashing mutable policy contents.",
        "GetVpnTunnelReplacementStatus" => "Requires VpnConnectionId and VpnTunnelOutsideIpAddress; safe DescribeVpnConnections output now discovers the connection, but TunnelOptions lacks stable tunnel outside-IP identity needed for correlated status lookup.",
        "SearchLocalGatewayRoutes" => "Local gateway route table ID has a source, but Routes[] can use destination CIDR or DestinationPrefixListId and optional next-hop variants; requires conditional route identity, not one arbitrarily selected route form.",
        "SearchTransitGatewayMulticastGroups" => "Domain ID has a source, but MulticastGroups[] omits it and combines group/source/member/network-interface variants; requires parent-aware multicast membership identity.",
        "SearchTransitGatewayRoutes" => "Requires TransitGatewayRouteTableId and Filters; a complete unfiltered inventory search is not represented by an arbitrary mandatory filter, and AdditionalRoutesAvailable must be honored independently of NextToken.",
    }
}

fn required_next_token() -> Result<Paginator, NameError> {
    lowering::token(path, "NextToken", "NextToken")
}

fn regional_list(items: &str, key: &str) -> Result<OperationOverlay, NameError> {
    lowering::operation(
        OverlayClass::Enumerate,
        Scope::Region,
        items,
        lowering::keys(&[key])?,
        required_next_token()?,
    )
}

fn tagged_list(items: &str, key: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        tags: Some(path("Tags")?),
        ..regional_list(items, key)?
    })
}
fn regional_list_paged(items: &str, key: &str, size: i64) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay { page_size: Some(size), ..regional_list(items, key)? })
}
fn tagged_list_paged(items: &str, key: &str, size: i64) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay { page_size: Some(size), tags: Some(path("Tags")?), ..regional_list(items, key)? })
}

fn paged_tagged_list(items: &str, key: &str, size: i64) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        page_size: Some(size),
        ..tagged_list(items, key)?
    })
}
