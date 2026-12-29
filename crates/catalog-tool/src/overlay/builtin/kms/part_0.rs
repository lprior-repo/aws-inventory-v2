use super::super::lowering::{arn, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{Identity, IdentityField, NameError, OperationOverlay, Paginator, TokenPair};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    operations! {
        "ListKeys" => plan!(
            Enumerate Region "Keys", arn("KeyArn")?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("Truncated")?) },
            page_size: Some(100)),
        "ListAliases" => plan!(
            Enumerate Region "Aliases", arn("AliasArn")?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("Truncated")?) },
            page_size: Some(50)),
        "DescribeKey" => plan!(
            Expand Region "KeyMetadata", arn("Arn")?, Paginator::None,
            bind: from_binding("KeyId", "ListKeys", "KeyArn")?),
        "DescribeCustomKeyStores" => plan!(
            Enumerate Region "CustomKeyStores", keys(&["CustomKeyStoreId"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("Truncated")?) },
            page_size: Some(50)),
        "ListGrants" => plan!(
            Expand Region "Grants", keys(&["KeyId", "GrantId"])?, Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("Truncated")?) },
            page_size: Some(50),
            bind: from_binding("KeyId", "ListKeys", "KeyArn")?),
        "ListKeyPolicies" => plan!(
            Expand Region "PolicyNames", Identity::CorrelatedKey(vec![IdentityField::Request(path("KeyId")?), IdentityField::Selected(path("$")?)]), Paginator::Tokens { pairs: vec![TokenPair { input: path("Marker")?, output: path("NextMarker")?, optional: false }], truncated: Some(path("Truncated")?) },
            bind: from_binding("KeyId", "ListKeys", "KeyArn")?),
    }
}

#[cfg(test)]
mod tests {
    use super::operations;
    use crate::overlay::NameError;

    #[test]
    fn kms_page_sizes_use_reviewed_operation_limits() -> Result<(), NameError> {
        let operations = operations()?;
        for (operation, size) in [
            ("ListKeys", 100),
            ("ListAliases", 50),
            ("DescribeCustomKeyStores", 50),
            ("ListGrants", 50),
        ] {
            assert!(
                operations
                    .iter()
                    .any(|(name, overlay)| *name == operation && overlay.page_size == Some(size)),
                "{operation} must use reviewed page size {size}"
            );
        }
        Ok(())
    }
}
