use super::policy;
use crate::overlay::{
    FixedValue, Identity, IdentityField, MemberPath, NameError, OperationOverlay, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_query(
            "ListAliases",
            "Aliases",
            policy::arn("AliasArn")?,
            policy::NEXT,
            &["AliasArn", "RoutingStrategy.FleetId"],
        )?,
        policy::regional_arn_query("ListBuilds", "Builds", "BuildArn", policy::NEXT)?,
        policy::regional_query(
            "ListScripts",
            "Scripts",
            policy::arn("ScriptArn")?,
            policy::NEXT,
            &["ScriptArn", "ScriptId", "StorageLocation"],
        )?,
        policy::regional_query(
            "ListContainerFleets",
            "ContainerFleets",
            policy::arn("FleetArn")?,
            policy::NEXT,
            &[
                "FleetArn",
                "FleetId",
                "FleetRoleArn",
                "GameServerContainerGroupDefinitionArn",
                "PerInstanceContainerGroupDefinitionArn",
            ],
        )?,
        (
            "ListLocations",
            OperationOverlay {
                fixed: [(
                    super::super::path("Filters")?,
                    FixedValue::Strings(vec!["CUSTOM".to_owned()]),
                )]
                .into_iter()
                .collect(),
                ..policy::query(
                    policy::enumerate("Locations", policy::arn("LocationArn")?, policy::NEXT)?,
                    &["LocationArn", "LocationName"],
                )?
            },
        ),
        policy::regional_query(
            "DescribeFleetAttributes",
            "FleetAttributes",
            policy::arn("FleetArn")?,
            policy::NEXT,
            &["FleetArn", "FleetId", "BuildArn"],
        )?,
        policy::regional_query(
            "ListGameServerGroups",
            "GameServerGroups",
            policy::arn("GameServerGroupArn")?,
            policy::NEXT,
            &["GameServerGroupArn", "GameServerGroupName"],
        )?,
        (
            "DescribeAlias",
            policy::query(
                policy::bind(
                    policy::enumerate("Alias", policy::arn("AliasArn")?, None)?,
                    "AliasId",
                    "ListAliases",
                    "AliasId",
                )?,
                &["AliasArn"],
            )?,
        ),
        (
            "DescribeBuild",
            policy::query(
                policy::bind(
                    policy::enumerate("Build", policy::arn("BuildArn")?, None)?,
                    "BuildId",
                    "ListBuilds",
                    "BuildId",
                )?,
                &["BuildArn"],
            )?,
        ),
        policy::regional_arn_query(
            "DescribeMatchmakingRuleSets",
            "RuleSets",
            "RuleSetArn",
            policy::NEXT,
        )?,
        (
            "DescribeGameServerInstances",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "GameServerInstances",
                        policy::key("InstanceId")?,
                        policy::NEXT,
                    )?,
                    "GameServerGroupName",
                    "ListGameServerGroups",
                    "GameServerGroupName",
                )?,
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
            policy::query(
                policy::bind(
                    policy::enumerate("Instances", policy::key("InstanceId")?, policy::NEXT)?,
                    "FleetId",
                    "DescribeFleetAttributes",
                    "FleetId",
                )?,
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
            policy::query(
                policy::bind(
                    policy::enumerate("ScalingPolicies", scaling_policy_identity()?, policy::NEXT)?,
                    "FleetId",
                    "DescribeFleetAttributes",
                    "FleetId",
                )?,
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
            policy::query(
                policy::bind(
                    policy::enumerate("ComputeList", policy::arn("ComputeArn")?, policy::NEXT)?,
                    "FleetId",
                    "DescribeFleetAttributes",
                    "FleetId",
                )?,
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
            policy::query(
                policy::bind(
                    policy::enumerate("GameServers", game_server_identity()?, policy::NEXT)?,
                    "GameServerGroupName",
                    "ListGameServerGroups",
                    "GameServerGroupName",
                )?,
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
    policy::finish(
        "gamelift",
        approved,
        DEFERRED,
        "Resource deferrals: DescribeFleetCapacity and DescribeFleetUtilization are metrics rather than resource records; ListContainerGroupDefinitionVersions requires Name but has no callable ListContainerGroupDefinitions parent; ListFleetDeployments is deployment history/status; ListFleets returns bare fleet IDs whose key identity would conflict with the ARN identity that DescribeFleetAttributes already owns for AWS::GameLift::Fleet; SearchGameSessions returns transient session data. Provider AWS locations, credentials and log URLs are not collected.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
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

const DEFERRED: &[&str] = ops![
    DescribeCompute DescribeContainerFleet DescribeContainerGroupDefinition DescribeContainerGroupPortMappings DescribeEC2InstanceLimits DescribeFleetCapacity
    DescribeFleetDeployment DescribeFleetLocationAttributes DescribeFleetLocationCapacity DescribeFleetLocationUtilization DescribeFleetPortSettings DescribeFleetUtilization
    DescribeGameServer DescribeGameServerGroup DescribeGameSessionPlacement DescribeRuntimeConfiguration DescribeScript DescribeVpcPeeringAuthorizations
    DescribeVpcPeeringConnections GetPlayerConnectionDetails ListContainerGroupDefinitionVersions ListFleetDeployments ListFleets ListTagsForResource
    ResolveAlias SearchGameSessions ValidateMatchmakingRuleSet
];

const MUTATING: &[&str] = ops![
    AcceptMatch ClaimGameServer CreateAlias CreateBuild CreateContainerFleet CreateContainerGroupDefinition
    CreateFleet CreateFleetLocations CreateGameServerGroup CreateGameSession CreateGameSessionQueue CreateLocation
    CreateMatchmakingConfiguration CreateMatchmakingRuleSet CreatePlayerSession CreatePlayerSessions CreateScript CreateVpcPeeringAuthorization
    CreateVpcPeeringConnection DeleteAlias DeleteBuild DeleteContainerFleet DeleteContainerGroupDefinition DeleteFleet
    DeleteFleetLocations DeleteGameServerGroup DeleteGameSessionQueue DeleteLocation DeleteMatchmakingConfiguration DeleteMatchmakingRuleSet
    DeleteScalingPolicy DeleteScript DeleteVpcPeeringAuthorization DeleteVpcPeeringConnection DeregisterCompute DeregisterGameServer
    PutScalingPolicy RegisterCompute RegisterGameServer ResumeGameServerGroup StartFleetActions StartGameSessionPlacement
    StartMatchBackfill StartMatchmaking StopFleetActions StopGameSessionPlacement StopMatchmaking SuspendGameServerGroup
    TagResource TerminateGameSession UntagResource UpdateAlias UpdateBuild UpdateContainerFleet
    UpdateContainerGroupDefinition UpdateFleetAttributes UpdateFleetCapacity UpdateFleetPortSettings UpdateGameServer UpdateGameServerGroup
    UpdateGameSession UpdateGameSessionQueue UpdateMatchmakingConfiguration UpdateRuntimeConfiguration UpdateScript
];

const CONTENT: &[&str] = ops![
    DescribeFleetEvents DescribeGameSessionDetails DescribeGameSessionQueues DescribeGameSessions DescribeMatchmaking DescribeMatchmakingConfigurations
    DescribePlayerSessions GetGameSessionLogUrl
];

const SECRET: &[&str] = ops![
    ListContainerGroupDefinitions GetComputeAccess GetComputeAuthToken GetInstanceAccess RequestUploadCredentials
];
