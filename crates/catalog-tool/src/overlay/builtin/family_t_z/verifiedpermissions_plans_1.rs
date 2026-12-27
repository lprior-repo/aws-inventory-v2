use super::rows::{NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_key(
        "GetIdentitySource",
        "$",
        &["policyStoreId", "identitySourceId"],
        &["identitySourceId", "policyStoreId", "principalEntityType"],
    )
    .same2(
        ("policyStoreId", "ListIdentitySources"),
        ("identitySourceId", "ListIdentitySources"),
    ),
    Row::get_arn(
        "GetPolicyStore",
        "$",
        "arn",
        &[
            "policyStoreId",
            "arn",
            "description",
            "deletionProtection",
            "cedarVersion",
        ],
    )
    .fixed_bool("tags", true)
    .tags("tags")
    .same("policyStoreId", "ListPolicyStores"),
    Row::get_arn(
        "GetPolicyStoreAlias",
        "$",
        "aliasArn",
        &["aliasName", "policyStoreId", "aliasArn", "state"],
    )
    .same("aliasName", "ListPolicyStoreAliases"),
    Row::list_key(
        "ListIdentitySources",
        "identitySources",
        &["policyStoreId", "identitySourceId"],
        NEXT_LOWER,
        50,
        &["identitySourceId", "policyStoreId", "principalEntityType"],
    )
    .same("policyStoreId", "ListPolicyStores"),
    Row::list_key(
        "ListPolicies",
        "policies",
        &["policyStoreId", "policyId"],
        NEXT_LOWER,
        50,
        &["policyStoreId", "policyId", "policyType", "effect", "name"],
    )
    .same("policyStoreId", "ListPolicyStores"),
    Row::list_arn(
        "ListPolicyStoreAliases",
        "policyStoreAliases",
        "aliasArn",
        NEXT_LOWER,
        50,
        &["aliasName", "policyStoreId", "aliasArn", "state"],
    ),
    Row::list_arn(
        "ListPolicyStores",
        "policyStores",
        "arn",
        NEXT_LOWER,
        50,
        &["policyStoreId", "arn", "description"],
    ),
    Row::list_key(
        "ListPolicyTemplates",
        "policyTemplates",
        &["policyStoreId", "policyTemplateId"],
        NEXT_LOWER,
        50,
        &["policyStoreId", "policyTemplateId", "description", "name"],
    )
    .same("policyStoreId", "ListPolicyStores"),
];
