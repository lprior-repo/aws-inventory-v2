use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
            "CreateVoiceConnector",
            deferred_missing_binding(
                &["Name", "RequireEncryption"],
                "Creates an Amazon Chime SDK Voice Connector. For more information about Voice Connectors, see Managing Amazon Chime SDK Voice Connector groups in the Amazon Chime SDK Administrator Guide .",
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
            "GetGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is VoiceConnector; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the global settings for the Amazon Chime SDK Voice Connectors in an AWS account.",
            ),
        ),
        (
            "GetPhoneNumberSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is CallingName, CallingNameUpdatedTimestamp; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the phone number settings for the administrator's AWS account, such as the default outbound calling name.",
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
            "SearchAvailablePhoneNumbers",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is E164PhoneNumbers; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Searches the provisioned phone numbers in an organization.",
            ),
        ),
        (
            "StartVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["VoiceConnectorId", "TransactionId", "LanguageCode"],
                "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociatePhoneNumbersWithVoiceConnector",
    "AssociatePhoneNumbersWithVoiceConnectorGroup",
    "CreatePhoneNumberOrder",
    "CreateProxySession",
    "CreateSipRule",
    "CreateVoiceConnectorGroup",
    "CreateVoiceProfile",
    "CreateVoiceProfileDomain",
    "DeleteProxySession",
    "DeleteSipMediaApplication",
    "DeleteSipRule",
    "DeleteVoiceConnector",
    "DeleteVoiceConnectorEmergencyCallingConfiguration",
    "DeleteVoiceConnectorExternalSystemsConfiguration",
    "DeleteVoiceConnectorGroup",
    "DeleteVoiceConnectorOrigination",
    "DeleteVoiceConnectorProxy",
    "DeleteVoiceConnectorStreamingConfiguration",
    "DeleteVoiceConnectorTermination",
    "DeleteVoiceConnectorTerminationCredentials",
    "DeleteVoiceProfile",
    "DeleteVoiceProfileDomain",
    "DisassociatePhoneNumbersFromVoiceConnector",
    "DisassociatePhoneNumbersFromVoiceConnectorGroup",
    "GetPhoneNumber",
    "GetPhoneNumberOrder",
    "GetProxySession",
    "GetSipMediaApplicationAlexaSkillConfiguration",
    "GetSipMediaApplicationLoggingConfiguration",
    "GetSpeakerSearchTask",
    "GetVoiceConnectorEmergencyCallingConfiguration",
    "GetVoiceConnectorExternalSystemsConfiguration",
    "GetVoiceConnectorLoggingConfiguration",
    "GetVoiceConnectorOrigination",
    "GetVoiceConnectorProxy",
    "GetVoiceConnectorStreamingConfiguration",
    "GetVoiceConnectorTermination",
    "GetVoiceConnectorTerminationHealth",
    "GetVoiceProfile",
    "GetVoiceProfileDomain",
    "GetVoiceToneAnalysisTask",
    "ListProxySessions",
    "ListSupportedPhoneNumberCountries",
    "ListTagsForResource",
    "ListVoiceConnectorTerminationCredentials",
    "ListVoiceProfiles",
    "PutSipMediaApplicationAlexaSkillConfiguration",
    "PutSipMediaApplicationLoggingConfiguration",
    "PutVoiceConnectorEmergencyCallingConfiguration",
    "PutVoiceConnectorExternalSystemsConfiguration",
    "PutVoiceConnectorLoggingConfiguration",
    "PutVoiceConnectorOrigination",
    "PutVoiceConnectorProxy",
    "PutVoiceConnectorStreamingConfiguration",
    "PutVoiceConnectorTermination",
    "PutVoiceConnectorTerminationCredentials",
    "RestorePhoneNumber",
    "StartSpeakerSearchTask",
    "StopSpeakerSearchTask",
    "StopVoiceToneAnalysisTask",
    "TagResource",
    "UntagResource",
    "UpdateGlobalSettings",
    "UpdatePhoneNumber",
    "UpdatePhoneNumberSettings",
    "UpdateProxySession",
    "UpdateSipMediaApplication",
    "UpdateSipMediaApplicationCall",
    "UpdateSipRule",
    "UpdateVoiceConnector",
    "UpdateVoiceConnectorGroup",
    "UpdateVoiceProfile",
    "UpdateVoiceProfileDomain",
    "ValidateE911Address",
];
