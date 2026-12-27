use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeInstanceSqlHaStates" => plan!(
            Enumerate Region "Instances", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?),
        "DescribeInstanceStatus" => plan!(
            Enumerate Region "InstanceStatuses", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?,
            fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(true)), (path("IncludeAllInstances")?, FixedValue::Boolean(true))].into_iter().collect()),
        "DescribeInstanceTopology" => plan!(
            Enumerate Region "Instances", keys(&["InstanceId"])?, cursor("NextToken", "NextToken")?),
        "DescribeIpamByoasn" => plan!(
            Enumerate Region "Byoasns", keys(&["IpamId", "Asn"])?, cursor("NextToken", "NextToken")?),
        "DescribeIpamInternetRegistryAssociations" => plan!(
            Enumerate Region "IpamInternetRegistryAssociations", keys(&["IpamInternetRegistryAssociationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeIpamPolicies" => plan!(
            Enumerate Region "IpamPolicies", keys(&["IpamPolicyId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeIpamPoolAllocations" => plan!(
            Enumerate Region "IpamPoolAllocations", keys(&["IpamPoolAllocationId"])?, cursor("NextToken", "NextToken")?, tags: Some(path("Tags")?)),
        "DescribeIpamPools" => plan!(
            Enumerate Region "IpamPools", keys(&["IpamPoolId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpamPrefixListResolverTargets" => plan!(
            Enumerate Region "IpamPrefixListResolverTargets", keys(&["IpamPrefixListResolverTargetId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpamPrefixListResolvers" => plan!(
            Enumerate Region "IpamPrefixListResolvers", keys(&["IpamPrefixListResolverId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpamResourceDiscoveries" => plan!(
            Enumerate Region "IpamResourceDiscoveries", keys(&["IpamResourceDiscoveryId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpamResourceDiscoveryAssociations" => plan!(
            Enumerate Region "IpamResourceDiscoveryAssociations", keys(&["IpamResourceDiscoveryAssociationId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpamScopes" => plan!(
            Enumerate Region "IpamScopes", keys(&["IpamScopeId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpams" => plan!(
            Enumerate Region "Ipams", keys(&["IpamId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(100)),
        "DescribeIpv6Pools" => plan!(
            Enumerate Region "Ipv6Pools", keys(&["PoolId"])?, cursor("NextToken", "NextToken")?,
            tags: Some(path("Tags")?),
            page_size: Some(10)),
        "DescribeKeyPairs" => plan!(Enumerate Region "KeyPairs", keys(&["KeyPairId"])?, Paginator::None,
            tags: Some(path("Tags")?),
            fixed: [(path("IncludePublicKey")?, FixedValue::Boolean(false))].into_iter().collect()),
    })
}
