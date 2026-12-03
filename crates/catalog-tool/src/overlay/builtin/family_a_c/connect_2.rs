use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "UpdateParticipantAuthentication",
            &["State", "InstanceId"],
            "Instructs Connect Customer to resume the authentication process. The subsequent actions depend on the request body contents: If a code is provided : Connect retrieves the identity information from Amazon Cognito and imports it…",
        ),
        reviewed_missing_binding(
            "UpdatePredefinedAttribute",
            &["InstanceId", "Name"],
            "Updates a predefined attribute for the specified Connect Customer instance. A predefined attribute is made up of a name and a value. For the predefined attributes per instance quota, see Connect Customer quotas . Use cases…",
        ),
        reviewed_missing_binding(
            "UpdateRoutingProfileAgentAvailabilityTimer",
            &["InstanceId", "RoutingProfileId", "AgentAvailabilityTimer"],
            "Whether agents with this routing profile will have their routing order calculated based on time since their last inbound contact or longest idle time .",
        ),
        reviewed_missing_binding(
            "UpdateSecurityProfile",
            &["SecurityProfileId", "InstanceId"],
            "Updates a security profile. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and user interface name of the security profile permissions,…",
        ),
        reviewed_missing_binding(
            "UpdateUserIdentityInfo",
            &["IdentityInfo", "UserId", "InstanceId"],
            "Updates the identity information for the specified user. We strongly recommend limiting who has the ability to invoke UpdateUserIdentityInfo . Someone with that ability can change the login credentials of other users by changing…",
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateViewContent",
        deferred_missing_binding(
            &["InstanceId", "ViewId", "Status", "Content"],
            "Updates the view content of the given view identifier in the specified Connect Customer instance. It performs content validation if Status is set to SAVED and performs full content validation if Status is PUBLISHED . Note that…",
        ),
    )])
}
