service_policy! { "chime";
    calls plans [
        ("ListAccounts", deferred(CHIME_RETIRED)),
    ]
    review {
        "BatchDeletePhoneNumber" => Requires(&["PhoneNumberIds"], "Moves phone numbers into the Deletion queue . Phone numbers must be disassociated from any users or Amazon Chime Voice Connectors before they can be deleted. Phone numbers remain in the Deletion queue for 7 days before they are…"),
        "BatchSuspendUser" => Requires(&["AccountId", "UserIdList"], "Suspends up to 50 users from a Team or EnterpriseLWA Amazon Chime account. For more information about different account types, see Managing Your Amazon Chime Accounts in the Amazon Chime Administration Guide . Users suspended…"),
        "BatchUpdatePhoneNumber" => Requires(&["UpdatePhoneNumberRequestItems"], "Updates phone number product types or calling names. You can update one attribute at a time for each UpdatePhoneNumberRequestItem . For example, you can update the product type or the calling name. For toll-free numbers, you…"),
        "DeletePhoneNumber" => Requires(&["PhoneNumberId"], "Moves the specified phone number into the Deletion queue . A phone number must be disassociated from any users or Amazon Chime Voice Connectors before it can be deleted. Deleted phone numbers remain in the Deletion queue for 7…"),
        "GetAccountSettings" => Requires(&["AccountId"], "Retrieves account settings for the specified Amazon Chime account ID, such as remote control and dialout settings. For more information about these settings, see Use the Policies Page in the Amazon Chime Administration Guide ."),
        "GetGlobalSettings" => Output("BusinessCalling, VoiceConnector", "Retrieves global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings."),
        "GetPhoneNumberSettings" => Output("CallingName, CallingNameUpdatedTimestamp", "Retrieves the phone number settings for the administrator's AWS account, such as the default outbound calling name."),
        "GetRetentionSettings" => Requires(&["AccountId"], "Gets the retention settings for the specified Amazon Chime Enterprise account. For more information about retention settings, see Managing Chat Retention Policies in the Amazon Chime Administration Guide ."),
        "ListPhoneNumberOrders" => Output("PhoneNumberOrders", "Lists the phone number orders for the administrator's Amazon Chime account."),
        "ListPhoneNumbers" => Output("PhoneNumbers", "Lists the phone numbers for the specified Amazon Chime account, Amazon Chime user, Amazon Chime Voice Connector, or Amazon Chime Voice Connector group."),
        "PutEventsConfiguration" => Requires(&["AccountId", "BotId"], "Creates an events configuration that allows a bot to receive outgoing events sent by Amazon Chime. Choose either an HTTPS endpoint or a Lambda function ARN. For more information, see Bot ."),
        "RestorePhoneNumber" => Requires(&["PhoneNumberId"], "Moves a phone number from the Deletion queue back into the phone number Inventory ."),
        "SearchAvailablePhoneNumbers" => Output("E164PhoneNumbers", "Searches for phone numbers that can be ordered. For US numbers, provide at least one of the following search filters: AreaCode , City , State , or TollFreePrefix . If you provide City , you must also provide State . Numbers…"),
        "UpdateGlobalSettings" => Output("not an inventory record", "Updates global settings for the administrator's AWS account, such as Amazon Chime Business Calling and Amazon Chime Voice Connector settings."),
    }
    model [
        AssociatePhoneNumberWithUser, AssociateSigninDelegateGroupsWithAccount,
        BatchCreateRoomMembership, BatchUnsuspendUser, BatchUpdateUser, CreateAccount, CreateBot,
        CreateMeetingDialOut, CreatePhoneNumberOrder, CreateRoom, CreateRoomMembership, CreateUser,
        DeleteAccount, DeleteEventsConfiguration, DeleteRoom, DeleteRoomMembership,
        DisassociatePhoneNumberFromUser, DisassociateSigninDelegateGroupsFromAccount, GetAccount,
        GetBot, GetEventsConfiguration, GetPhoneNumber, GetPhoneNumberOrder, GetRoom, GetUser,
        GetUserSettings, InviteUsers, ListBots, ListRoomMemberships, ListRooms,
        ListSupportedPhoneNumberCountries, ListUsers, LogoutUser, PutRetentionSettings,
        RedactConversationMessage, RedactRoomMessage, RegenerateSecurityToken, ResetPersonalPIN,
        UpdateAccount, UpdateAccountSettings, UpdateBot, UpdatePhoneNumber, UpdatePhoneNumberSettings,
        UpdateRoom, UpdateRoomMembership, UpdateUser, UpdateUserSettings,
    ]
}

const CHIME_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Chime reached full shutdown on February 20, 2026; ListAccounts is retired.";
