use super::rows::{BindingSpec, FixedSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "GetIdentitySource",
        "$",
        &["policyStoreId", "identitySourceId"],
        None,
        &["identitySourceId", "policyStoreId", "principalEntityType"],
    )
    .bind(&[
        BindingSpec::From("policyStoreId", "ListIdentitySources", "policyStoreId"),
        BindingSpec::From(
            "identitySourceId",
            "ListIdentitySources",
            "identitySourceId",
        ),
    ]),
    Row::arn(
        "GetPolicyStore",
        "$",
        "arn",
        None,
        &[
            "policyStoreId",
            "arn",
            "description",
            "deletionProtection",
            "cedarVersion",
        ],
    )
    .fixed(&[FixedSpec::Boolean("tags", true)])
    .tags("tags")
    .bind(&[BindingSpec::From(
        "policyStoreId",
        "ListPolicyStores",
        "policyStoreId",
    )]),
    Row::arn(
        "GetPolicyStoreAlias",
        "$",
        "aliasArn",
        None,
        &["aliasName", "policyStoreId", "aliasArn", "state"],
    )
    .bind(&[BindingSpec::From(
        "aliasName",
        "ListPolicyStoreAliases",
        "aliasName",
    )]),
    Row::key(
        "ListIdentitySources",
        "identitySources",
        &["policyStoreId", "identitySourceId"],
        Some(("nextToken", "nextToken")),
        &["identitySourceId", "policyStoreId", "principalEntityType"],
    )
    .bind(&[BindingSpec::From(
        "policyStoreId",
        "ListPolicyStores",
        "policyStoreId",
    )])
    .page(50),
    Row::key(
        "ListPolicies",
        "policies",
        &["policyStoreId", "policyId"],
        Some(("nextToken", "nextToken")),
        &["policyStoreId", "policyId", "policyType", "effect", "name"],
    )
    .bind(&[BindingSpec::From(
        "policyStoreId",
        "ListPolicyStores",
        "policyStoreId",
    )])
    .page(50),
    Row::arn(
        "ListPolicyStoreAliases",
        "policyStoreAliases",
        "aliasArn",
        Some(("nextToken", "nextToken")),
        &["aliasName", "policyStoreId", "aliasArn", "state"],
    )
    .page(50),
    Row::arn(
        "ListPolicyStores",
        "policyStores",
        "arn",
        Some(("nextToken", "nextToken")),
        &["policyStoreId", "arn", "description"],
    )
    .page(50),
    Row::key(
        "ListPolicyTemplates",
        "policyTemplates",
        &["policyStoreId", "policyTemplateId"],
        Some(("nextToken", "nextToken")),
        &["policyStoreId", "policyTemplateId", "description", "name"],
    )
    .bind(&[BindingSpec::From(
        "policyStoreId",
        "ListPolicyStores",
        "policyStoreId",
    )])
    .page(50),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
