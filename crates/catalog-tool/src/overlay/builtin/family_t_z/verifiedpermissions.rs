use super::rows::{BindingSpec, FixedSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
    GetIdentitySource => "$", Key(&["policyStoreId", "identitySourceId"]), IDENTITY_SOURCE_FIELDS,
        bindings: &[BindingSpec::same("policyStoreId", "ListIdentitySources"), BindingSpec::same("identitySourceId", "ListIdentitySources")];
    GetPolicyStore => "$", Arn("arn"),
        &["policyStoreId", "arn", "description", "deletionProtection", "cedarVersion"],
        fixed: Some(FixedSpec::Boolean("tags", true)), tags: Some("tags"),
        bindings: &[BindingSpec::same("policyStoreId", "ListPolicyStores")];
    GetPolicyStoreAlias => "$", Arn("aliasArn"), POLICY_STORE_ALIAS_FIELDS,
        bindings: &[BindingSpec::same("aliasName", "ListPolicyStoreAliases")];
    ListIdentitySources => "identitySources", Key(&["policyStoreId", "identitySourceId"]),
        IDENTITY_SOURCE_FIELDS, tokens: NEXT_LOWER, page_size: Some(50),
        bindings: &[BindingSpec::same("policyStoreId", "ListPolicyStores")];
    ListPolicies => "policies", Key(&["policyStoreId", "policyId"]),
        &["policyStoreId", "policyId", "policyType", "effect", "name"], tokens: NEXT_LOWER,
        page_size: Some(50), bindings: &[BindingSpec::same("policyStoreId", "ListPolicyStores")];
    ListPolicyStoreAliases => "policyStoreAliases", Arn("aliasArn"), POLICY_STORE_ALIAS_FIELDS,
        tokens: NEXT_LOWER, page_size: Some(50);
    ListPolicyStores => "policyStores", Arn("arn"), &["policyStoreId", "arn", "description"],
        tokens: NEXT_LOWER, page_size: Some(50);
    ListPolicyTemplates => "policyTemplates", Key(&["policyStoreId", "policyTemplateId"]),
        &["policyStoreId", "policyTemplateId", "description", "name"], tokens: NEXT_LOWER,
        page_size: Some(50), bindings: &[BindingSpec::same("policyStoreId", "ListPolicyStores")];
};

reviewed_service! {
    "verifiedpermissions", ROWS;
    Mutating => "CreateIdentitySource CreatePolicy CreatePolicyStore CreatePolicyStoreAlias CreatePolicyTemplate DeleteIdentitySource DeletePolicy DeletePolicyStore DeletePolicyStoreAlias DeletePolicyTemplate PutSchema TagResource UntagResource UpdateIdentitySource UpdatePolicy UpdatePolicyStore UpdatePolicyTemplate";
    Missing("requests") => "BatchGetPolicy";
    Missing("policyStoreId, requests") => "BatchIsAuthorized BatchIsAuthorizedWithToken";
    Missing("policyStoreId, policyId") => "GetPolicy";
    Missing("policyStoreId, policyTemplateId") => "GetPolicyTemplate";
    Missing("policyStoreId") => "GetSchema IsAuthorized IsAuthorizedWithToken";
    TagOnly => "ListTagsForResource";
}

const IDENTITY_SOURCE_FIELDS: &[&str] =
    &["identitySourceId", "policyStoreId", "principalEntityType"];
const POLICY_STORE_ALIAS_FIELDS: &[&str] = &["aliasName", "policyStoreId", "aliasArn", "state"];
