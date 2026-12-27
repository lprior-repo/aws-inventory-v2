mod part_0;
mod part_1;
mod part_10;
mod part_11;
mod part_12;
mod part_13;
mod part_14;
mod part_15;
mod part_2;
mod part_3;
mod part_4;
mod part_5;
mod part_6;
mod part_7;
mod part_8;
mod part_9;
use super::{lowering, path};
use crate::overlay::{NameError, Paginator, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "ec2",
        "2026-11-15",
        "Automated Sol (openai-codex/gpt-6.1-sol) model review; no human approval; not protocol/emulator verified",
        &[
            part_0::operations,
            part_1::operations,
            part_2::operations,
            part_3::operations,
            part_4::operations,
            part_5::operations,
            part_6::operations,
            part_7::operations,
            part_8::operations,
            part_9::operations,
            part_10::operations,
            part_11::operations,
            part_12::operations,
            part_13::operations,
            part_14::operations,
            part_15::operations,
        ],
        &[
            (
                DenyReason::Content,
                &[
                    "DescribeConversionTasks",
                    "DescribeImportImageTasks",
                    "DescribeImportSnapshotTasks",
                    "DescribeLaunchTemplateVersions",
                    "DescribeSpotFleetRequests",
                    "DescribeSpotInstanceRequests",
                    "GetAwsNetworkPerformanceData",
                    "GetCapacityManagerMetricData",
                    "GetCapacityManagerMetricDimensions",
                    "GetConsoleOutput",
                    "GetConsoleScreenshot",
                    "GetInstanceUefiData",
                    "GetLaunchTemplateData",
                ],
            ),
            (
                DenyReason::ReferenceData,
                &[
                    "DescribeAvailabilityZones",
                    "DescribeCapacityBlockExtensionOfferings",
                    "DescribeCapacityBlockOfferings",
                    "DescribeHostReservationOfferings",
                    "DescribeInstanceTypeOfferings",
                    "DescribeInstanceTypes",
                    "DescribePrefixLists",
                    "DescribeReservedInstancesOfferings",
                    "DescribeScheduledInstanceAvailability",
                    "DescribeSpotPriceHistory",
                    "DescribeVpcEndpointServices",
                    "GetCapacityManagerSupportabilityScores",
                    "GetHostReservationPurchasePreview",
                    "GetInstanceTypesFromInstanceRequirements",
                    "GetReservedInstancesExchangeQuote",
                    "GetSpotPlacementScores",
                    "GetVpnConnectionDeviceTypes",
                ],
            ),
            (
                DenyReason::Secret,
                &[
                    "DescribeIpamExternalResourceVerificationTokens",
                    "GetPasswordData",
                    "GetVpnConnectionDeviceSampleConfiguration",
                ],
            ),
        ],
        deferrals! {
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
        },
    )
}

fn required_next_token() -> Result<Paginator, NameError> {
    lowering::token(path, "NextToken", "NextToken")
}
