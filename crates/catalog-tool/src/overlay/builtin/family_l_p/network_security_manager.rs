use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateDeployment, CreateDeploymentSnapshot, CreatePolicy, CreatePolicySnapshot, CreateRule,
        CreateRuleSnapshot, CreateScope, CreateScopeSnapshot, CreateTemplate,
        CreateTemplateSnapshot, DeleteAdminAccount, DeleteDeployment, DeletePolicy, DeleteRule,
        DeleteScope, DeleteTemplate, GenerateRuleConfiguration, PutAdminAccount, TagResource,
        UntagResource, UpdateDeployment, UpdatePolicy, UpdateRule, UpdateScope, UpdateTemplate,
    ],
    context("accountId") => [GetAdminAccount],
    context("templateIdentifier") => [GetTemplate, ListTemplateSnapshots],
    summary => [ListAdminAccounts, ListAggregateResourceSynchronizationStatuses, ListTemplates],
    context("resourceIdentifier") => [ListResourceAssociations],
    context("resourceArn") => [ListTagsForResource],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListEntityCoverages, ListProtectedResourceCoverages,
    ],
    defer("Deployment snapshots are version history, not current deployment configuration.") => [
        ListDeploymentSnapshots,
    ],
    defer("Policy snapshots are version history, not current policy configuration.") => [
        ListPolicySnapshots,
    ],
    defer("Rule snapshots are version history, not current rule configuration.") => [ListRuleSnapshots],
    defer("Scope snapshots are version history, not current scope configuration.") => [
        ListScopeSnapshots,
    ],
    defer("Resource synchronization responses are status records, not durable resource configuration.") => [
        ListResourceSynchronizationStatuses,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListScopes", "scopes", Id::Arn("scopeArn"), LowerNext,
        &["scopeArn", "scopeId", "scopeName", "status"]),
    inventory!(Region "ListPolicies", "policies", Id::Arn("policyArn"), LowerNext,
        &["policyArn", "policyId", "policyName", "status", "firewallType"]),
    inventory!(Region "ListRules", "rules", Id::Arn("ruleArn"), LowerNext,
        &["ruleArn", "ruleId", "ruleName", "firewallType", "ruleType", "status"]),
    inventory!(Region "ListDeployments", "deployments", Id::Arn("deploymentArn"), LowerNext,
        &["deploymentArn", "deploymentId", "deploymentName", "status"]),
    Resource {
        bindings: &[("deploymentIdentifier", "ListDeployments", "deploymentArn")],
        ..inventory!(Region "GetDeployment", "$", Id::Arn("deploymentArn"), None,
            &["deploymentArn", "deploymentId", "deploymentName", "status"])
    },
    Resource {
        bindings: &[("policyIdentifier", "ListPolicies", "policyArn")],
        ..inventory!(Region "GetPolicy", "$", Id::Arn("policyArn"), None,
            &["policyArn", "policyId", "policyName", "status", "firewallType"])
    },
    Resource {
        bindings: &[("ruleIdentifier", "ListRules", "ruleArn")],
        ..inventory!(Region "GetRule", "$", Id::Arn("ruleArn"), None,
            &["ruleArn", "ruleId", "ruleName", "firewallType", "ruleType", "status"])
    },
    Resource {
        bindings: &[("scopeIdentifier", "ListScopes", "scopeArn")],
        ..inventory!(Region "GetScope", "$", Id::Arn("scopeArn"), None,
            &["scopeArn", "scopeId", "scopeName", "status"])
    },
];

define_overlay!("network-security-manager", GROUPS, RESOURCES);
