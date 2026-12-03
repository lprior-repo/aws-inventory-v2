use super::super::{empty, lowering, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetCallerIdentity",
            OperationOverlay {
                scope: Some(Scope::Account),
                class: Some(OverlayClass::Enumerate),
                items: Some(ItemSelector::parse("$")?),
                identity: Some(Identity::Key(vec![path("Account")?])),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "GetAccessKeyInfo",
            lowering::deferred(
                "Output schema, stable identity, required inputs, and relationship fields are not yet individually reviewed.",
            ),
        ),
        (
            "GetDelegatedAccessToken",
            lowering::denied(DenyReason::Secret),
        ),
        ("GetFederationToken", lowering::denied(DenyReason::Secret)),
        ("GetScopedCredentials", lowering::denied(DenyReason::Secret)),
        ("GetWebIdentityToken", lowering::denied(DenyReason::Secret)),
    ])
}
