use super::super::{empty, lowering::denied, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("DescribeConversionTasks", denied(DenyReason::Content)),
        ("DescribeInstanceTypes", denied(DenyReason::ReferenceData)),
        (
            "DescribeVerifiedAccessTrustProviders",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("VerifiedAccessTrustProviders")?),
                identity: Some(Identity::Key(vec![path("VerifiedAccessTrustProviderId")?])),
                exclude_response_members: vec![path(
                    "VerifiedAccessTrustProviders.OidcOptions.ClientSecret",
                )?],
                tags: Some(path("Tags")?),
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("NextToken")?,
                    output: path("NextToken")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        ("GetPasswordData", denied(DenyReason::Secret)),
    ])
}
