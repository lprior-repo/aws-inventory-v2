use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::GameLift::ContainerFleet"),
    CfnMapping::canonical("AWS::GameLift::ContainerGroupDefinition"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingConfiguration"),
    CfnMapping::canonical("AWS::GameLift::MatchmakingRuleSet"),
];
pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::GameLiftCompute" => "A GameLift Compute is an account-owned fleet compute resource, distinct from the fleet; the pinned CFN registry has no Compute resource type.",
    "AWS::ApiOnly::GameLiftScalingPolicy" => "A GameLift scaling policy is an account-owned fleet scaling configuration distinct from its fleet; the pinned CFN registry has no scaling-policy type.",
    "AWS::ApiOnly::GameLiftGameServer" => "A GameLift game-server registration is an account-owned server resource within a group; the pinned CFN registry has no game-server type.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "gamelift" => {
        "ListContainerFleets" => "AWS::GameLift::ContainerFleet",
        "ListContainerGroupDefinitions" => "AWS::GameLift::ContainerGroupDefinition",
        "DescribeMatchmakingConfigurations" => "AWS::GameLift::MatchmakingConfiguration",
        "DescribeMatchmakingRuleSets" => "AWS::GameLift::MatchmakingRuleSet",
        "DescribeInstances" => "AWS::EC2::Instance",
        "DescribeGameServerInstances" => "AWS::EC2::Instance",
        "DescribeScalingPolicies" => "AWS::ApiOnly::GameLiftScalingPolicy",
        "ListCompute" => "AWS::ApiOnly::GameLiftCompute",
        "ListGameServers" => "AWS::ApiOnly::GameLiftGameServer",
    },
];
