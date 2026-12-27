use super::super::exclude_members;
use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AssociateOriginationIdentity, AssociateProtectConfiguration, CreateConfigurationSet,
        CreateEventDestination, CreateNotifyConfiguration, CreateOptOutList, CreatePool,
        CreateProtectConfiguration, CreateRcsAgent, CreateRegistration,
        CreateRegistrationAssociation, CreateRegistrationAttachment, CreateRegistrationVersion,
        CreateVerifiedDestinationNumber, DeleteAccountDefaultProtectConfiguration,
        DeleteConfigurationSet, DeleteDefaultMessageType, DeleteDefaultSenderId,
        DeleteEventDestination, DeleteKeyword, DeleteMediaMessageSpendLimitOverride,
        DeleteNotifyConfiguration, DeleteNotifyMessageSpendLimitOverride, DeleteOptOutList,
        DeleteOptedOutNumber, DeletePool, DeleteProtectConfiguration,
        DeleteProtectConfigurationRuleSetNumberOverride, DeleteRcsAgent,
        DeleteRcsMessageSpendLimitOverride, DeleteRegistration, DeleteRegistrationAttachment,
        DeleteRegistrationFieldValue, DeleteResourcePolicy, DeleteTextMessageSpendLimitOverride,
        DeleteVerifiedDestinationNumber, DeleteVoiceMessageSpendLimitOverride,
        DisassociateOriginationIdentity, DisassociateProtectConfiguration,
        DiscardRegistrationVersion, PutKeyword, PutMessageFeedback, PutOptedOutNumber,
        PutProtectConfigurationRuleSetNumberOverride, PutRegistrationFieldValue, PutResourcePolicy,
        ReleasePhoneNumber, ReleaseSenderId, RequestPhoneNumber, RequestSenderId,
        SendDestinationNumberVerificationCode, SendMediaMessage, SendNotifyTextMessage,
        SendNotifyVoiceMessage, SendRcsMessage, SendTextMessage, SendVoiceMessage,
        SetAccountDefaultProtectConfiguration, SetDefaultMessageFeedbackEnabled,
        SetDefaultMessageType, SetDefaultSenderId, SetMediaMessageSpendLimitOverride,
        SetNotifyMessageSpendLimitOverride, SetRcsMessageSpendLimitOverride,
        SetTextMessageSpendLimitOverride, SetVoiceMessageSpendLimitOverride,
        SubmitRegistrationVersion, TagResource, UntagResource, UpdateEventDestination,
        UpdateNotifyConfiguration, UpdatePhoneNumber, UpdatePool, UpdateProtectConfiguration,
        UpdateProtectConfigurationCountryRuleSet, UpdateRcsAgent, UpdateSenderId,
    ],
    deny(DenyReason::Paid) => [CarrierLookup],
    summary => [
        DescribeAccountAttributes, DescribeAccountLimits, DescribeNotifyTemplates,
        DescribeRegistrationAttachments, DescribeRegistrationTypeDefinitions, DescribeSpendLimits,
        ListNotifyCountries,
    ],
    context("OriginationIdentity") => [DescribeKeywords],
    context("OptOutListName") => [DescribeOptedOutNumbers],
    context("RcsAgentId") => [DescribeRcsAgentCountryLaunchStatus],
    context("RegistrationType") => [
        DescribeRegistrationFieldDefinitions, DescribeRegistrationSectionDefinitions,
    ],
    context("RegistrationId") => [
        DescribeRegistrationFieldValues, DescribeRegistrationVersions, ListRegistrationAssociations,
    ],
    context("ProtectConfigurationId, NumberCapability") => [GetProtectConfigurationCountryRuleSet],
    context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
    context("IsoCountryCode, NumberCapabilities, NumberType") => [ListAvailablePhoneNumbers],
    context("PoolId") => [ListPoolOriginationIdentities],
    context("ProtectConfigurationId") => [ListProtectConfigurationRuleSetNumberOverrides],
    context("VerifiedDestinationNumberId, VerificationCode") => [VerifyDestinationNumber],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "DescribeConfigurationSets", "ConfigurationSets", Id::Arn("ConfigurationSetArn"), Next,
    &[
        "ConfigurationSetArn", "ConfigurationSetName", "DefaultMessageType", "DefaultSenderId",
        "ProtectConfigurationId",
    ]),
    inventory!(Region "DescribeNotifyConfigurations", "NotifyConfigurations", Id::Arn("NotifyConfigurationArn"), Next,
        &["NotifyConfigurationArn", "NotifyConfigurationId", "DisplayName", "UseCase", "Status", "PoolId"]),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..inventory!(Region "DescribeOptOutLists", "OptOutLists", Id::Arn("OptOutListArn"), Next,
            &["OptOutListArn", "OptOutListName"])
    },
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..inventory!(Region "DescribePhoneNumbers", "PhoneNumbers", Id::Arn("PhoneNumberArn"), Next,
        &[
            "PhoneNumberArn", "PhoneNumberId", "Status", "MessageType", "NumberType",
            "TwoWayChannelArn", "OptOutListName", "PoolId", "RegistrationId",
        ])
    },
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..inventory!(Region "DescribePools", "Pools", Id::Arn("PoolArn"), Next,
            &["PoolArn", "PoolId", "Status", "MessageType", "TwoWayChannelArn", "OptOutListName"])
    },
    inventory!(Region "DescribeProtectConfigurations", "ProtectConfigurations", Id::Arn("ProtectConfigurationArn"), Next,
        &["ProtectConfigurationArn", "ProtectConfigurationId"]),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..inventory!(Region "DescribeRcsAgents", "RcsAgents", Id::Arn("RcsAgentArn"), Next,
            &["RcsAgentArn", "RcsAgentId", "Status", "PoolId", "OptOutListName"])
    },
    inventory!(Region "DescribeRegistrations", "Registrations", Id::Arn("RegistrationArn"), Next,
        &["RegistrationArn", "RegistrationId", "RegistrationType", "RegistrationStatus"]),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..inventory!(Region "DescribeSenderIds", "SenderIds", Id::Arn("SenderIdArn"), Next,
            &["SenderIdArn", "SenderId", "RegistrationId"])
    },
    inventory!(Region "DescribeVerifiedDestinationNumbers", "VerifiedDestinationNumbers", Id::Arn("VerifiedDestinationNumberArn"), Next,
        &["VerifiedDestinationNumberArn", "VerifiedDestinationNumberId", "Status", "RcsAgentId"]),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("pinpoint-sms-voice-v2", GROUPS, RESOURCES)?;
    exclude_members(
        &mut service,
        "DescribePhoneNumbers",
        &["PhoneNumbers.PhoneNumber"],
    )?;
    exclude_members(
        &mut service,
        "DescribeVerifiedDestinationNumbers",
        &["VerifiedDestinationNumbers.DestinationPhoneNumber"],
    )?;
    Ok(service)
}
