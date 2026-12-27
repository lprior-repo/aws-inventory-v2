use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    GameLift => [ContainerFleet, ContainerGroupDefinition, MatchmakingConfiguration,
        MatchmakingRuleSet],
];
pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::GameLiftCompute" => "A GameLift Compute is an account-owned fleet compute resource, distinct from the fleet; the pinned CFN registry has no Compute resource type.",
    "AWS::ApiOnly::GameLiftScalingPolicy" => "A GameLift scaling policy is an account-owned fleet scaling configuration distinct from its fleet; the pinned CFN registry has no scaling-policy type.",
    "AWS::ApiOnly::GameLiftGameServer" => "A GameLift game-server registration is an account-owned server resource within a group; the pinned CFN registry has no game-server type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "gamelift" => {
        GameLift::ContainerFleet => [ListContainerFleets],
        GameLift::ContainerGroupDefinition => [ListContainerGroupDefinitions],
        GameLift::MatchmakingConfiguration => [DescribeMatchmakingConfigurations],
        GameLift::MatchmakingRuleSet => [DescribeMatchmakingRuleSets],
        EC2::Instance => [DescribeInstances, DescribeGameServerInstances],
        ApiOnly::GameLiftScalingPolicy => [DescribeScalingPolicies],
        ApiOnly::GameLiftCompute => [ListCompute],
        ApiOnly::GameLiftGameServer => [ListGameServers],
    },
];
