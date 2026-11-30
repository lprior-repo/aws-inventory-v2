use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListConfigs",
            policy::query(
                policy::enumerate(
                    "configList",
                    policy::arn("configArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["configArn"],
            )?,
        ),
        (
            "ListDataflowEndpointGroups",
            policy::query(
                policy::enumerate(
                    "dataflowEndpointGroupList",
                    policy::arn("dataflowEndpointGroupArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["dataflowEndpointGroupArn"],
            )?,
        ),
        (
            "ListMissionProfiles",
            policy::query(
                policy::enumerate(
                    "missionProfileList",
                    policy::arn("missionProfileArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["missionProfileArn"],
            )?,
        ),
        (
            "ListSatellites",
            policy::query(
                policy::enumerate(
                    "satellites",
                    policy::arn("satelliteArn")?,
                    Some(("nextToken", "nextToken")),
                )?,
                &["satelliteArn"],
            )?,
        ),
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
