use super::{Policy, reviewed, verifiedpermissions_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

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
        &[
            (
                "CreateIdentitySource CreatePolicy CreatePolicyStore CreatePolicyStoreAlias CreatePolicyTemplate DeleteIdentitySource DeletePolicy DeletePolicyStore DeletePolicyStoreAlias DeletePolicyTemplate PutSchema TagResource UntagResource UpdateIdentitySource UpdatePolicy UpdatePolicyStore UpdatePolicyTemplate",
                Policy::Mutating,
            ),
            ("BatchGetPolicy", Policy::Missing("requests")),
            (
                "BatchIsAuthorized BatchIsAuthorizedWithToken",
                Policy::Missing("policyStoreId, requests"),
            ),
            ("GetPolicy", Policy::Missing("policyStoreId, policyId")),
            (
                "GetPolicyTemplate",
                Policy::Missing("policyStoreId, policyTemplateId"),
            ),
            (
                "GetSchema IsAuthorized IsAuthorizedWithToken",
                Policy::Missing("policyStoreId"),
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
