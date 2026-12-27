use super::lowering::{keys, operations, plan};
use crate::overlay::Paginator;

super::lowering::reviewed_service! {
    "sts", "2026-11-14", "Automated model review; no human approval";
    plans operations! {
        "GetCallerIdentity" => plan!(Enumerate Account "$", keys(&["Account"])?, Paginator::None),
    }?;
    deny {
        Secret => [
            GetDelegatedAccessToken, GetFederationToken, GetScopedCredentials, GetWebIdentityToken,
        ],
    }
    defer {
        "GetAccessKeyInfo" => "Output schema, stable identity, required inputs, and relationship fields are not yet individually reviewed.",
    }
}
