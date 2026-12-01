use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::GameLift::ContainerFleet"),
    CfnMapping::canonical("AWS::GameLift::ContainerGroupDefinition"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingConfiguration"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingRuleSet"),
];
pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GameLiftCompute",
        reason: "A GameLift Compute is an account-owned fleet compute resource, distinct from the fleet; the pinned CFN registry has no Compute resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GameLiftScalingPolicy",
        reason: "A GameLift scaling policy is an account-owned fleet scaling configuration distinct from its fleet; the pinned CFN registry has no scaling-policy type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GameLiftGameServer",
        reason: "A GameLift game-server registration is an account-owned server resource within a group; the pinned CFN registry has no game-server type.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation(
        "gamelift",
        "ListContainerFleets",
        "AWS::GameLift::ContainerFleet",
    ),
    operation(
        "gamelift",
        "ListContainerGroupDefinitions",
        "AWS::GameLift::ContainerGroupDefinition",
    ),
    operation(
        "gamelift",
        "DescribeMatchmakingConfigurations",
        "AWS::GameLift::MatchmakingConfiguration",
    ),
    operation(
        "gamelift",
        "DescribeMatchmakingRuleSets",
        "AWS::GameLift::MatchmakingRuleSet",
    ),
    operation("gamelift", "DescribeInstances", "AWS::EC2::Instance"),
    operation(
        "gamelift",
        "DescribeGameServerInstances",
        "AWS::EC2::Instance",
    ),
    operation(
        "gamelift",
        "DescribeScalingPolicies",
        "AWS::ApiOnly::GameLiftScalingPolicy",
    ),
    operation("gamelift", "ListCompute", "AWS::ApiOnly::GameLiftCompute"),
    operation(
        "gamelift",
        "ListGameServers",
        "AWS::ApiOnly::GameLiftGameServer",
    ),
];
