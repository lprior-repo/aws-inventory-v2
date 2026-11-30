use super::super::{empty, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeConversionTasks",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Content)),
                ..empty()
            },
        ),
        (
            "DescribeInstanceTypes",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
                ..empty()
            },
        ),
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
        (
            "GetPasswordData",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
    ])
}
