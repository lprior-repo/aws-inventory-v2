super::lowering::reviewed_service! {
    "sts", "2026-11-14", "Automated model review; no human approval";
    plans [part_0];
    deny {
        Secret => [
            GetDelegatedAccessToken, GetFederationToken, GetScopedCredentials, GetWebIdentityToken,
        ],
    }
    defer {
        "GetAccessKeyInfo" => "Output schema, stable identity, required inputs, and relationship fields are not yet individually reviewed.",
    }
}
