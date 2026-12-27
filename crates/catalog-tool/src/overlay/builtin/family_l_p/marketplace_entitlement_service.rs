define_overlay! { "marketplace-entitlement-service";
    defer("GetEntitlements requires seller ProductCode; no product discovery or account-scoped inventory operation supplies it.") => [
        GetEntitlements,
    ],
}
