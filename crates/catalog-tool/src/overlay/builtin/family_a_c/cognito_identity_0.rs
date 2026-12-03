use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateIdentityPool",
            &["IdentityPoolName", "AllowUnauthenticatedIdentities"],
            "Creates a new identity pool. The identity pool is a store of user identity information that is specific to your Amazon Web Services account. The keys for SupportedLoginProviders are as follows: Facebook: graph.facebook.com…",
        ),
        reviewed_missing_binding(
            "DeleteIdentities",
            &["IdentityIdsToDelete"],
            "Deletes identities from an identity pool. You can specify a list of 1-60 identities that you want to delete. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        reviewed_missing_binding(
            "DeleteIdentityPool",
            &["IdentityPoolId"],
            "Deletes an identity pool. Once a pool is deleted, users will not be able to authenticate with the pool. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        reviewed_missing_binding(
            "DescribeIdentity",
            &["IdentityId"],
            "Returns metadata related to the given identity, including when the identity was created and any associated linked logins. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        (
            "DescribeIdentityPool",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("IdentityPoolId")?,
                    Binding::From {
                        operation: name("ListIdentityPools")?,
                        path: path("IdentityPoolId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("IdentityPoolTags")?),
                queryable: vec![path("IdentityPoolId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("IdentityPoolId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        reviewed_missing_binding(
            "GetCredentialsForIdentity",
            &["IdentityId"],
            "Returns credentials for the provided identity ID. Any provided logins will be validated against supported login providers. If the token is for cognito-identity.amazonaws.com , it will be passed through to Security Token Service…",
        ),
        ("GetId", denied(DenyReason::Mutating)),
        reviewed_missing_binding(
            "GetIdentityPoolRoles",
            &["IdentityPoolId"],
            "Gets the roles for an identity pool. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        reviewed_missing_binding(
            "GetOpenIdToken",
            &["IdentityId"],
            "Gets an OpenID token, using a known Cognito ID. This known Cognito ID is returned by GetId . You can optionally add additional logins for the identity. Supplying multiple logins creates an implicit link. The OpenID token is valid…",
        ),
        reviewed_missing_binding(
            "GetOpenIdTokenForDeveloperIdentity",
            &["IdentityPoolId", "Logins"],
            "Registers (or retrieves) a Cognito IdentityId and an OpenID Connect token for a user authenticated by your backend authentication process. Supplying multiple logins will create an implicit linked account. You can only specify one…",
        ),
        reviewed_missing_binding(
            "GetPrincipalTagAttributeMap",
            &["IdentityPoolId", "IdentityProviderName"],
            "Use GetPrincipalTagAttributeMap to list all mappings between PrincipalTags and user attributes.",
        ),
        reviewed_missing_binding(
            "ListIdentities",
            &["IdentityPoolId", "MaxResults"],
            "Lists the identities in an identity pool. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        (
            "ListIdentityPools",
            OperationOverlay {
                fixed: [(path("MaxResults")?, FixedValue::Integer(60))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("IdentityPoolId")?],
                ..read(
                    "IdentityPools",
                    Identity::Key(vec![path("IdentityPoolId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceArn"],
            "Lists the tags that are assigned to an Amazon Cognito identity pool. A tag is a label that you can apply to identity pools to categorize and manage them in different ways, such as by purpose, owner, environment, or other…",
        ),
        reviewed_missing_binding(
            "LookupDeveloperIdentity",
            &["IdentityPoolId"],
            "Retrieves the IdentityID associated with a DeveloperUserIdentifier or the list of DeveloperUserIdentifier values associated with an IdentityId for an existing identity. Either IdentityID or DeveloperUserIdentifier must not be…",
        ),
        reviewed_missing_binding(
            "MergeDeveloperIdentities",
            &[
                "SourceUserIdentifier",
                "DestinationUserIdentifier",
                "DeveloperProviderName",
                "IdentityPoolId",
            ],
            "Merges two users having different IdentityId s, existing in the same identity pool, and identified by the same developer provider. You can use this action to request that discrete users be merged and identified as a single user…",
        ),
        reviewed_missing_binding(
            "SetIdentityPoolRoles",
            &["IdentityPoolId", "Roles"],
            "Sets the roles for an identity pool. These roles are used when making calls to GetCredentialsForIdentity action. You must use Amazon Web Services developer credentials to call this operation.",
        ),
        reviewed_missing_binding(
            "SetPrincipalTagAttributeMap",
            &["IdentityPoolId", "IdentityProviderName"],
            "You can use this operation to use default (username and clientID) attribute or custom attribute mappings.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceArn", "Tags"],
            "Assigns a set of tags to the specified Amazon Cognito identity pool. A tag is a label that you can use to categorize and manage identity pools in different ways, such as by purpose, owner, environment, or other criteria. Each tag…",
        ),
        reviewed_missing_binding(
            "UnlinkDeveloperIdentity",
            &[
                "IdentityId",
                "IdentityPoolId",
                "DeveloperProviderName",
                "DeveloperUserIdentifier",
            ],
            "Unlinks a DeveloperUserIdentifier from an existing identity. Unlinked developer users will be considered new identities next time they are seen. If, for a given Cognito identity, you remove all federated identities as well as the…",
        ),
        reviewed_missing_binding(
            "UnlinkIdentity",
            &["IdentityId", "Logins", "LoginsToRemove"],
            "Unlinks a federated identity from an existing account. Unlinked logins will be considered new identities next time they are seen. Removing the last linked login will make this identity inaccessible. This is a public API. You do…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceArn", "TagKeys"],
            "Removes the specified tags from the specified Amazon Cognito identity pool. You can use this action up to 5 times per second, per account",
        ),
        reviewed_missing_binding(
            "UpdateIdentityPool",
            &[
                "IdentityPoolId",
                "IdentityPoolName",
                "AllowUnauthenticatedIdentities",
            ],
            "Updates the configuration of an identity pool. If you don't provide a value for a parameter, Amazon Cognito sets it to its default value. You must use Amazon Web Services developer credentials to call this operation.",
        ),
    ])
}
