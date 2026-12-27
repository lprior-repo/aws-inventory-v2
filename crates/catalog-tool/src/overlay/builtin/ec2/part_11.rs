use super::super::lowering::{cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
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
    })
}
