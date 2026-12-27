use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateDeployment,
            CreateDeploymentSnapshot,
            CreatePolicy,
            CreatePolicySnapshot,
            CreateRule,
            CreateRuleSnapshot,
            CreateScope,
            CreateScopeSnapshot,
            CreateTemplate,
            CreateTemplateSnapshot,
            DeleteAdminAccount,
            DeleteDeployment,
            DeletePolicy,
            DeleteRule,
            DeleteScope,
            DeleteTemplate,
            GenerateRuleConfiguration,
            PutAdminAccount,
            TagResource,
            UntagResource,
            UpdateDeployment,
            UpdatePolicy,
            UpdateRule,
            UpdateScope,
            UpdateTemplate
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetAdminAccount], "accountId"),
    Group::context(
        ops![GetTemplate, ListTemplateSnapshots],
        "templateIdentifier",
    ),
    Group::summary(ops![
        ListAdminAccounts,
        ListAggregateResourceSynchronizationStatuses,
        ListTemplates
    ]),
    Group::context(ops![ListResourceAssociations], "resourceIdentifier"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
    Group::defer(
        ops![ListEntityCoverages, ListProtectedResourceCoverages],
        "No ARN member or modeled identifiers provide a reviewed inventory identity.",
    ),
    Group::defer(
        ops![ListDeploymentSnapshots],
        "Deployment snapshots are version history, not current deployment configuration.",
    ),
    Group::defer(
        ops![ListPolicySnapshots],
        "Policy snapshots are version history, not current policy configuration.",
    ),
    Group::defer(
        ops![ListRuleSnapshots],
        "Rule snapshots are version history, not current rule configuration.",
    ),
    Group::defer(
        ops![ListScopeSnapshots],
        "Scope snapshots are version history, not current scope configuration.",
    ),
    Group::defer(
        ops![ListResourceSynchronizationStatuses],
        "Resource synchronization responses are status records, not durable resource configuration.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListScopes",
        "scopes",
        Id::Arn("scopeArn"),
        Some(("nextToken", "nextToken")),
        &["scopeArn", "scopeId", "scopeName", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListPolicies",
        "policies",
        Id::Arn("policyArn"),
        Some(("nextToken", "nextToken")),
        &[
            "policyArn",
            "policyId",
            "policyName",
            "status",
            "firewallType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListRules",
        "rules",
        Id::Arn("ruleArn"),
        Some(("nextToken", "nextToken")),
        &[
            "ruleArn",
            "ruleId",
            "ruleName",
            "firewallType",
            "ruleType",
            "status",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListDeployments",
        "deployments",
        Id::Arn("deploymentArn"),
        Some(("nextToken", "nextToken")),
        &["deploymentArn", "deploymentId", "deploymentName", "status"],
        None,
    ),
    Resource {
        bindings: &[("deploymentIdentifier", "ListDeployments", "deploymentArn")],
        ..Resource::regional_inventory(
            "GetDeployment",
            "$",
            Id::Arn("deploymentArn"),
            None,
            &["deploymentArn", "deploymentId", "deploymentName", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("policyIdentifier", "ListPolicies", "policyArn")],
        ..Resource::regional_inventory(
            "GetPolicy",
            "$",
            Id::Arn("policyArn"),
            None,
            &[
                "policyArn",
                "policyId",
                "policyName",
                "status",
                "firewallType",
            ],
            None,
        )
    },
    Resource {
        bindings: &[("ruleIdentifier", "ListRules", "ruleArn")],
        ..Resource::regional_inventory(
            "GetRule",
            "$",
            Id::Arn("ruleArn"),
            None,
            &[
                "ruleArn",
                "ruleId",
                "ruleName",
                "firewallType",
                "ruleType",
                "status",
            ],
            None,
        )
    },
    Resource {
        bindings: &[("scopeIdentifier", "ListScopes", "scopeArn")],
        ..Resource::regional_inventory(
            "GetScope",
            "$",
            Id::Arn("scopeArn"),
            None,
            &["scopeArn", "scopeId", "scopeName", "status"],
            None,
        )
    },
];

define_overlay!("network-security-manager", GROUPS, RESOURCES);
