reviewed_service! {
    "iam-toolbox", vec![];
    defer "GetRequestAuthorizationDetails requires caller-provided authorizationId with no callable parent; requestContext, evaluations and policies describe a caller-specific authorization analysis, not account-owned resource inventory, and may contain sensitive policy/context data." => [GetRequestAuthorizationDetails GetRequestAuthorizationPolicy];
}
