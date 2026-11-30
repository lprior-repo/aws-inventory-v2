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
        "Configuration, endpoint-group, mission-profile and satellite summaries are metadata. Contacts/ephemerides require explicit bounded time windows; agent upload capabilities are denied; remaining children are unapproved.",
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
