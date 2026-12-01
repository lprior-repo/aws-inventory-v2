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
    OperationMapping {
        service: "gamelift",
        operation: "ListContainerFleets",
        kind: "AWS::GameLift::ContainerFleet",
    },
    OperationMapping {
        service: "gamelift",
        operation: "ListContainerGroupDefinitions",
        kind: "AWS::GameLift::ContainerGroupDefinition",
    },
    OperationMapping {
        service: "gamelift",
        operation: "DescribeMatchmakingConfigurations",
        kind: "AWS::GameLift::MatchmakingConfiguration",
    },
    OperationMapping {
        service: "gamelift",
        operation: "DescribeMatchmakingRuleSets",
        kind: "AWS::GameLift::MatchmakingRuleSet",
    },
    OperationMapping {
        service: "gamelift",
        operation: "DescribeInstances",
        kind: "AWS::EC2::Instance",
    },
    OperationMapping {
        service: "gamelift",
        operation: "DescribeGameServerInstances",
        kind: "AWS::EC2::Instance",
    },
    OperationMapping {
        service: "gamelift",
        operation: "DescribeScalingPolicies",
        kind: "AWS::ApiOnly::GameLiftScalingPolicy",
    },
    OperationMapping {
        service: "gamelift",
        operation: "ListCompute",
        kind: "AWS::ApiOnly::GameLiftCompute",
    },
    OperationMapping {
        service: "gamelift",
        operation: "ListGameServers",
        kind: "AWS::ApiOnly::GameLiftGameServer",
    },
];
