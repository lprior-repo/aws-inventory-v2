use super::super::exclude_members;
use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AssociateOriginationIdentity,
            AssociateProtectConfiguration,
            CreateConfigurationSet,
            CreateEventDestination,
            CreateNotifyConfiguration,
            CreateOptOutList,
            CreatePool,
            CreateProtectConfiguration,
            CreateRcsAgent,
            CreateRegistration,
            CreateRegistrationAssociation,
            CreateRegistrationAttachment,
            CreateRegistrationVersion,
            CreateVerifiedDestinationNumber,
            DeleteAccountDefaultProtectConfiguration,
            DeleteConfigurationSet,
            DeleteDefaultMessageType,
            DeleteDefaultSenderId,
            DeleteEventDestination,
            DeleteKeyword,
            DeleteMediaMessageSpendLimitOverride,
            DeleteNotifyConfiguration,
            DeleteNotifyMessageSpendLimitOverride,
            DeleteOptOutList,
            DeleteOptedOutNumber,
            DeletePool,
            DeleteProtectConfiguration,
            DeleteProtectConfigurationRuleSetNumberOverride,
            DeleteRcsAgent,
            DeleteRcsMessageSpendLimitOverride,
            DeleteRegistration,
            DeleteRegistrationAttachment,
            DeleteRegistrationFieldValue,
            DeleteResourcePolicy,
            DeleteTextMessageSpendLimitOverride,
            DeleteVerifiedDestinationNumber,
            DeleteVoiceMessageSpendLimitOverride,
            DisassociateOriginationIdentity,
            DisassociateProtectConfiguration,
            DiscardRegistrationVersion,
            PutKeyword,
            PutMessageFeedback,
            PutOptedOutNumber,
            PutProtectConfigurationRuleSetNumberOverride,
            PutRegistrationFieldValue,
            PutResourcePolicy,
            ReleasePhoneNumber,
            ReleaseSenderId,
            RequestPhoneNumber,
            RequestSenderId,
            SendDestinationNumberVerificationCode,
            SendMediaMessage,
            SendNotifyTextMessage,
            SendNotifyVoiceMessage,
            SendRcsMessage,
            SendTextMessage,
            SendVoiceMessage,
            SetAccountDefaultProtectConfiguration,
            SetDefaultMessageFeedbackEnabled,
            SetDefaultMessageType,
            SetDefaultSenderId,
            SetMediaMessageSpendLimitOverride,
            SetNotifyMessageSpendLimitOverride,
            SetRcsMessageSpendLimitOverride,
            SetTextMessageSpendLimitOverride,
            SetVoiceMessageSpendLimitOverride,
            SubmitRegistrationVersion,
            TagResource,
            UntagResource,
            UpdateEventDestination,
            UpdateNotifyConfiguration,
            UpdatePhoneNumber,
            UpdatePool,
            UpdateProtectConfiguration,
            UpdateProtectConfigurationCountryRuleSet,
            UpdateRcsAgent,
            UpdateSenderId
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![CarrierLookup], DenyReason::Paid),
    Group::summary(ops![
        DescribeAccountAttributes,
        DescribeAccountLimits,
        DescribeNotifyTemplates,
        DescribeRegistrationAttachments,
        DescribeRegistrationTypeDefinitions,
        DescribeSpendLimits,
        ListNotifyCountries
    ]),
    Group::context(ops![DescribeKeywords], "OriginationIdentity"),
    Group::context(ops![DescribeOptedOutNumbers], "OptOutListName"),
    Group::context(ops![DescribeRcsAgentCountryLaunchStatus], "RcsAgentId"),
    Group::context(
        ops![
            DescribeRegistrationFieldDefinitions,
            DescribeRegistrationSectionDefinitions
        ],
        "RegistrationType",
    ),
    Group::context(
        ops![
            DescribeRegistrationFieldValues,
            DescribeRegistrationVersions,
            ListRegistrationAssociations
        ],
        "RegistrationId",
    ),
    Group::context(
        ops![GetProtectConfigurationCountryRuleSet],
        "ProtectConfigurationId, NumberCapability",
    ),
    Group::context(ops![GetResourcePolicy, ListTagsForResource], "ResourceArn"),
    Group::context(
        ops![ListAvailablePhoneNumbers],
        "IsoCountryCode, NumberCapabilities, NumberType",
    ),
    Group::context(ops![ListPoolOriginationIdentities], "PoolId"),
    Group::context(
        ops![ListProtectConfigurationRuleSetNumberOverrides],
        "ProtectConfigurationId",
    ),
    Group::context(
        ops![VerifyDestinationNumber],
        "VerifiedDestinationNumberId, VerificationCode",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "DescribeConfigurationSets",
        "ConfigurationSets",
        Id::Arn("ConfigurationSetArn"),
        Some(("NextToken", "NextToken")),
        &[
            "ConfigurationSetArn",
            "ConfigurationSetName",
            "DefaultMessageType",
            "DefaultSenderId",
            "ProtectConfigurationId",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeNotifyConfigurations",
        "NotifyConfigurations",
        Id::Arn("NotifyConfigurationArn"),
        Some(("NextToken", "NextToken")),
        &[
            "NotifyConfigurationArn",
            "NotifyConfigurationId",
            "DisplayName",
            "UseCase",
            "Status",
            "PoolId",
        ],
        None,
    ),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..Resource::regional_inventory(
            "DescribeOptOutLists",
            "OptOutLists",
            Id::Arn("OptOutListArn"),
            Some(("NextToken", "NextToken")),
            &["OptOutListArn", "OptOutListName"],
            None,
        )
    },
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..Resource::regional_inventory(
            "DescribePhoneNumbers",
            "PhoneNumbers",
            Id::Arn("PhoneNumberArn"),
            Some(("NextToken", "NextToken")),
            &[
                "PhoneNumberArn",
                "PhoneNumberId",
                "Status",
                "MessageType",
                "NumberType",
                "TwoWayChannelArn",
                "OptOutListName",
                "PoolId",
                "RegistrationId",
            ],
            None,
        )
    },
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..Resource::regional_inventory(
            "DescribePools",
            "Pools",
            Id::Arn("PoolArn"),
            Some(("NextToken", "NextToken")),
            &[
                "PoolArn",
                "PoolId",
                "Status",
                "MessageType",
                "TwoWayChannelArn",
                "OptOutListName",
            ],
            None,
        )
    },
    Resource::regional_inventory(
        "DescribeProtectConfigurations",
        "ProtectConfigurations",
        Id::Arn("ProtectConfigurationArn"),
        Some(("NextToken", "NextToken")),
        &["ProtectConfigurationArn", "ProtectConfigurationId"],
        None,
    ),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..Resource::regional_inventory(
            "DescribeRcsAgents",
            "RcsAgents",
            Id::Arn("RcsAgentArn"),
            Some(("NextToken", "NextToken")),
            &[
                "RcsAgentArn",
                "RcsAgentId",
                "Status",
                "PoolId",
                "OptOutListName",
            ],
            None,
        )
    },
    Resource::regional_inventory(
        "DescribeRegistrations",
        "Registrations",
        Id::Arn("RegistrationArn"),
        Some(("NextToken", "NextToken")),
        &[
            "RegistrationArn",
            "RegistrationId",
            "RegistrationType",
            "RegistrationStatus",
        ],
        None,
    ),
    Resource {
        fixed: &[Input::String("Owner", "SELF")],
        ..Resource::regional_inventory(
            "DescribeSenderIds",
            "SenderIds",
            Id::Arn("SenderIdArn"),
            Some(("NextToken", "NextToken")),
            &["SenderIdArn", "SenderId", "RegistrationId"],
            None,
        )
    },
    Resource::regional_inventory(
        "DescribeVerifiedDestinationNumbers",
        "VerifiedDestinationNumbers",
        Id::Arn("VerifiedDestinationNumberArn"),
        Some(("NextToken", "NextToken")),
        &[
            "VerifiedDestinationNumberArn",
            "VerifiedDestinationNumberId",
            "Status",
            "RcsAgentId",
        ],
        None,
    ),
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
