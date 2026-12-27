use super::support::*;

plans! { part_0 {
    ("GetSipMediaApplication", project!(
            super::regional_arn("SipMediaApplication", "SipMediaApplicationArn", None)?, ["SipMediaApplicationArn"],
            expand: from_binding( "SipMediaApplicationId", "ListSipMediaApplications", "SipMediaApplicationId", )?)),
}}

plans! { part_1 {
    ("GetSipRule", project!(
            read("SipRule", keys(&["SipRuleId"])?, Scope::Region, Paginator::None)?, ["SipRuleId"],
            expand: from_binding("SipRuleId", "ListSipRules", "SipRuleId")?)),
    ("GetVoiceConnector", project!(
            super::regional_arn("VoiceConnector", "VoiceConnectorArn", None)?, ["VoiceConnectorArn"],
            expand: from_binding( "VoiceConnectorId", "ListVoiceConnectors", "VoiceConnectorId", )?)),
    ("GetVoiceConnectorGroup", project!(
            super::regional_arn("VoiceConnectorGroup", "VoiceConnectorGroupArn", None)?, ["VoiceConnectorGroupArn"],
            expand: from_binding( "VoiceConnectorGroupId", "ListVoiceConnectorGroups", "VoiceConnectorGroupId", )?)),
    ("ListPhoneNumbers", OperationOverlay {
            page_size: Some(99),
            queryable: vec![path("PhoneNumberArn")?],
            exclude_response_members: vec![path("PhoneNumbers.E164PhoneNumber")?],
            ..super::regional_arn(
                "PhoneNumbers",
                "PhoneNumberArn",
                Some(("NextToken", "NextToken")),
            )?
        }),
}}

