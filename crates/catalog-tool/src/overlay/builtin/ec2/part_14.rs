use super::super::lowering::{cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeVerifiedAccessTrustProviders" => plan!(
            Enumerate Region "VerifiedAccessTrustProviders", keys(&["VerifiedAccessTrustProviderId"])?, cursor("NextToken", "NextToken")?,
            exclude_response_members: vec![path(
                    "VerifiedAccessTrustProviders.OidcOptions.ClientSecret",
                )?],
            tags: Some(path("Tags")?)),
    })
}
