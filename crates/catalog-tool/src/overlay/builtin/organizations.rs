use super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::path;
use crate::overlay::{FixedValue, Identity, IdentityField, Paginator};

super::lowering::reviewed_service! {
    "organizations", "2026-11-15", "Automated Sol model review; no human approval";
    plans operations! {
        "DescribeAccount" => plan!(Expand Account "Account", arn("Arn")?, Paginator::None,
            bind: from_binding("AccountId", "ListAccounts", "Id")?,
            exclude_response_members: vec![path("Account.Email")?]),
        "DescribeCreateAccountStatus" => plan!(Expand Account "CreateAccountStatus", keys(&["Id"])?, Paginator::None,
            bind: from_binding("CreateAccountRequestId", "ListCreateAccountStatus", "Id")?),
        "DescribeOrganization" => plan!(Enumerate Account "Organization", arn("Arn")?, Paginator::None,
            exclude_response_members: vec![path("Organization.MasterAccountEmail")?]),
        "DescribeResourcePolicy" => plan!(
            Enumerate Account "ResourcePolicy", arn("ResourcePolicySummary.Arn")?, Paginator::None),
        "ListAWSServiceAccessForOrganization" => plan!(
            Enumerate Account "EnabledServicePrincipals", keys(&["ServicePrincipal"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListAccounts" => plan!(Enumerate Account "Accounts", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20),
            exclude_response_members: vec![path("Accounts.Email")?]),
        "ListCreateAccountStatus" => plan!(
            Enumerate Account "CreateAccountStatuses", keys(&["Id"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListDelegatedAdministrators" => plan!(
            Enumerate Account "DelegatedAdministrators", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20),
            exclude_response_members: vec![path("DelegatedAdministrators.Email")?]),
        "ListInboundResponsibilityTransfers" => plan!(
            Enumerate Account "ResponsibilityTransfers", arn("Arn")?, cursor("NextToken", "NextToken")?,
            fixed: [(path("Type")?, FixedValue::String("BILLING".to_owned())), (path("MaxResults")?, FixedValue::Integer(20))].into_iter().collect(),
            exclude_response_members: vec![path("ResponsibilityTransfers.Source.ManagementAccountEmail")?, path("ResponsibilityTransfers.Target.ManagementAccountEmail")?]),
        "ListOutboundResponsibilityTransfers" => plan!(
            Enumerate Account "ResponsibilityTransfers", arn("Arn")?, cursor("NextToken", "NextToken")?,
            fixed: [(path("Type")?, FixedValue::String("BILLING".to_owned())), (path("MaxResults")?, FixedValue::Integer(20))].into_iter().collect(),
            exclude_response_members: vec![path("ResponsibilityTransfers.Source.ManagementAccountEmail")?, path("ResponsibilityTransfers.Target.ManagementAccountEmail")?]),
        "ListRoots" => plan!(Enumerate Account "Roots", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListDelegatedServicesForAccount" => plan!(Expand Account "DelegatedServices", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("AccountId")?),
            IdentityField::Selected(path("ServicePrincipal")?),
        ]), cursor("NextToken", "NextToken")?,
            bind: from_binding("AccountId", "ListDelegatedAdministrators", "Id")?),
    }?;
    deny {
        Content => [
            DescribeHandshake, ListHandshakesForAccount, ListHandshakesForOrganization,
        ],
        Mutating => [
            AcceptHandshake, AttachPolicy, CancelHandshake, CloseAccount, CreateAccount,
            CreateGovCloudAccount, CreateOrganization, CreateOrganizationalUnit, CreatePolicy,
            DeclineHandshake, DeleteOrganization, DeleteOrganizationalUnit, DeletePolicy,
            DeleteResourcePolicy, DeregisterDelegatedAdministrator, DetachPolicy,
            DisableAWSServiceAccess, DisablePolicyType, EnableAWSServiceAccess, EnableAllFeatures,
            EnablePolicyType, InviteAccountToOrganization,
            InviteOrganizationToTransferResponsibility, LeaveOrganization, MoveAccount,
            PutResourcePolicy, RegisterDelegatedAdministrator, RemoveAccountFromOrganization,
            TagResource, TerminateResponsibilityTransfer, UntagResource, UpdateOrganizationalUnit,
            UpdatePolicy, UpdateResponsibilityTransfer,
        ],
    }
    defer {
        "DescribeEffectivePolicy" => "EffectivePolicy contains management configuration, not workload content. Required scalar PolicyType needs fan-out over all 13 modeled EffectivePolicyType values; optional TargetId should bind ListAccounts.Id for management-account collection. Current fixed arrays cannot fan out a scalar. EffectivePolicy.TargetId plus PolicyType supplies identity once supported. SCP and RCP are not supported by this API.",
        "DescribeOrganizationalUnit" => "Required OrganizationalUnitId must bind ListOrganizationalUnitsForParent.OrganizationalUnits.Id; exhaustive OU discovery needs bounded recursive parent traversal, which the binding schema rejects. Output OrganizationalUnit.Arn supplies identity once the complete source exists.",
        "DescribePolicy" => "Policy.Content is organization policy configuration, not workload content. Required PolicyId needs the complete ListPolicies.Policies.Id source, currently blocked by scalar policy-type fan-out. Output Policy.PolicySummary.Arn supplies identity. No fixed policy ID or one-policy-type shortcut is authorized.",
        "DescribeResponsibilityTransfer" => "Required Id needs the union of ListInboundResponsibilityTransfers.Id and ListOutboundResponsibilityTransfers.Id. Current binding accepts one source only; selecting either loses transfers in the other direction. Output ResponsibilityTransfer.Arn supplies identity.",
        "ListAccountsForParent" => "Lists immediate accounts only. Required ParentId needs the union of ListRoots.Id and every recursively discovered organizational unit Id; roots-only binding omits nested accounts. ParentId is absent from returned Accounts items, so membership edges also require preserved request-parent context. ListAccounts remains the exhaustive account inventory source.",
        "ListAccountsWithInvalidEffectivePolicy" => "Required scalar PolicyType needs fan-out over all 13 modeled EffectivePolicyType values. Returned Accounts have Arn identities, but the response-level PolicyType must be retained to represent which policy type is invalid. Fixed arrays are not scalar fan-out and a single type is incomplete.",
        "ListChildren" => "Required ParentId needs roots plus all recursively discovered OUs; required ChildType needs both ACCOUNT and ORGANIZATIONAL_UNIT scalar invocations. Children contains Id and Type but no parent ID. Complete traversal and parent-child edges need bounded recursion, source unions, enum fan-out and request-parent context, none expressible by current binding and identity tables.",
        "ListEffectivePolicyValidationErrors" => "Required AccountId can bind ListAccounts.Id but scalar PolicyType needs all 13 EffectivePolicyType values. Error items omit both request identity fields, while response-level AccountId, PolicyType, Path and EvaluationTimestamp must be retained. Need request/response context in diagnostic identity and contributed-policy relations; exclude EvaluationTimestamp from change hashing once representable.",
        "ListOrganizationalUnitsForParent" => "Required ParentId must start at ListRoots.Id and recursively consume returned OrganizationalUnits.Id. The schema permits one nonrecursive source and rejects self-bindings/cycles; a roots-only grant silently misses nested OUs. Need bounded recursive union traversal, duplicate/cycle detection and preserved ParentId for hierarchy edges. Items provide Arn identity.",
        "ListParents" => "Required ChildId needs the union of all ListAccounts.Id and recursively discovered OU Id values. Parents items contain only parent Id and Type, not the queried child. Parent identity alone merges distinct memberships. Need source unions plus request-child identity/edge context and single-parent validation; binding accounts only would omit OU-parent relationships.",
        "ListPolicies" => "Required Filter is a scalar PolicyType with 15 modeled values. Need reviewed scalar enum fan-out; a fixed string array is not a valid Filter. ListRoots.PolicyTypes exposes enabled root types, not an exhaustive stored-policy source for every modeled type. Policies items provide Arn identity once all types can be enumerated.",
        "ListPoliciesForTarget" => "Required TargetId needs roots, accounts and recursively discovered OUs; required Filter needs all 15 scalar PolicyType values. Policies items omit TargetId, so policy attachment edges require request-target context. Need source unions, complete OU traversal, scalar enum fan-out and contextual relationships; no one-target or one-type narrowing.",
        "ListTagsForResource" => "ResourceId documentation covers accounts, roots, OUs and policies; modeled TaggableResourceId additionally accepts resource-policy and responsibility-transfer IDs. Complete source union is unavailable. Tags items contain only Key and Value, so identity and resource-tag attachment must preserve the queried ResourceId; a Key-only identity collides across resources. NextToken pagination has no MaxResults member.",
        "ListTargetsForPolicy" => "Required PolicyId depends on exhaustive ListPolicies discovery, currently blocked by scalar enum fan-out. Targets items provide target Arn but omit PolicyId; policy-target attachment edges require preserved request-policy context rather than merging attachments by target ARN.",
    }
}
