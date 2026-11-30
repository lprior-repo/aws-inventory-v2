use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchDeletePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberIds"],
                "Moves phone numbers into the Deletion queue . Phone numbers must be disassociated from any users or Amazon Chime Voice Connectors before they can be deleted. Phone numbers remain in the Deletion queue for 7 days before they are…",
            ),
        ),
        (
            "BatchSuspendUser",
            deferred_missing_binding(
                &["AccountId", "UserIdList"],
                "Suspends up to 50 users from a Team or EnterpriseLWA Amazon Chime account. For more information about different account types, see Managing Your Amazon Chime Accounts in the Amazon Chime Administration Guide . Users suspended…",
            ),
        ),
        (
            "BatchUpdatePhoneNumber",
            deferred_missing_binding(
                &["UpdatePhoneNumberRequestItems"],
                "Updates phone number product types or calling names. You can update one attribute at a time for each UpdatePhoneNumberRequestItem . For example, you can update the product type or the calling name. For toll-free numbers, you…",
            ),
        ),
        (
            "DeletePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Moves the specified phone number into the Deletion queue . A phone number must be disassociated from any users or Amazon Chime Voice Connectors before it can be deleted. Deleted phone numbers remain in the Deletion queue for 7…",
            ),
        ),
        (
            "GetAccountSettings",
            deferred_missing_binding(
                &["AccountId"],
                "Retrieves account settings for the specified Amazon Chime account ID, such as remote control and dialout settings. For more information about these settings, see Use the Policies Page in the Amazon Chime Administration Guide .",
            ),
        ),
        (
            "GetGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is BusinessCalling, VoiceConnector; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings.",
            ),
        ),
        (
            "GetPhoneNumberSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is CallingName, CallingNameUpdatedTimestamp; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the phone number settings for the administrator's AWS account, such as the default outbound calling name.",
            ),
        ),
        (
            "GetRetentionSettings",
            deferred_missing_binding(
                &["AccountId"],
                "Gets the retention settings for the specified Amazon Chime Enterprise account. For more information about retention settings, see Managing Chat Retention Policies in the Amazon Chime Administration Guide .",
            ),
        ),
        (
            "ListAccounts",
            OperationOverlay {
                queryable: vec![path("AccountId")?],
                ..read(
                    "Accounts",
                    Identity::Key(vec![path("AccountId")?]),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPhoneNumberOrders",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PhoneNumberOrders; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the phone number orders for the administrator's Amazon Chime account.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListPhoneNumbers",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PhoneNumbers; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the phone numbers for the specified Amazon Chime account, Amazon Chime user, Amazon Chime Voice Connector, or Amazon Chime Voice Connector group.",
            ),
        ),
        (
            "PutEventsConfiguration",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Creates an events configuration that allows a bot to receive outgoing events sent by Amazon Chime. Choose either an HTTPS endpoint or a Lambda function ARN. For more information, see Bot .",
            ),
        ),
        (
            "RestorePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Moves a phone number from the Deletion queue back into the phone number Inventory .",
            ),
        ),
        (
            "SearchAvailablePhoneNumbers",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is E164PhoneNumbers; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Searches for phone numbers that can be ordered. For US numbers, provide at least one of the following search filters: AreaCode , City , State , or TollFreePrefix . If you provide City , you must also provide State . Numbers…",
            ),
        ),
        (
            "UpdateGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings.",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociatePhoneNumberWithUser",
    "AssociateSigninDelegateGroupsWithAccount",
    "BatchCreateRoomMembership",
    "BatchUnsuspendUser",
    "BatchUpdateUser",
    "CreateAccount",
    "CreateBot",
    "CreateMeetingDialOut",
    "CreatePhoneNumberOrder",
    "CreateRoom",
    "CreateRoomMembership",
    "CreateUser",
    "DeleteAccount",
    "DeleteEventsConfiguration",
    "DeleteRoom",
    "DeleteRoomMembership",
    "DisassociatePhoneNumberFromUser",
    "DisassociateSigninDelegateGroupsFromAccount",
    "GetAccount",
    "GetBot",
    "GetEventsConfiguration",
    "GetPhoneNumber",
    "GetPhoneNumberOrder",
    "GetRoom",
    "GetUser",
    "GetUserSettings",
    "InviteUsers",
    "ListBots",
    "ListRoomMemberships",
    "ListRooms",
    "ListSupportedPhoneNumberCountries",
    "ListUsers",
    "LogoutUser",
    "PutRetentionSettings",
    "RedactConversationMessage",
    "RedactRoomMessage",
    "RegenerateSecurityToken",
    "ResetPersonalPIN",
    "UpdateAccount",
    "UpdateAccountSettings",
    "UpdateBot",
    "UpdatePhoneNumber",
    "UpdatePhoneNumberSettings",
    "UpdateRoom",
    "UpdateRoomMembership",
    "UpdateUser",
    "UpdateUserSettings",
];
