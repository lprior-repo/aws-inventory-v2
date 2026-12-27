use super::super::lowering::{arn, cursor, from_binding, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator, TokenPair};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "GetTrustStore" => plan!(Expand Account "TrustStore", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Identifier", "ListTrustStores", "Id")?),
        "ListVpcOrigins" => plan!(Enumerate Account "VpcOriginList.Items", arn("Arn")?, Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("VpcOriginList.NextMarker")?,
                        optional: false,
                    }],
                    truncated: Some(path("VpcOriginList.IsTruncated")?),
                },
            fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "GetVpcOrigin" => plan!(Expand Account "VpcOrigin", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Id", "ListVpcOrigins", "Id")?),
        "GetDistribution" => plan!(Expand Account "Distribution", arn("ARN")?, Paginator::None,
            exclude_response_members: vec![
                path(
                        "Distribution.DistributionConfig.Origins.Items.CustomHeaders.Items.HeaderValue",
                    )?,
                path("Distribution.DistributionConfig.Comment")?,
                path(
                        "Distribution.DistributionConfig.TenantConfig.ParameterDefinitions.Definition.StringSchema.Comment",
                    )?,
                path(
                        "Distribution.DistributionConfig.TenantConfig.ParameterDefinitions.Definition.StringSchema.DefaultValue",
                    )?,
            ],
            bind: from_binding("Id", "ListDistributions", "Id")?),
        "ListDistributions" => plan!(
            Enumerate Account "DistributionList.Items", arn("ARN")?, cursor("Marker", "DistributionList.NextMarker")?,
            exclude_response_members: vec![
                path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                path("DistributionList.Items.Comment")?,
                ]),
    })
}
