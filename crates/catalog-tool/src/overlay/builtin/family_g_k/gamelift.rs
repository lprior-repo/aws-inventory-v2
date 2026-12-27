use super::policy;
use crate::overlay::{
    FixedValue, Identity, IdentityField, MemberPath, NameError, OperationOverlay,
};

reviewed_service! {
    "gamelift", vec![
        regional!(ListAliases => "Aliases", arn("AliasArn", "RoutingStrategy.FleetId"), policy::NEXT)?,
        regional!(ListBuilds => "Builds", arn("BuildArn"), policy::NEXT)?,
        regional!(ListScripts => "Scripts", arn("ScriptArn", "ScriptId", "StorageLocation"), policy::NEXT)?,
        regional!(ListContainerFleets => "ContainerFleets", arn(
            "FleetArn", "FleetId", "FleetRoleArn", "GameServerContainerGroupDefinitionArn",
            "PerInstanceContainerGroupDefinitionArn"
        ), policy::NEXT)?,
        (
            "ListLocations",
            OperationOverlay {
                fixed: [(
                    super::super::path("Filters")?,
                    FixedValue::Strings(vec!["CUSTOM".to_owned()]),
                )]
                .into_iter()
                .collect(),
                ..policy::listing(
                    "Locations",
                    policy::arn("LocationArn")?,
                    policy::NEXT,
                    &["LocationArn", "LocationName"],
                )?
            },
        ),
        regional!(DescribeFleetAttributes => "FleetAttributes", arn(
            "FleetArn", "FleetId", "BuildArn"
        ), policy::NEXT)?,
        regional!(ListGameServerGroups => "GameServerGroups", arn(
            "GameServerGroupArn", "GameServerGroupName"
        ), policy::NEXT)?,
        (
            "DescribeAlias",
            policy::bound_listing(
                "Alias",
                policy::arn("AliasArn")?,
                None,
                "AliasId",
                "ListAliases",
                "AliasId",
                &["AliasArn"],
            )?,
        ),
        (
            "DescribeBuild",
            policy::bound_listing(
                "Build",
                policy::arn("BuildArn")?,
                None,
                "BuildId",
                "ListBuilds",
                "BuildId",
                &["BuildArn"],
            )?,
        ),
        regional!(DescribeMatchmakingRuleSets => "RuleSets", arn("RuleSetArn"), policy::NEXT)?,
        (
            "DescribeGameServerInstances",
            policy::bound_listing(
                "GameServerInstances",
                policy::key("InstanceId")?,
                policy::NEXT,
                "GameServerGroupName",
                "ListGameServerGroups",
                "GameServerGroupName",
                &[
                    "GameServerGroupName",
                    "GameServerGroupArn",
                    "InstanceId",
                    "InstanceStatus",
                ],
            )?,
        ),
        (
            "DescribeInstances",
            policy::bound_listing(
                "Instances",
                policy::key("InstanceId")?,
                policy::NEXT,
                "FleetId",
                "DescribeFleetAttributes",
                "FleetId",
                &[
                    "FleetId",
                    "FleetArn",
                    "InstanceId",
                    "OperatingSystem",
                    "Type",
                    "Status",
                    "CreationTime",
                    "Location",
                ],
            )?,
        ),
        (
            "DescribeScalingPolicies",
            policy::bound_listing(
                "ScalingPolicies",
                scaling_policy_identity()?,
                policy::NEXT,
                "FleetId",
                "DescribeFleetAttributes",
                "FleetId",
                &[
                    "FleetId",
                    "FleetArn",
                    "Name",
                    "Status",
                    "ScalingAdjustment",
                    "ScalingAdjustmentType",
                    "ComparisonOperator",
                    "Threshold",
                    "EvaluationPeriods",
                    "MetricName",
                    "PolicyType",
                    "UpdateStatus",
                    "Location",
                ],
            )?,
        ),
        (
            "ListCompute",
            policy::bound_listing(
                "ComputeList",
                policy::arn("ComputeArn")?,
                policy::NEXT,
                "FleetId",
                "DescribeFleetAttributes",
                "FleetId",
                &[
                    "ComputeArn",
                    "FleetArn",
                    "FleetId",
                    "ComputeName",
                    "ComputeStatus",
                    "InstanceId",
                    "Location",
                    "CreationTime",
                    "OperatingSystem",
                    "Type",
                ],
            )?,
        ),
        (
            "ListGameServers",
            policy::bound_listing(
                "GameServers",
                game_server_identity()?,
                policy::NEXT,
                "GameServerGroupName",
                "ListGameServerGroups",
                "GameServerGroupName",
                &[
                    "GameServerGroupName",
                    "GameServerGroupArn",
                    "GameServerId",
                    "InstanceId",
                    "ClaimStatus",
                    "UtilizationStatus",
                    "RegistrationTime",
                    "LastClaimTime",
                    "LastHealthCheckTime",
                ],
            )?,
        ),
    ];
    defer "Resource deferrals: DescribeFleetCapacity and DescribeFleetUtilization are metrics rather than resource records; ListContainerGroupDefinitionVersions requires Name but has no callable ListContainerGroupDefinitions parent; ListFleetDeployments is deployment history/status; ListFleets returns bare fleet IDs whose key identity would conflict with the ARN identity that DescribeFleetAttributes already owns for AWS::GameLift::Fleet; SearchGameSessions returns transient session data. Provider AWS locations, credentials and log URLs are not collected." => [
        DescribeCompute DescribeContainerFleet DescribeContainerGroupDefinition
        DescribeContainerGroupPortMappings DescribeEC2InstanceLimits DescribeFleetCapacity
        DescribeFleetDeployment DescribeFleetLocationAttributes DescribeFleetLocationCapacity
        DescribeFleetLocationUtilization DescribeFleetPortSettings DescribeFleetUtilization
        DescribeGameServer DescribeGameServerGroup DescribeGameSessionPlacement
        DescribeRuntimeConfiguration DescribeScript DescribeVpcPeeringAuthorizations
        DescribeVpcPeeringConnections GetPlayerConnectionDetails ListContainerGroupDefinitionVersions
        ListFleetDeployments ListFleets ListTagsForResource ResolveAlias SearchGameSessions
        ValidateMatchmakingRuleSet
    ];
    Mutating => [
        AcceptMatch ClaimGameServer CreateAlias CreateBuild CreateContainerFleet
        CreateContainerGroupDefinition CreateFleet CreateFleetLocations CreateGameServerGroup
        CreateGameSession CreateGameSessionQueue CreateLocation CreateMatchmakingConfiguration
        CreateMatchmakingRuleSet CreatePlayerSession CreatePlayerSessions CreateScript
        CreateVpcPeeringAuthorization CreateVpcPeeringConnection DeleteAlias DeleteBuild
        DeleteContainerFleet DeleteContainerGroupDefinition DeleteFleet DeleteFleetLocations
        DeleteGameServerGroup DeleteGameSessionQueue DeleteLocation DeleteMatchmakingConfiguration
        DeleteMatchmakingRuleSet DeleteScalingPolicy DeleteScript DeleteVpcPeeringAuthorization
        DeleteVpcPeeringConnection DeregisterCompute DeregisterGameServer PutScalingPolicy
        RegisterCompute RegisterGameServer ResumeGameServerGroup StartFleetActions
        StartGameSessionPlacement StartMatchBackfill StartMatchmaking StopFleetActions
        StopGameSessionPlacement StopMatchmaking SuspendGameServerGroup TagResource TerminateGameSession
        UntagResource UpdateAlias UpdateBuild UpdateContainerFleet UpdateContainerGroupDefinition
        UpdateFleetAttributes UpdateFleetCapacity UpdateFleetPortSettings UpdateGameServer
        UpdateGameServerGroup UpdateGameSession UpdateGameSessionQueue UpdateMatchmakingConfiguration
        UpdateRuntimeConfiguration UpdateScript
    ];
    Content => [
        DescribeFleetEvents DescribeGameSessionDetails DescribeGameSessionQueues DescribeGameSessions
        DescribeMatchmaking DescribeMatchmakingConfigurations DescribePlayerSessions
        GetGameSessionLogUrl
    ];
    Secret => [
        ListContainerGroupDefinitions GetComputeAccess GetComputeAuthToken GetInstanceAccess
        RequestUploadCredentials
    ];
}

fn scaling_policy_identity() -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Request(MemberPath::new("FleetId")?),
        IdentityField::Selected(MemberPath::new("Name")?),
    ]))
}

fn game_server_identity() -> Result<Identity, NameError> {
    Ok(Identity::CorrelatedKey(vec![
        IdentityField::Request(MemberPath::new("GameServerGroupName")?),
        IdentityField::Selected(MemberPath::new("GameServerId")?),
    ]))
}
