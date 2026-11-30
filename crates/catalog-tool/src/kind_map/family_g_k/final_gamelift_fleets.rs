use crate::kind_map::source::operation;
use crate::kind_map::{CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::GameLift::ContainerFleet"),
    CfnMapping::canonical("AWS::GameLift::ContainerGroupDefinition"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingConfiguration"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingRuleSet"),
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
];
