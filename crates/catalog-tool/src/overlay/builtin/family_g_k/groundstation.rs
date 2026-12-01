use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_query(
            "ListConfigs",
            "configList",
            policy::arn("configArn")?,
            Some(("nextToken", "nextToken")),
            &["configArn"],
        )?,
        policy::regional_query(
            "ListDataflowEndpointGroups",
            "dataflowEndpointGroupList",
            policy::arn("dataflowEndpointGroupArn")?,
            Some(("nextToken", "nextToken")),
            &["dataflowEndpointGroupArn"],
        )?,
        policy::regional_query(
            "ListMissionProfiles",
            "missionProfileList",
            policy::arn("missionProfileArn")?,
            Some(("nextToken", "nextToken")),
            &["missionProfileArn"],
        )?,
        policy::regional_query(
            "ListSatellites",
            "satellites",
            policy::arn("satelliteArn")?,
            Some(("nextToken", "nextToken")),
            &["satelliteArn"],
        )?,
        (
            "GetMissionProfile",
            policy::query(
                policy::tags(
                    policy::bind(
                        policy::enumerate("$", policy::arn("missionProfileArn")?, None)?,
                        "missionProfileId",
                        "ListMissionProfiles",
                        "missionProfileId",
                    )?,
                    "tags",
                )?,
                &["missionProfileArn"],
            )?,
        ),
    ];
    policy::finish(
        "groundstation",
        approved,
        DEFERRED,
        "ListGroundStations exposes AWS-managed station reference data, so ListAntennas cannot bind from an owned parent. ListContacts and ListEphemerides require caller-supplied time windows, and ListContactVersions lacks a callable contact parent. ListGroundStationReservations is reservation/purchase history, not owned resource configuration.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeContact",
    "DescribeContactVersion",
    "DescribeEphemeris",
    "GetAgentConfiguration",
    "GetConfig",
    "GetDataflowEndpointGroup",
    "GetMinuteUsage",
    "GetSatellite",
    "ListAntennas",
    "ListContactVersions",
    "ListContacts",
    "ListEphemerides",
    "ListGroundStationReservations",
    "ListGroundStations",
    "ListTagsForResource",
];

const MUTATING: &[&str] = &[
    "CancelContact",
    "CreateConfig",
    "CreateDataflowEndpointGroup",
    "CreateDataflowEndpointGroupV2",
    "CreateEphemeris",
    "CreateMissionProfile",
    "DeleteConfig",
    "DeleteDataflowEndpointGroup",
    "DeleteEphemeris",
    "DeleteMissionProfile",
    "RegisterAgent",
    "ReserveContact",
    "TagResource",
    "UntagResource",
    "UpdateAgentStatus",
    "UpdateConfig",
    "UpdateContact",
    "UpdateEphemeris",
    "UpdateMissionProfile",
];

const SECRET: &[&str] = &["GetAgentTaskResponseUrl"];
