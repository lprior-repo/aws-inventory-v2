use super::policy;

reviewed_service! {
    "groundstation", vec![
        regional!(ListConfigs => "configList", arn("configArn"), policy::NEXT_LOWER)?,
        regional!(ListDataflowEndpointGroups => "dataflowEndpointGroupList", arn(
            "dataflowEndpointGroupArn"
        ), policy::NEXT_LOWER)?,
        regional!(ListMissionProfiles => "missionProfileList", arn("missionProfileArn"), policy::NEXT_LOWER)?,
        regional!(ListSatellites => "satellites", arn("satelliteArn"), policy::NEXT_LOWER)?,
        (
            "GetMissionProfile",
            policy::tagged_bound_listing(
                "$",
                policy::arn("missionProfileArn")?,
                None,
                (
                    "missionProfileId",
                    "ListMissionProfiles",
                    "missionProfileId",
                ),
                "tags",
                &["missionProfileArn"],
            )?,
        ),
    ];
    defer "ListGroundStations exposes AWS-managed station reference data, so ListAntennas cannot bind from an owned parent. ListContacts and ListEphemerides require caller-supplied time windows, and ListContactVersions lacks a callable contact parent. ListGroundStationReservations is reservation/purchase history, not owned resource configuration." => [
        DescribeContact DescribeContactVersion DescribeEphemeris GetAgentConfiguration GetConfig
        GetDataflowEndpointGroup GetMinuteUsage GetSatellite ListAntennas ListContactVersions
        ListContacts ListEphemerides ListGroundStationReservations ListGroundStations
        ListTagsForResource
    ];
    Mutating => [
        CancelContact CreateConfig CreateDataflowEndpointGroup CreateDataflowEndpointGroupV2
        CreateEphemeris CreateMissionProfile DeleteConfig DeleteDataflowEndpointGroup DeleteEphemeris
        DeleteMissionProfile RegisterAgent ReserveContact TagResource UntagResource UpdateAgentStatus
        UpdateConfig UpdateContact UpdateEphemeris UpdateMissionProfile
    ];
    Secret => [GetAgentTaskResponseUrl];
}
