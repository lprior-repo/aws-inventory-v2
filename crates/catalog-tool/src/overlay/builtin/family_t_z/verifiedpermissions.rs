use super::{reviewed, verifiedpermissions_plans_1};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "verifiedpermissions",
        vec![
            (
                "GetIdentitySource",
                verifiedpermissions_plans_1::get_identity_source()?,
            ),
            (
                "GetPolicyStore",
                verifiedpermissions_plans_1::get_policy_store()?,
            ),
            (
                "GetPolicyStoreAlias",
                verifiedpermissions_plans_1::get_policy_store_alias()?,
            ),
            (
                "ListIdentitySources",
                verifiedpermissions_plans_1::list_identity_sources()?,
            ),
            (
                "ListPolicies",
                verifiedpermissions_plans_1::list_policies()?,
            ),
            (
                "ListPolicyStoreAliases",
                verifiedpermissions_plans_1::list_policy_store_aliases()?,
            ),
            (
                "ListPolicyStores",
                verifiedpermissions_plans_1::list_policy_stores()?,
            ),
            (
                "ListPolicyTemplates",
                verifiedpermissions_plans_1::list_policy_templates()?,
            ),
        ],
        &[(
            DenyReason::Mutating,
            &[
                "CreateIdentitySource",
                "CreatePolicy",
                "CreatePolicyStore",
                "CreatePolicyStoreAlias",
                "CreatePolicyTemplate",
                "DeleteIdentitySource",
                "DeletePolicy",
                "DeletePolicyStore",
                "DeletePolicyStoreAlias",
                "DeletePolicyTemplate",
                "PutSchema",
                "TagResource",
                "UntagResource",
                "UpdateIdentitySource",
                "UpdatePolicy",
                "UpdatePolicyStore",
                "UpdatePolicyTemplate",
            ],
        )],
        &[
            (
                "Missing executable inventory binding for requests: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchGetPolicy"],
            ),
            (
                "Missing executable inventory binding for policyStoreId, requests: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchIsAuthorized", "BatchIsAuthorizedWithToken"],
            ),
            (
                "Missing executable inventory binding for policyStoreId, policyId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetPolicy"],
            ),
            (
                "Missing executable inventory binding for policyStoreId, policyTemplateId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetPolicyTemplate"],
            ),
            (
                "Missing executable inventory binding for policyStoreId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetSchema", "IsAuthorized", "IsAuthorizedWithToken"],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &["ListTagsForResource"],
            ),
        ],
    )
}
