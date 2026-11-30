use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociatePhoneNumbersWithVoiceConnector",
            deferred_missing_binding(
                &["VoiceConnectorId", "E164PhoneNumbers"],
                "Associates phone numbers with the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "AssociatePhoneNumbersWithVoiceConnectorGroup",
            deferred_missing_binding(
                &["VoiceConnectorGroupId", "E164PhoneNumbers"],
                "Associates phone numbers with the specified Amazon Chime SDK Voice Connector group.",
            ),
        ),
        (
            "BatchDeletePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberIds"],
                "Moves phone numbers into the Deletion queue . Phone numbers must be disassociated from any users or Amazon Chime SDK Voice Connectors before they can be deleted. Phone numbers remain in the Deletion queue for 7 days before they…",
            ),
        ),
        (
            "BatchUpdatePhoneNumber",
            deferred_missing_binding(
                &["UpdatePhoneNumberRequestItems"],
                "Updates phone number product types, calling names, or phone number names. You can update one attribute at a time for each UpdatePhoneNumberRequestItem . For example, you can update the product type, the calling name, or phone…",
            ),
        ),
        (
            "CreatePhoneNumberOrder",
            deferred_missing_binding(
                &["ProductType", "E164PhoneNumbers"],
                "Creates an order for phone numbers to be provisioned. For numbers outside the U.S., you must use the Amazon Chime SDK SIP media application dial-in product type.",
            ),
        ),
        (
            "CreateProxySession",
            deferred_missing_binding(
                &[
                    "VoiceConnectorId",
                    "ParticipantPhoneNumbers",
                    "Capabilities",
                ],
                "Creates a proxy session for the specified Amazon Chime SDK Voice Connector for the specified participant phone numbers. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "CreateSipMediaApplication",
            deferred_missing_binding(
                &["AwsRegion", "Name", "Endpoints"],
                "Creates a SIP media application. For more information about SIP media applications, see Managing SIP media applications and rules in the Amazon Chime SDK Administrator Guide .",
            ),
        ),
        (
            "CreateSipMediaApplicationCall",
            deferred_missing_binding(
                &["FromPhoneNumber", "ToPhoneNumber", "SipMediaApplicationId"],
                "Creates an outbound call to a phone number from the phone number specified in the request, and it invokes the endpoint of the specified sipMediaApplicationId .",
            ),
        ),
        (
            "CreateSipRule",
            deferred_missing_binding(
                &["Name", "TriggerType", "TriggerValue", "TargetApplications"],
                "Creates a SIP rule, which can be used to run a SIP media application as a target for a specific trigger type. For more information about SIP rules, see Managing SIP media applications and rules in the Amazon Chime SDK…",
            ),
        ),
        (
            "CreateVoiceConnector",
            deferred_missing_binding(
                &["Name", "RequireEncryption"],
                "Creates an Amazon Chime SDK Voice Connector. For more information about Voice Connectors, see Managing Amazon Chime SDK Voice Connector groups in the Amazon Chime SDK Administrator Guide .",
            ),
        ),
        (
            "CreateVoiceConnectorGroup",
            deferred_missing_binding(
                &["Name"],
                "Creates an Amazon Chime SDK Voice Connector group under the administrator's AWS account. You can associate Amazon Chime SDK Voice Connectors with the Voice Connector group by including VoiceConnectorItems in the request. You can…",
            ),
        ),
        (
            "CreateVoiceProfile",
            deferred_missing_binding(
                &["SpeakerSearchTaskId"],
                "Creates a voice profile, which consists of an enrolled user and their latest voice print. Before creating any voice profiles, you must provide all notices and obtain all consents from the speaker as required under applicable…",
            ),
        ),
        (
            "CreateVoiceProfileDomain",
            deferred_missing_binding(
                &["Name", "ServerSideEncryptionConfiguration"],
                "Creates a voice profile domain, a collection of voice profiles, their voice prints, and encrypted enrollment audio. Before creating any voice profiles, you must provide all notices and obtain all consents from the speaker as…",
            ),
        ),
        (
            "DeletePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Moves the specified phone number into the Deletion queue . A phone number must be disassociated from any users or Amazon Chime SDK Voice Connectors before it can be deleted. Deleted phone numbers remain in the Deletion queue…",
            ),
        ),
        (
            "DeleteProxySession",
            deferred_missing_binding(
                &["VoiceConnectorId", "ProxySessionId"],
                "Deletes the specified proxy session from the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "DeleteSipMediaApplication",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Deletes a SIP media application.",
            ),
        ),
        (
            "DeleteSipRule",
            deferred_missing_binding(&["SipRuleId"], "Deletes a SIP rule."),
        ),
        (
            "DeleteVoiceConnector",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes an Amazon Chime SDK Voice Connector. Any phone numbers associated with the Amazon Chime SDK Voice Connector must be disassociated from it before it can be deleted.",
            ),
        ),
        (
            "DeleteVoiceConnectorEmergencyCallingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes the emergency calling details from the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "DeleteVoiceConnectorExternalSystemsConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes the external systems configuration for a Voice Connector.",
            ),
        ),
        (
            "DeleteVoiceConnectorGroup",
            deferred_missing_binding(
                &["VoiceConnectorGroupId"],
                "Deletes an Amazon Chime SDK Voice Connector group. Any VoiceConnectorItems and phone numbers associated with the group must be removed before it can be deleted.",
            ),
        ),
        (
            "DeleteVoiceConnectorOrigination",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes the origination settings for the specified Amazon Chime SDK Voice Connector. If emergency calling is configured for the Voice Connector, it must be deleted prior to deleting the origination settings.",
            ),
        ),
        (
            "DeleteVoiceConnectorProxy",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes the proxy configuration from the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "DeleteVoiceConnectorStreamingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes a Voice Connector's streaming configuration.",
            ),
        ),
        (
            "DeleteVoiceConnectorTermination",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Deletes the termination settings for the specified Amazon Chime SDK Voice Connector. If emergency calling is configured for the Voice Connector, it must be deleted prior to deleting the termination settings.",
            ),
        ),
        (
            "DeleteVoiceConnectorTerminationCredentials",
            deferred_missing_binding(
                &["VoiceConnectorId", "Usernames"],
                "Deletes the specified SIP credentials used by your equipment to authenticate during call termination.",
            ),
        ),
        (
            "DeleteVoiceProfile",
            deferred_missing_binding(
                &["VoiceProfileId"],
                "Deletes a voice profile, including its voice print and enrollment data. WARNING: This action is not reversible.",
            ),
        ),
        (
            "DeleteVoiceProfileDomain",
            deferred_missing_binding(
                &["VoiceProfileDomainId"],
                "Deletes all voice profiles in the domain. WARNING: This action is not reversible.",
            ),
        ),
        (
            "DisassociatePhoneNumbersFromVoiceConnector",
            deferred_missing_binding(
                &["VoiceConnectorId", "E164PhoneNumbers"],
                "Disassociates the specified phone numbers from the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "DisassociatePhoneNumbersFromVoiceConnectorGroup",
            deferred_missing_binding(
                &["VoiceConnectorGroupId", "E164PhoneNumbers"],
                "Disassociates the specified phone numbers from the specified Amazon Chime SDK Voice Connector group.",
            ),
        ),
        (
            "GetGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is VoiceConnector; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the global settings for the Amazon Chime SDK Voice Connectors in an AWS account.",
            ),
        ),
        (
            "GetPhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Retrieves details for the specified phone number ID, such as associations, capabilities, and product type.",
            ),
        ),
        (
            "GetPhoneNumberOrder",
            deferred_missing_binding(
                &["PhoneNumberOrderId"],
                "Retrieves details for the specified phone number order, such as the order creation timestamp, phone numbers in E.164 format, product type, and order status.",
            ),
        ),
        (
            "GetPhoneNumberSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is CallingName, CallingNameUpdatedTimestamp; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the phone number settings for the administrator's AWS account, such as the default outbound calling name.",
            ),
        ),
        (
            "GetProxySession",
            deferred_missing_binding(
                &["VoiceConnectorId", "ProxySessionId"],
                "Retrieves the specified proxy session details for the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "GetSipMediaApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("SipMediaApplicationId")?,
                    Binding::From {
                        operation: name("ListSipMediaApplications")?,
                        path: path("SipMediaApplicationId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("SipMediaApplicationArn")?],
                ..read(
                    "SipMediaApplication",
                    Identity::Arn(path("SipMediaApplicationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetSipMediaApplicationAlexaSkillConfiguration",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Gets the Alexa Skill configuration for the SIP media application. Due to changes made by the Amazon Alexa service, this API is no longer available for use. For more information, refer to the Alexa Smart Properties page.",
            ),
        ),
        (
            "GetSipMediaApplicationLoggingConfiguration",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Retrieves the logging configuration for the specified SIP media application.",
            ),
        ),
        (
            "GetSipRule",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("SipRuleId")?,
                    Binding::From {
                        operation: name("ListSipRules")?,
                        path: path("SipRuleId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("SipRuleId")?],
                ..read(
                    "SipRule",
                    Identity::Key(vec![path("SipRuleId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetSpeakerSearchTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "SpeakerSearchTaskId"],
                "Retrieves the details of the specified speaker search task.",
            ),
        ),
        (
            "GetVoiceConnector",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("VoiceConnectorId")?,
                    Binding::From {
                        operation: name("ListVoiceConnectors")?,
                        path: path("VoiceConnectorId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("VoiceConnectorArn")?],
                ..read(
                    "VoiceConnector",
                    Identity::Arn(path("VoiceConnectorArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetVoiceConnectorEmergencyCallingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the emergency calling configuration details for the specified Voice Connector.",
            ),
        ),
        (
            "GetVoiceConnectorExternalSystemsConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Gets information about an external systems configuration for a Voice Connector.",
            ),
        ),
        (
            "GetVoiceConnectorGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("VoiceConnectorGroupId")?,
                    Binding::From {
                        operation: name("ListVoiceConnectorGroups")?,
                        path: path("VoiceConnectorGroupId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("VoiceConnectorGroupArn")?],
                ..read(
                    "VoiceConnectorGroup",
                    Identity::Arn(path("VoiceConnectorGroupArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetVoiceConnectorLoggingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the logging configuration settings for the specified Voice Connector. Shows whether SIP message logs are enabled for sending to Amazon CloudWatch Logs.",
            ),
        ),
        (
            "GetVoiceConnectorOrigination",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the origination settings for the specified Voice Connector.",
            ),
        ),
        (
            "GetVoiceConnectorProxy",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the proxy configuration details for the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "GetVoiceConnectorStreamingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the streaming configuration details for the specified Amazon Chime SDK Voice Connector. Shows whether media streaming is enabled for sending to Amazon Kinesis. It also shows the retention period, in hours, for the…",
            ),
        ),
        (
            "GetVoiceConnectorTermination",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves the termination setting details for the specified Voice Connector.",
            ),
        ),
        (
            "GetVoiceConnectorTerminationHealth",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Retrieves information about the last time a SIP OPTIONS ping was received from your SIP infrastructure for the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "GetVoiceProfile",
            deferred_missing_binding(
                &["VoiceProfileId"],
                "Retrieves the details of the specified voice profile.",
            ),
        ),
        (
            "GetVoiceProfileDomain",
            deferred_missing_binding(
                &["VoiceProfileDomainId"],
                "Retrieves the details of the specified voice profile domain.",
            ),
        ),
        (
            "GetVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "VoiceToneAnalysisTaskId", "IsCaller"],
                "Retrieves the details of a voice tone analysis task.",
            ),
        ),
        (
            "ListAvailableVoiceConnectorRegions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is VoiceConnectorRegions; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the available AWS Regions in which you can create an Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "ListPhoneNumberOrders",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PhoneNumberOrders; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the phone numbers for an administrator's Amazon Chime SDK account.",
            ),
        ),
        (
            "ListPhoneNumbers",
            OperationOverlay {
                page_size: Some(99),
                queryable: vec![path("PhoneNumberArn")?],
                exclude_response_members: vec![path("PhoneNumbers.E164PhoneNumber")?],
                ..read(
                    "PhoneNumbers",
                    Identity::Arn(path("PhoneNumberArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListProxySessions",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Lists the proxy sessions for the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListSipMediaApplications",
            OperationOverlay {
                queryable: vec![path("SipMediaApplicationArn")?],
                ..read(
                    "SipMediaApplications",
                    Identity::Arn(path("SipMediaApplicationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListSipRules",
            OperationOverlay {
                queryable: vec![path("SipRuleId")?],
                ..read(
                    "SipRules",
                    Identity::Key(vec![path("SipRuleId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListSupportedPhoneNumberCountries",
            deferred_missing_binding(
                &["ProductType"],
                "Lists the countries that you can order phone numbers from.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Returns a list of the tags in a given resource.",
            ),
        ),
        (
            "ListVoiceConnectorGroups",
            OperationOverlay {
                queryable: vec![path("VoiceConnectorGroupArn")?],
                ..read(
                    "VoiceConnectorGroups",
                    Identity::Arn(path("VoiceConnectorGroupArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListVoiceConnectorTerminationCredentials",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Lists the SIP credentials for the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "ListVoiceConnectors",
            OperationOverlay {
                queryable: vec![path("VoiceConnectorArn")?],
                ..read(
                    "VoiceConnectors",
                    Identity::Arn(path("VoiceConnectorArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListVoiceProfileDomains",
            OperationOverlay {
                queryable: vec![path("VoiceProfileDomainArn")?],
                ..read(
                    "VoiceProfileDomains",
                    Identity::Arn(path("VoiceProfileDomainArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListVoiceProfiles",
            deferred_missing_binding(
                &["VoiceProfileDomainId"],
                "Lists the voice profiles in a voice profile domain.",
            ),
        ),
        (
            "PutSipMediaApplicationAlexaSkillConfiguration",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Updates the Alexa Skill configuration for the SIP media application. Due to changes made by the Amazon Alexa service, this API is no longer available for use. For more information, refer to the Alexa Smart Properties page.",
            ),
        ),
        (
            "PutSipMediaApplicationLoggingConfiguration",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Updates the logging configuration for the specified SIP media application.",
            ),
        ),
        (
            "PutVoiceConnectorEmergencyCallingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId", "EmergencyCallingConfiguration"],
                "Updates a Voice Connector's emergency calling configuration.",
            ),
        ),
        (
            "PutVoiceConnectorExternalSystemsConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Adds an external systems configuration to a Voice Connector.",
            ),
        ),
        (
            "PutVoiceConnectorLoggingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId", "LoggingConfiguration"],
                "Updates a Voice Connector's logging configuration.",
            ),
        ),
        (
            "PutVoiceConnectorOrigination",
            deferred_missing_binding(
                &["VoiceConnectorId", "Origination"],
                "Updates a Voice Connector's origination settings.",
            ),
        ),
        (
            "PutVoiceConnectorProxy",
            deferred_missing_binding(
                &[
                    "VoiceConnectorId",
                    "DefaultSessionExpiryMinutes",
                    "PhoneNumberPoolCountries",
                ],
                "Puts the specified proxy configuration to the specified Amazon Chime SDK Voice Connector. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "PutVoiceConnectorStreamingConfiguration",
            deferred_missing_binding(
                &["VoiceConnectorId", "StreamingConfiguration"],
                "Updates a Voice Connector's streaming configuration settings.",
            ),
        ),
        (
            "PutVoiceConnectorTermination",
            deferred_missing_binding(
                &["VoiceConnectorId", "Termination"],
                "Updates a Voice Connector's termination settings.",
            ),
        ),
        (
            "PutVoiceConnectorTerminationCredentials",
            deferred_missing_binding(
                &["VoiceConnectorId"],
                "Updates a Voice Connector's termination credentials.",
            ),
        ),
        (
            "RestorePhoneNumber",
            deferred_missing_binding(&["PhoneNumberId"], "Restores a deleted phone number."),
        ),
        (
            "SearchAvailablePhoneNumbers",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is E164PhoneNumbers; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Searches the provisioned phone numbers in an organization.",
            ),
        ),
        (
            "StartSpeakerSearchTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "TransactionId", "VoiceProfileDomainId"],
                "Starts a speaker search task. Before starting any speaker search tasks, you must provide all notices and obtain all consents from the speaker as required under applicable privacy and biometrics laws, and as required under the AWS…",
            ),
        ),
        (
            "StartVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "TransactionId", "LanguageCode"],
                "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…",
            ),
        ),
        (
            "StopSpeakerSearchTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "SpeakerSearchTaskId"],
                "Stops a speaker search task.",
            ),
        ),
        (
            "StopVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "VoiceToneAnalysisTaskId"],
                "Stops a voice tone analysis task.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Adds a tag to the specified resource.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UntagResource",
            deferred_missing_binding(&["ResourceARN", "TagKeys"], "Removes tags from a resource."),
        ),
        (
            "UpdateGlobalSettings",
            deferred_missing_binding(
                &["VoiceConnector"],
                "Updates global settings for the Amazon Chime SDK Voice Connectors in an AWS account.",
            ),
        ),
        (
            "UpdatePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Updates phone number details, such as product type, calling name, or phone number name for the specified phone number ID. You can update one phone number detail at a time. For example, you can update either the product type,…",
            ),
        ),
        (
            "UpdatePhoneNumberSettings",
            deferred_missing_binding(
                &["CallingName"],
                "Updates the phone number settings for the administrator's AWS account, such as the default outbound calling name. You can update the default outbound calling name once every seven days. Outbound calling names can take up to 72…",
            ),
        ),
        (
            "UpdateProxySession",
            deferred_missing_binding(
                &["VoiceConnectorId", "ProxySessionId", "Capabilities"],
                "Updates the specified proxy session details, such as voice or SMS capabilities. End of support notice: On April 7, 2026, AWS will end support for Amazon Chime SDK proxy sessions.",
            ),
        ),
        (
            "UpdateSipMediaApplication",
            deferred_missing_binding(
                &["SipMediaApplicationId"],
                "Updates the details of the specified SIP media application.",
            ),
        ),
        (
            "UpdateSipMediaApplicationCall",
            deferred_missing_binding(
                &["SipMediaApplicationId", "TransactionId", "Arguments"],
                "Invokes the AWS Lambda function associated with the SIP media application and transaction ID in an update request. The Lambda function can then return a new set of actions.",
            ),
        ),
        (
            "UpdateSipRule",
            deferred_missing_binding(
                &["SipRuleId", "Name"],
                "Updates the details of the specified SIP rule.",
            ),
        ),
        (
            "UpdateVoiceConnector",
            deferred_missing_binding(
                &["VoiceConnectorId", "Name", "RequireEncryption"],
                "Updates the details for the specified Amazon Chime SDK Voice Connector.",
            ),
        ),
        (
            "UpdateVoiceConnectorGroup",
            deferred_missing_binding(
                &["VoiceConnectorGroupId", "Name", "VoiceConnectorItems"],
                "Updates the settings for the specified Amazon Chime SDK Voice Connector group.",
            ),
        ),
        (
            "UpdateVoiceProfile",
            deferred_missing_binding(
                &["VoiceProfileId", "SpeakerSearchTaskId"],
                "Updates the specified voice profile’s voice print and refreshes its expiration timestamp. As a condition of using this feature, you acknowledge that the collection, use, storage, and retention of your caller’s biometric…",
            ),
        ),
        (
            "UpdateVoiceProfileDomain",
            deferred_missing_binding(
                &["VoiceProfileDomainId"],
                "Updates the settings for the specified voice profile domain.",
            ),
        ),
        (
            "ValidateE911Address",
            deferred_missing_binding(
                &[
                    "AwsAccountId",
                    "StreetNumber",
                    "StreetInfo",
                    "City",
                    "State",
                    "Country",
                    "PostalCode",
                ],
                "Validates an address to be used for 911 calls made with Amazon Chime SDK Voice Connectors. You can use validated addresses in a Presence Information Data Format Location Object file that you include in SIP requests. That helps…",
            ),
        ),
    ])
}