plans! { part_2 {
    arn_listing("ListSipMediaApplications", "SipMediaApplications", "SipMediaApplicationArn", "NextToken")?,
    key_listing("ListSipRules", "SipRules", "SipRuleId", "NextToken")?,
    ("ListVoiceConnectorGroups", OperationOverlay {
            page_size: Some(99),
            queryable: vec![path("VoiceConnectorGroupArn")?],
            ..super::regional_arn(
                "VoiceConnectorGroups",
                "VoiceConnectorGroupArn",
                Some(("NextToken", "NextToken")),
            )?
        }),
    arn_listing("ListVoiceConnectors", "VoiceConnectors", "VoiceConnectorArn", "NextToken")?,
    arn_listing("ListVoiceProfileDomains", "VoiceProfileDomains", "VoiceProfileDomainArn", "NextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AssociatePhoneNumbersWithVoiceConnector, AssociatePhoneNumbersWithVoiceConnectorGroup,
    CreatePhoneNumberOrder, CreateProxySession, CreateSipRule, CreateVoiceConnectorGroup,
    CreateVoiceProfile, CreateVoiceProfileDomain, DeleteProxySession, DeleteSipMediaApplication,
    DeleteSipRule, DeleteVoiceConnector, DeleteVoiceConnectorEmergencyCallingConfiguration,
    DeleteVoiceConnectorExternalSystemsConfiguration, DeleteVoiceConnectorGroup,
    DeleteVoiceConnectorOrigination, DeleteVoiceConnectorProxy,
    DeleteVoiceConnectorStreamingConfiguration, DeleteVoiceConnectorTermination,
    DeleteVoiceConnectorTerminationCredentials, DeleteVoiceProfile, DeleteVoiceProfileDomain,
    DisassociatePhoneNumbersFromVoiceConnector, DisassociatePhoneNumbersFromVoiceConnectorGroup,
    GetPhoneNumber, GetPhoneNumberOrder, GetProxySession,
    GetSipMediaApplicationAlexaSkillConfiguration, GetSipMediaApplicationLoggingConfiguration,
    GetSpeakerSearchTask, GetVoiceConnectorEmergencyCallingConfiguration,
    GetVoiceConnectorExternalSystemsConfiguration, GetVoiceConnectorLoggingConfiguration,
    GetVoiceConnectorOrigination, GetVoiceConnectorProxy, GetVoiceConnectorStreamingConfiguration,
    GetVoiceConnectorTermination, GetVoiceConnectorTerminationHealth, GetVoiceProfile,
    GetVoiceProfileDomain, GetVoiceToneAnalysisTask, ListProxySessions,
    ListSupportedPhoneNumberCountries, ListTagsForResource,
    ListVoiceConnectorTerminationCredentials, ListVoiceProfiles,
    PutSipMediaApplicationAlexaSkillConfiguration, PutSipMediaApplicationLoggingConfiguration,
    PutVoiceConnectorEmergencyCallingConfiguration, PutVoiceConnectorExternalSystemsConfiguration,
    PutVoiceConnectorLoggingConfiguration, PutVoiceConnectorOrigination, PutVoiceConnectorProxy,
    PutVoiceConnectorStreamingConfiguration, PutVoiceConnectorTermination,
    PutVoiceConnectorTerminationCredentials, RestorePhoneNumber, StartSpeakerSearchTask,
    StopSpeakerSearchTask, StopVoiceToneAnalysisTask, TagResource, UntagResource,
    UpdateGlobalSettings, UpdatePhoneNumber, UpdatePhoneNumberSettings, UpdateProxySession,
    UpdateSipMediaApplication, UpdateSipMediaApplicationCall, UpdateSipRule, UpdateVoiceConnector,
    UpdateVoiceConnectorGroup, UpdateVoiceProfile, UpdateVoiceProfileDomain, ValidateE911Address,
}

reviewed_deferrals! {
    "BatchDeletePhoneNumber" => Requires(&["PhoneNumberIds"], "Moves phone numbers into the Deletion queue . Phone numbers must be disassociated from any users or Amazon Chime SDK Voice Connectors before they can be deleted. Phone numbers remain in the Deletion queue for 7 days before they…"),
    "BatchUpdatePhoneNumber" => Requires(&["UpdatePhoneNumberRequestItems"], "Updates phone number product types, calling names, or phone number names. You can update one attribute at a time for each UpdatePhoneNumberRequestItem . For example, you can update the product type, the calling name, or phone…"),
    "CreateSipMediaApplication" => Requires(&["AwsRegion", "Name", "Endpoints"], "Creates a SIP media application. For more information about SIP media applications, see Managing SIP media applications and rules in the Amazon Chime SDK Administrator Guide ."),
    "CreateSipMediaApplicationCall" => Requires(&["FromPhoneNumber", "ToPhoneNumber", "SipMediaApplicationId"], "Creates an outbound call to a phone number from the phone number specified in the request, and it invokes the endpoint of the specified sipMediaApplicationId ."),
    "CreateVoiceConnector" => Requires(&["Name", "RequireEncryption"], "Creates an Amazon Chime SDK Voice Connector. For more information about Voice Connectors, see Managing Amazon Chime SDK Voice Connector groups in the Amazon Chime SDK Administrator Guide ."),
    "DeletePhoneNumber" => Requires(&["PhoneNumberId"], "Moves the specified phone number into the Deletion queue . A phone number must be disassociated from any users or Amazon Chime SDK Voice Connectors before it can be deleted. Deleted phone numbers remain in the Deletion queue…"),
    "GetGlobalSettings" => Output("VoiceConnector", "Retrieves the global settings for the Amazon Chime SDK Voice Connectors in an AWS account."),
    "GetPhoneNumberSettings" => Output("CallingName, CallingNameUpdatedTimestamp", "Retrieves the phone number settings for the administrator's AWS account, such as the default outbound calling name."),
    "ListAvailableVoiceConnectorRegions" => Output("VoiceConnectorRegions", "Lists the available AWS Regions in which you can create an Amazon Chime SDK Voice Connector."),
    "ListPhoneNumberOrders" => Output("PhoneNumberOrders", "Lists the phone numbers for an administrator's Amazon Chime SDK account."),
    "SearchAvailablePhoneNumbers" => Output("E164PhoneNumbers", "Searches the provisioned phone numbers in an organization."),
    "StartVoiceToneAnalysisTask" => Requires(&["VoiceConnectorId", "TransactionId", "LanguageCode"], "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…"),
}
