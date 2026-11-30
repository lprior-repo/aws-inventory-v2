use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociatePhoneNumberWithUser",
            deferred_missing_binding(
                &["AccountId", "UserId", "E164PhoneNumber"],
                "Associates a phone number with the specified Amazon Chime user.",
            ),
        ),
        (
            "AssociateSigninDelegateGroupsWithAccount",
            deferred_missing_binding(
                &["AccountId", "SigninDelegateGroups"],
                "Associates the specified sign-in delegate groups with the specified Amazon Chime account.",
            ),
        ),
        (
            "BatchCreateRoomMembership",
            deferred_missing_binding(
                &["AccountId", "RoomId", "MembershipItemList"],
                "Adds up to 50 members to a chat room in an Amazon Chime Enterprise account. Members can be users or bots. The member role designates whether the member is a chat room administrator or a general chat room member.",
            ),
        ),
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
            "BatchUnsuspendUser",
            deferred_missing_binding(
                &["AccountId", "UserIdList"],
                "Removes the suspension from up to 50 previously suspended users for the specified Amazon Chime EnterpriseLWA account. Only users on EnterpriseLWA accounts can be unsuspended using this action. For more information about different…",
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
            "BatchUpdateUser",
            deferred_missing_binding(
                &["AccountId", "UpdateUserRequestItems"],
                "Updates user details within the UpdateUserRequestItem object for up to 20 users for the specified Amazon Chime account. Currently, only LicenseType updates are supported for this action.",
            ),
        ),
        (
            "CreateAccount",
            deferred_missing_binding(
                &["Name"],
                "Creates an Amazon Chime account under the administrator's AWS account. Only Team account types are currently supported for this action. For more information about different account types, see Managing Your Amazon Chime Accounts…",
            ),
        ),
        (
            "CreateBot",
            deferred_missing_binding(
                &["AccountId", "DisplayName"],
                "Creates a bot for an Amazon Chime Enterprise account.",
            ),
        ),
        (
            "CreateMeetingDialOut",
            deferred_missing_binding(
                &["MeetingId", "FromPhoneNumber", "ToPhoneNumber", "JoinToken"],
                "Uses the join token and call metadata in a meeting request (From number, To number, and so forth) to initiate an outbound call to a public switched telephone network (PSTN) and join them into a Chime meeting. Also ensures that…",
            ),
        ),
        (
            "CreatePhoneNumberOrder",
            deferred_missing_binding(
                &["ProductType", "E164PhoneNumbers"],
                "Creates an order for phone numbers to be provisioned. For toll-free numbers, you cannot use the Amazon Chime Business Calling product type. For numbers outside the U.S., you must use the Amazon Chime SIP Media Application Dial-In…",
            ),
        ),
        (
            "CreateRoom",
            deferred_missing_binding(
                &["AccountId", "Name"],
                "Creates a chat room for the specified Amazon Chime Enterprise account.",
            ),
        ),
        (
            "CreateRoomMembership",
            deferred_missing_binding(
                &["AccountId", "RoomId", "MemberId"],
                "Adds a member to a chat room in an Amazon Chime Enterprise account. A member can be either a user or a bot. The member role designates whether the member is a chat room administrator or a general chat room member.",
            ),
        ),
        (
            "CreateUser",
            deferred_missing_binding(
                &["AccountId"],
                "Creates a user under the specified Amazon Chime account.",
            ),
        ),
        (
            "DeleteAccount",
            deferred_missing_binding(
                &["AccountId"],
                "Deletes the specified Amazon Chime account. You must suspend all users before deleting Team account. You can use the BatchSuspendUser action to dodo. For EnterpriseLWA and EnterpriseAD accounts, you must release the claimed…",
            ),
        ),
        (
            "DeleteEventsConfiguration",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Deletes the events configuration that allows a bot to receive outgoing events.",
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
            "DeleteRoom",
            deferred_missing_binding(
                &["AccountId", "RoomId"],
                "Deletes a chat room in an Amazon Chime Enterprise account.",
            ),
        ),
        (
            "DeleteRoomMembership",
            deferred_missing_binding(
                &["AccountId", "RoomId", "MemberId"],
                "Removes a member from a chat room in an Amazon Chime Enterprise account.",
            ),
        ),
        (
            "DisassociatePhoneNumberFromUser",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Disassociates the primary provisioned phone number from the specified Amazon Chime user.",
            ),
        ),
        (
            "DisassociateSigninDelegateGroupsFromAccount",
            deferred_missing_binding(
                &["AccountId", "GroupNames"],
                "Disassociates the specified sign-in delegate groups from the specified Amazon Chime account.",
            ),
        ),
        (
            "GetAccount",
            deferred_missing_binding(
                &["AccountId"],
                "Retrieves details for the specified Amazon Chime account, such as account type and supported licenses.",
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
            "GetBot",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Retrieves details for the specified bot, such as bot email address, bot type, status, and display name.",
            ),
        ),
        (
            "GetEventsConfiguration",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Gets details for an events configuration that allows a bot to receive outgoing events, such as an HTTPS endpoint or Lambda function ARN.",
            ),
        ),
        (
            "GetGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is BusinessCalling, VoiceConnector; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings.",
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
            "GetRetentionSettings",
            deferred_missing_binding(
                &["AccountId"],
                "Gets the retention settings for the specified Amazon Chime Enterprise account. For more information about retention settings, see Managing Chat Retention Policies in the Amazon Chime Administration Guide .",
            ),
        ),
        (
            "GetRoom",
            deferred_missing_binding(
                &["AccountId", "RoomId"],
                "Retrieves room details, such as the room name, for a room in an Amazon Chime Enterprise account.",
            ),
        ),
        (
            "GetUser",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Retrieves details for the specified user ID, such as primary email address, license type,and personal meeting PIN. To retrieve user details with an email address instead of a user ID, use the ListUsers action, and then filter by…",
            ),
        ),
        (
            "GetUserSettings",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Retrieves settings for the specified user ID, such as any associated phone number settings.",
            ),
        ),
        (
            "InviteUsers",
            deferred_missing_binding(
                &["AccountId", "UserEmailList"],
                "Sends email to a maximum of 50 users, inviting them to the specified Amazon Chime Team account. Only Team account types are currently supported for this action.",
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
            "ListBots",
            deferred_missing_binding(
                &["AccountId"],
                "Lists the bots associated with the administrator's Amazon Chime Enterprise account ID.",
            ),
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
            "ListRoomMemberships",
            deferred_missing_binding(
                &["AccountId", "RoomId"],
                "Lists the membership details for the specified room in an Amazon Chime Enterprise account, such as the members' IDs, email addresses, and names.",
            ),
        ),
        (
            "ListRooms",
            deferred_missing_binding(
                &["AccountId"],
                "Lists the room details for the specified Amazon Chime Enterprise account. Optionally, filter the results by a member ID (user ID or bot ID) to see a list of rooms that the member belongs to.",
            ),
        ),
        (
            "ListSupportedPhoneNumberCountries",
            deferred_missing_binding(&["ProductType"], "Lists supported phone number countries."),
        ),
        (
            "ListUsers",
            deferred_missing_binding(
                &["AccountId"],
                "Lists the users that belong to the specified Amazon Chime account. You can specify an email address to list only the user that the email address belongs to.",
            ),
        ),
        (
            "LogoutUser",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Logs out the specified user from all of the devices they are currently logged into.",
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
            "PutRetentionSettings",
            deferred_missing_binding(
                &["AccountId", "RetentionSettings"],
                "Puts retention settings for the specified Amazon Chime Enterprise account. We recommend using AWS CloudTrail to monitor usage of this API for your account. For more information, see Logging Amazon Chime API Calls with AWS…",
            ),
        ),
        (
            "RedactConversationMessage",
            deferred_missing_binding(
                &["AccountId", "ConversationId", "MessageId"],
                "Redacts the specified message from the specified Amazon Chime conversation.",
            ),
        ),
        (
            "RedactRoomMessage",
            deferred_missing_binding(
                &["AccountId", "RoomId", "MessageId"],
                "Redacts the specified message from the specified Amazon Chime channel.",
            ),
        ),
        (
            "RegenerateSecurityToken",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Regenerates the security token for a bot.",
            ),
        ),
        (
            "ResetPersonalPIN",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Resets the personal meeting PIN for the specified user on an Amazon Chime account. Returns the User object with the updated personal meeting PIN.",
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
            "UpdateAccount",
            deferred_missing_binding(
                &["AccountId"],
                "Updates account details for the specified Amazon Chime account. Currently, only account name and default license updates are supported for this action.",
            ),
        ),
        (
            "UpdateAccountSettings",
            deferred_missing_binding(
                &["AccountId", "AccountSettings"],
                "Updates the settings for the specified Amazon Chime account. You can update settings for remote control of shared screens, or for the dial-out option. For more information about these settings, see Use the Policies Page in the…",
            ),
        ),
        (
            "UpdateBot",
            deferred_missing_binding(
                &["AccountId", "BotId"],
                "Updates the status of the specified bot, such as starting or stopping the bot from running in your Amazon Chime Enterprise account.",
            ),
        ),
        (
            "UpdateGlobalSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings.",
            ),
        ),
        (
            "UpdatePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Updates phone number details, such as product type or calling name, for the specified phone number ID. You can update one phone number detail at a time. For example, you can update either the product type or the calling name in…",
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
            "UpdateRoom",
            deferred_missing_binding(
                &["AccountId", "RoomId"],
                "Updates room details, such as the room name, for a room in an Amazon Chime Enterprise account.",
            ),
        ),
        (
            "UpdateRoomMembership",
            deferred_missing_binding(
                &["AccountId", "RoomId", "MemberId"],
                "Updates room membership details, such as the member role, for a room in an Amazon Chime Enterprise account. The member role designates whether the member is a chat room administrator or a general chat room member. The member role…",
            ),
        ),
        (
            "UpdateUser",
            deferred_missing_binding(
                &["AccountId", "UserId"],
                "Updates user details for a specified user ID. Currently, only LicenseType updates are supported for this action.",
            ),
        ),
        (
            "UpdateUserSettings",
            deferred_missing_binding(
                &["AccountId", "UserId", "UserSettings"],
                "Updates the settings for the specified user, such as phone number settings.",
            ),
        ),
    ])
}
