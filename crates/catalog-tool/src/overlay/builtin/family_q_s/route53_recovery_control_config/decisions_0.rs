use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeCluster",
            "Required selectors ClusterArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Cluster. Pinned purpose: Display the details about a cluster. The response includes the cluster name, endpoints, status, and Amazon Resource Name (ARN).",
        ),
        (
            "DescribeControlPanel",
            "Required selectors ControlPanelArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ControlPanel. Pinned purpose: Displays details about a control panel.",
        ),
        (
            "DescribeRoutingControl",
            "Required selectors RoutingControlArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RoutingControl. Pinned purpose: Displays details about a routing control. A routing control has one of two states: ON and OFF. You can map the routing control state to the state of an Amazon Route 53 health check, which can be used to control routing. To get or update the routing c",
        ),
        (
            "DescribeSafetyRule",
            "Required selectors SafetyRuleArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AssertionRule, GatingRule. Pinned purpose: Returns information about a safety rule.",
        ),
        (
            "GetResourcePolicy",
            "Required selectors ResourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Policy. Pinned purpose: Get information about the resource policy for a cluster.",
        ),
        (
            "ListAssociatedRoute53HealthChecks",
            "Required selectors RoutingControlArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members HealthCheckIds, NextToken. Pinned purpose: Returns an array of all Amazon Route 53 health checks associated with a specific routing control.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags for a resource.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateCluster",
            "CreateControlPanel",
            "CreateRoutingControl",
            "CreateSafetyRule",
            "DeleteCluster",
            "DeleteControlPanel",
            "DeleteRoutingControl",
            "DeleteSafetyRule",
            "TagResource",
            "UntagResource",
            "UpdateCluster",
            "UpdateControlPanel",
            "UpdateRoutingControl",
            "UpdateSafetyRule",
        ],
    )],
};
