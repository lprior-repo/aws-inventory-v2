use super::{Policy, reviewed, verifiedpermissions_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "verifiedpermissions",
        verifiedpermissions_plans_1::plans()?,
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
