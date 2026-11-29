use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ActivateEvaluationForm",
            deferred_missing_binding(
                &["InstanceId", "EvaluationFormId", "EvaluationFormVersion"],
                "Activates an evaluation form in the specified Connect Customer instance. After the evaluation form is activated, it is available to start new evaluations based on the form.",
            ),
        ),
        (
            "AssociateAnalyticsDataSet",
            deferred_missing_binding(
                &["InstanceId", "DataSetId"],
                "Associates the specified dataset for a Connect Customer instance with the target account. You can associate only one dataset in a single call.",
            ),
        ),
        (
            "AssociateApprovedOrigin",
            deferred_missing_binding(
                &["InstanceId", "Origin"],
                "This API is in preview release for Connect Customer and is subject to change. Associates an approved origin to an Connect Customer instance.",
            ),
        ),
        (
            "AssociateBot",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Allows the specified Connect Customer instance to access the specified Amazon Lex or Amazon Lex V2 bot.",
            ),
        ),
        (
            "AssociateContactWithUser",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "UserId"],
                "Associates a queued contact with an agent. Use cases Following are common uses cases for this API: Programmatically assign queued contacts to available users. Leverage the IAM context key connect:PreferredUserArn to restrict…",
            ),
        ),
        (
            "AssociateDefaultVocabulary",
            deferred_missing_binding(
                &["InstanceId", "LanguageCode"],
                "Associates an existing vocabulary as the default. Contact Lens for Connect Customer uses the vocabulary in post-call and real-time analysis sessions for the given language.",
            ),
        ),
        (
            "AssociateEmailAddressAlias",
            deferred_missing_binding(
                &["EmailAddressId", "InstanceId", "AliasConfiguration"],
                "Associates an email address alias with an existing email address in an Connect Customer instance. This creates a forwarding relationship where emails sent to the alias email address are automatically forwarded to the primary…",
            ),
        ),
        (
            "AssociateFlow",
            deferred_missing_binding(
                &["InstanceId", "ResourceId", "FlowId", "ResourceType"],
                "Associates a connect resource to a flow.",
            ),
        ),
        (
            "AssociateHoursOfOperations",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "HoursOfOperationId",
                    "ParentHoursOfOperationConfigs",
                ],
                "Associates a set of hours of operations with another hours of operation. For more information about inheriting overrides from parent hours of operation, see Hours of operation overrides in the Administrator Guide.",
            ),
        ),
        (
            "AssociateInstanceStorageConfig",
            deferred_missing_binding(
                &["InstanceId", "ResourceType", "StorageConfig"],
                "This API is in preview release for Connect Customer and is subject to change. Associates a storage resource type for the first time. You can only associate one type of storage configuration in a single call. This means, for…",
            ),
        ),
        (
            "AssociateLambdaFunction",
            deferred_missing_binding(
                &["InstanceId", "FunctionArn"],
                "This API is in preview release for Connect Customer and is subject to change. Allows the specified Connect Customer instance to access the specified Lambda function.",
            ),
        ),
        (
            "AssociateLexBot",
            deferred_missing_binding(
                &["InstanceId", "LexBot"],
                "This API is in preview release for Connect Customer and is subject to change. Allows the specified Connect Customer instance to access the specified Amazon Lex V1 bot. This API only supports the association of Amazon Lex V1 bots.",
            ),
        ),
        (
            "AssociatePhoneNumberContactFlow",
            deferred_missing_binding(
                &["PhoneNumberId", "InstanceId", "ContactFlowId"],
                "Associates a flow with a phone number claimed to your Connect Customer instance. If the number is claimed to a traffic distribution group, and you are calling this API using an instance in the Amazon Web Services Region where the…",
            ),
        ),
        (
            "AssociateQueueEmailAddresses",
            deferred_missing_binding(
                &["InstanceId", "QueueId", "EmailAddressesConfig"],
                "Associates a set of email addresses with a queue to enable agents to select different \"From\" (system) email addresses when replying to inbound email contacts or initiating outbound email contacts. This allows agents to handle…",
            ),
        ),
        (
            "AssociateQueueQuickConnects",
            deferred_missing_binding(
                &["InstanceId", "QueueId", "QuickConnectIds"],
                "Associates a set of quick connects with a queue.",
            ),
        ),
        (
            "AssociateRoutingProfileQueues",
            deferred_missing_binding(
                &["InstanceId", "RoutingProfileId"],
                "Associates a set of queues with a routing profile.",
            ),
        ),
        (
            "AssociateSecurityKey",
            deferred_missing_binding(
                &["InstanceId", "Key"],
                "This API is in preview release for Connect Customer and is subject to change. Associates a security key to the instance.",
            ),
        ),
        (
            "AssociateSecurityProfiles",
            deferred_missing_binding(
                &["InstanceId", "SecurityProfiles", "EntityType", "EntityArn"],
                "Associate security profiles with an Entity in an Amazon Connect instance.",
            ),
        ),
        (
            "AssociateTrafficDistributionGroupUser",
            deferred_missing_binding(
                &["TrafficDistributionGroupId", "UserId", "InstanceId"],
                "Associates an agent with a traffic distribution group. This API can be called only in the Region where the traffic distribution group is created.",
            ),
        ),
        (
            "AssociateUserProficiencies",
            deferred_missing_binding(
                &["InstanceId", "UserId", "UserProficiencies"],
                "Associates a set of proficiencies with a user.",
            ),
        ),
        (
            "AssociateWorkspace",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId", "ResourceArns"],
                "Associates a workspace with one or more users or routing profiles, allowing them to access the workspace's configured views and pages.",
            ),
        ),
        (
            "BatchAssociateAnalyticsDataSet",
            deferred_missing_binding(
                &["InstanceId", "DataSetIds"],
                "Associates a list of analytics datasets for a given Connect Customer instance to a target account. You can associate multiple datasets in a single call.",
            ),
        ),
        (
            "BatchCreateDataTableValue",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "Values"],
                "Creates values for attributes in a data table. The value may be a default or it may be associated with a primary value. The value must pass all customer defined validation as well as the default validation for the value type. The…",
            ),
        ),
        (
            "BatchDeleteDataTableValue",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "Values"],
                "Deletes multiple values from a data table. API users may delete values at any time. When deletion is requested from the admin website, a warning is shown alerting the user of the most recent time the attribute and its values were…",
            ),
        ),
        (
            "BatchDescribeDataTableValue",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "Values"],
                "Retrieves multiple values from a data table without evaluating expressions. Returns the raw stored values along with metadata such as lock versions and modification timestamps. \"Describe\" is a deprecated term but is allowed to…",
            ),
        ),
        (
            "BatchDisassociateAnalyticsDataSet",
            deferred_missing_binding(
                &["InstanceId", "DataSetIds"],
                "Removes a list of analytics datasets associated with a given Connect Customer instance. You can disassociate multiple datasets in a single call.",
            ),
        ),
        (
            "BatchGetAttachedFileMetadata",
            deferred_missing_binding(
                &["FileIds", "InstanceId", "AssociatedResourceArn"],
                "Allows you to retrieve metadata about multiple attached files on an associated resource. Each attached file provided in the input list must be associated with the input AssociatedResourceArn.",
            ),
        ),
        (
            "BatchGetFlowAssociation",
            deferred_missing_binding(
                &["InstanceId", "ResourceIds"],
                "Retrieve the flow associations for the given resources.",
            ),
        ),
        (
            "BatchPutContact",
            deferred_missing_binding(
                &["InstanceId", "ContactDataRequestList"],
                "Only the Connect Customer outbound campaigns service principal is allowed to assume a role in your account and call this API. Allows you to create a batch of contacts in Connect Customer. The outbound campaigns capability ingests…",
            ),
        ),
        (
            "BatchUpdateDataTableValue",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "Values"],
                "Updates multiple data table values using all properties from BatchCreateDataTableValue. System managed values are not modifiable by customers. The operation requires proper lock versions to prevent concurrent modification…",
            ),
        ),
        (
            "ClaimPhoneNumber",
            deferred_missing_binding(
                &["PhoneNumber"],
                "Claims an available phone number to your Connect Customer instance or traffic distribution group. You can call this API only in the same Amazon Web Services Region where the Connect Customer instance or traffic distribution group…",
            ),
        ),
        (
            "CompleteAttachedFileUpload",
            deferred_missing_binding(
                &["InstanceId", "FileId", "AssociatedResourceArn"],
                "Allows you to confirm that the attached file has been uploaded using the pre-signed URL provided in the StartAttachedFileUpload API.",
            ),
        ),
        (
            "CreateAgentStatus",
            deferred_missing_binding(
                &["InstanceId", "Name", "State"],
                "Creates an agent status for the specified Connect Customer instance.",
            ),
        ),
        (
            "CreateAttachedFile",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "FileUseCaseType",
                    "FileSourceUri",
                    "AssociatedResourceArn",
                ],
                "Creates an attached file for a completed voice contact by copying a recording from a source S3 URI into Connect Customer managed storage. Use this API to attach voice recordings to contacts for downstream processing such as…",
            ),
        ),
        (
            "CreateAuthCode",
            deferred_missing_binding(
                &["InstanceId", "Scope", "SessionInactivityDurationMinutes"],
                "Creates an authorization code for the specified Connect Customer instance. The authorization code can be used to establish a session with scoped permissions defined by the specified scope parameters.",
            ),
        ),
        (
            "CreateContact",
            deferred_missing_binding(
                &["InstanceId", "Channel", "InitiationMethod"],
                "Only the VOICE, EMAIL, and TASK channels are supported. For VOICE: The supported initiation method is TRANSFER . The contacts created with this initiation method have a subtype connect:ExternalAudio . For EMAIL: The supported…",
            ),
        ),
        (
            "CreateContactFlow",
            deferred_missing_binding(
                &["InstanceId", "Name", "Type", "Content"],
                "Creates a flow for the specified Connect Customer instance. You can also create and update flows using the Connect Customer Flow language .",
            ),
        ),
        (
            "CreateContactFlowAlias",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "ContactFlowId",
                    "ContactFlowVersion",
                    "AliasName",
                ],
                "Creates a named alias that points to a specific version of a flow.",
            ),
        ),
        (
            "CreateContactFlowModule",
            deferred_missing_binding(
                &["InstanceId", "Name", "Content"],
                "Creates a flow module for the specified Connect Customer instance.",
            ),
        ),
        (
            "CreateContactFlowModuleAlias",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "ContactFlowModuleId",
                    "ContactFlowModuleVersion",
                    "AliasName",
                ],
                "Creates a named alias that points to a specific version of a contact flow module.",
            ),
        ),
        (
            "CreateContactFlowModuleVersion",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Creates an immutable snapshot of a contact flow module, preserving its content and settings at a specific point in time for version control and rollback capabilities.",
            ),
        ),
        (
            "CreateContactFlowVersion",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId"],
                "Publishes a new version of the flow provided. Versions are immutable and monotonically increasing. If the FlowContentSha256 provided is different from the FlowContentSha256 of the $LATEST published flow content, then an error is…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateDataTable",
            deferred_missing_binding(
                &["InstanceId", "Name", "TimeZone", "ValueLockLevel", "Status"],
                "Creates a new data table with the specified properties. Supports the creation of all table properties except for attributes and values. A table with no attributes and values is a valid state for a table. The number of tables per…",
            ),
        ),
        (
            "CreateDataTableAttribute",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "Name", "ValueType"],
                "Adds an attribute to an existing data table. Creating a new primary attribute uses the empty value for the specified value type for all existing records. This should not affect uniqueness of published data tables since the…",
            ),
        ),
        (
            "CreateEmailAddress",
            deferred_missing_binding(
                &["InstanceId", "EmailAddress"],
                "Create new email address in the specified Connect Customer instance. For more information about email addresses, see Create email addresses in the Connect Customer Administrator Guide.",
            ),
        ),
        (
            "CreateEvaluationForm",
            deferred_missing_binding(
                &["InstanceId", "Title", "Items"],
                "Creates an evaluation form in the specified Connect Customer instance. The form can be used to define questions related to agent performance, and create sections to organize such questions. Question and section identifiers cannot…",
            ),
        ),
        (
            "CreateExtractionDefinition",
            deferred_missing_binding(
                &["InstanceId", "Name", "ExtractionConfiguration"],
                "Creates an extraction definition in the specified Connect Customer instance. An extraction definition specifies how structured data is extracted from customer interactions using generative AI, including the prompt hint that…",
            ),
        ),
        (
            "CreateHoursOfOperation",
            deferred_missing_binding(
                &["InstanceId", "Name", "TimeZone", "Config"],
                "Creates hours of operation.",
            ),
        ),
        (
            "CreateHoursOfOperationOverride",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "HoursOfOperationId",
                    "Name",
                    "Config",
                    "EffectiveFrom",
                    "EffectiveTill",
                ],
                "Creates an hours of operation override in an Connect Customer hours of operation resource.",
            ),
        ),
        (
            "CreateInstance",
            deferred_missing_binding(
                &[
                    "IdentityManagementType",
                    "InboundCallsEnabled",
                    "OutboundCallsEnabled",
                ],
                "This API is in preview release for Connect Customer and is subject to change. Initiates an Connect Customer instance with all the supported channels enabled. It does not attach any storage, such as Amazon Simple Storage Service…",
            ),
        ),
        (
            "CreateIntegrationAssociation",
            deferred_missing_binding(
                &["InstanceId", "IntegrationType", "IntegrationArn"],
                "Creates an Amazon Web Services resource association with an Connect Customer instance.",
            ),
        ),
        (
            "CreateMetric",
            deferred_missing_binding(
                &["InstanceId", "Name", "MetricCalculation", "Unit"],
                "Creates a new metric definition for the specified Connect Customer instance. You can create custom metrics that use formulas referencing existing Amazon Web Services-managed metrics, optionally with filters applied.",
            ),
        ),
        (
            "CreateNotification",
            deferred_missing_binding(
                &["InstanceId", "Recipients", "Content"],
                "Creates a new notification to be delivered to specified recipients. Notifications can include localized content with links, and an optional expiration time. Recipients can be specified as individual user ARNs or instance ARNs to…",
            ),
        ),
        (
            "CreateParticipant",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "ParticipantDetails"],
                "Adds a new participant into an on-going chat contact or webRTC call. For more information, see Customize chat flow experiences by integrating custom participants or Enable multi-user web, in-app, and video calling .",
            ),
        ),
        (
            "CreatePersistentContactAssociation",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "InitialContactId",
                    "RehydrationType",
                    "SourceContactId",
                ],
                "Enables rehydration of chats for the lifespan of a contact. For more information about chat rehydration, see Enable persistent chat in the Connect Customer Administrator Guide .",
            ),
        ),
        (
            "CreatePredefinedAttribute",
            deferred_missing_binding(
                &["InstanceId", "Name"],
                "Creates a new predefined attribute for the specified Connect Customer instance. A predefined attribute is made up of a name and a value. For the predefined attributes per instance quota, see Connect Customer quotas . Use cases…",
            ),
        ),
        (
            "CreatePrompt",
            deferred_missing_binding(
                &["InstanceId", "Name", "S3Uri"],
                "Creates a prompt. For more information about prompts, such as supported file types and maximum length, see Create prompts in the Connect Customer Administrator Guide .",
            ),
        ),
        (
            "CreatePushNotificationRegistration",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "PinpointAppArn",
                    "DeviceToken",
                    "DeviceType",
                    "ContactConfiguration",
                ],
                "Creates registration for a device token and a chat contact to receive real-time push notifications. For more information about push notifications, see Set up push notifications in Connect Customer for mobile chat in the Connect…",
            ),
        ),
        (
            "CreateQueue",
            deferred_missing_binding(
                &["InstanceId", "Name", "HoursOfOperationId"],
                "Creates a new queue for the specified Connect Customer instance. If the phone number is claimed to a traffic distribution group that was created in the same Region as the Connect Customer instance where you are calling this API,…",
            ),
        ),
        (
            "CreateQuickConnect",
            deferred_missing_binding(
                &["InstanceId", "Name", "QuickConnectConfig"],
                "Creates a quick connect for the specified Connect Customer instance.",
            ),
        ),
        (
            "CreateRoutingProfile",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "Name",
                    "Description",
                    "DefaultOutboundQueueId",
                    "MediaConcurrencies",
                ],
                "Creates a new routing profile.",
            ),
        ),
        (
            "CreateRule",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "Name",
                    "TriggerEventSource",
                    "Function",
                    "Actions",
                    "PublishStatus",
                ],
                "Creates a rule for the specified Connect Customer instance. Use the Rules Function language to code conditions for the rule.",
            ),
        ),
        (
            "CreateSecurityProfile",
            deferred_missing_binding(
                &["SecurityProfileName", "InstanceId"],
                "Creates a security profile. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and user interface name of the security profile permissions,…",
            ),
        ),
        (
            "CreateTaskTemplate",
            deferred_missing_binding(
                &["InstanceId", "Name", "Fields"],
                "Creates a new task template in the specified Connect Customer instance.",
            ),
        ),
        (
            "CreateTestCase",
            deferred_missing_binding(
                &["InstanceId", "Name", "Content"],
                "Creates a test case with its content and metadata for the specified Amazon Connect instance.",
            ),
        ),
        (
            "CreateTrafficDistributionGroup",
            deferred_missing_binding(
                &["Name", "InstanceId"],
                "Creates a traffic distribution group given an Connect Customer instance that has been replicated. The SignInConfig distribution is available only on a default TrafficDistributionGroup (see the IsDefault parameter in the…",
            ),
        ),
        (
            "CreateUseCase",
            deferred_missing_binding(
                &["InstanceId", "IntegrationAssociationId", "UseCaseType"],
                "Creates a use case for an integration association.",
            ),
        ),
        (
            "CreateUser",
            deferred_missing_binding(
                &[
                    "Username",
                    "SecurityProfileIds",
                    "RoutingProfileId",
                    "InstanceId",
                ],
                "Creates a user account for the specified Connect Customer instance. Certain UserIdentityInfo parameters are required in some situations. For example, Email , FirstName and LastName are required if you are using Connect Customer…",
            ),
        ),
        (
            "CreateUserHierarchyGroup",
            deferred_missing_binding(
                &["Name", "InstanceId"],
                "Creates a new user hierarchy group.",
            ),
        ),
        (
            "CreateView",
            deferred_missing_binding(
                &["InstanceId", "Status", "Content", "Name"],
                "Creates a new view with the possible status of SAVED or PUBLISHED . The views will have a unique name for each connect instance. It performs basic content validation if the status is SAVED or full content validation if the status…",
            ),
        ),
        (
            "CreateViewVersion",
            deferred_missing_binding(
                &["InstanceId", "ViewId"],
                "Publishes a new version of the view identifier. Versions are immutable and monotonically increasing. It returns the highest version if there is no change in content compared to that version. An error is displayed if the supplied…",
            ),
        ),
        (
            "CreateVocabulary",
            deferred_missing_binding(
                &["InstanceId", "VocabularyName", "LanguageCode", "Content"],
                "Creates a custom vocabulary associated with your Connect Customer instance. You can set a custom vocabulary to be your default vocabulary for a given language. Contact Lens for Connect Customer uses the default vocabulary in…",
            ),
        ),
        (
            "CreateWorkspace",
            deferred_missing_binding(
                &["InstanceId", "Name"],
                "Creates a workspace that defines the user experience by mapping views to pages. Workspaces can be assigned to users or routing profiles.",
            ),
        ),
        (
            "CreateWorkspacePage",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId", "ResourceArn", "Page"],
                "Associates a view with a page in a workspace, defining what users see when they navigate to that page.",
            ),
        ),
        (
            "DeactivateEvaluationForm",
            deferred_missing_binding(
                &["InstanceId", "EvaluationFormId", "EvaluationFormVersion"],
                "Deactivates an evaluation form in the specified Connect Customer instance. After a form is deactivated, it is no longer available for users to start new evaluations based on the form.",
            ),
        ),
        (
            "DeleteAttachedFile",
            deferred_missing_binding(
                &["InstanceId", "FileId", "AssociatedResourceArn"],
                "Deletes an attached file along with the underlying S3 Object. The attached file is permanently deleted if S3 bucket versioning is not enabled.",
            ),
        ),
        (
            "DeleteContactData",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "ContactFields"],
                "Deletes the specified fields containing personally identifiable information (PII) from a contact in the specified Connect Customer instance. We redact PII (such as customer endpoints, additional email recipients, and the email…",
            ),
        ),
        (
            "DeleteContactEvaluation",
            deferred_missing_binding(
                &["InstanceId", "EvaluationId"],
                "Deletes a contact evaluation in the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteContactFlow",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId"],
                "Deletes a flow for the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteContactFlowAlias",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId", "AliasId"],
                "Deletes an alias from a flow without deleting the version that the alias points to.",
            ),
        ),
        (
            "DeleteContactFlowModule",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Deletes the specified flow module.",
            ),
        ),
        (
            "DeleteContactFlowModuleAlias",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId", "AliasId"],
                "Removes an alias reference, breaking the named connection to the underlying module version without affecting the version itself.",
            ),
        ),
        (
            "DeleteContactFlowModuleVersion",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "ContactFlowModuleId",
                    "ContactFlowModuleVersion",
                ],
                "Removes a specific version of a contact flow module.",
            ),
        ),
        (
            "DeleteContactFlowVersion",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId", "ContactFlowVersion"],
                "Deletes the particular version specified in flow version identifier.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteDataTable",
            deferred_missing_binding(
                &["InstanceId", "DataTableId"],
                "Deletes a data table and all associated attributes, versions, audits, and values. Does not update any references to the data table, even from other data tables. This includes dynamic values and conditional validations. System…",
            ),
        ),
        (
            "DeleteDataTableAttribute",
            deferred_missing_binding(
                &["InstanceId", "DataTableId", "AttributeName"],
                "Deletes an attribute and all its values from a data table.",
            ),
        ),
        (
            "DeleteEmailAddress",
            deferred_missing_binding(
                &["InstanceId", "EmailAddressId"],
                "Deletes email address from the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteEvaluationForm",
            deferred_missing_binding(
                &["InstanceId", "EvaluationFormId"],
                "Deletes an evaluation form in the specified Connect Customer instance. If the version property is provided, only the specified version of the evaluation form is deleted. If no version is provided, then the full form (all…",
            ),
        ),
        (
            "DeleteExtractionDefinition",
            deferred_missing_binding(
                &["InstanceId", "ExtractionDefinitionId"],
                "Deletes an extraction definition from the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteHoursOfOperation",
            deferred_missing_binding(
                &["InstanceId", "HoursOfOperationId"],
                "Deletes an hours of operation.",
            ),
        ),
        (
            "DeleteHoursOfOperationOverride",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "HoursOfOperationId",
                    "HoursOfOperationOverrideId",
                ],
                "Deletes an hours of operation override in an Connect Customer hours of operation resource.",
            ),
        ),
        (
            "DeleteInstance",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Deletes the Connect Customer instance. For more information, see Delete your Connect Customer instance in the Connect Customer Administrator Guide .…",
            ),
        ),
        (
            "DeleteIntegrationAssociation",
            deferred_missing_binding(
                &["InstanceId", "IntegrationAssociationId"],
                "Deletes an Amazon Web Services resource association from an Connect Customer instance. The association must not have any use cases associated with it.",
            ),
        ),
        (
            "DeleteMetric",
            deferred_missing_binding(
                &["InstanceId", "MetricId"],
                "Deletes an existing metric from the specified Connect Customer instance. This operation fails with ResourceConflictException if the metric is currently in use in a dashboard.",
            ),
        ),
        (
            "DeleteNotification",
            deferred_missing_binding(
                &["InstanceId", "NotificationId"],
                "Deletes a notification. Once deleted, the notification is no longer visible to all users and cannot be managed through the Admin Website or APIs.",
            ),
        ),
        (
            "DeletePredefinedAttribute",
            deferred_missing_binding(
                &["InstanceId", "Name"],
                "Deletes a predefined attribute from the specified Connect Customer instance.",
            ),
        ),
        (
            "DeletePrompt",
            deferred_missing_binding(&["InstanceId", "PromptId"], "Deletes a prompt."),
        ),
        (
            "DeletePushNotificationRegistration",
            deferred_missing_binding(
                &["InstanceId", "RegistrationId", "ContactId"],
                "Deletes registration for a device token and a chat contact.",
            ),
        ),
        (
            "DeleteQueue",
            deferred_missing_binding(&["InstanceId", "QueueId"], "Deletes a queue."),
        ),
        (
            "DeleteQuickConnect",
            deferred_missing_binding(
                &["InstanceId", "QuickConnectId"],
                "Deletes a quick connect. After calling DeleteUser , it's important to call DeleteQuickConnect to delete any records related to the deleted users. This will help you: Avoid dangling resources that impact your service quotas.…",
            ),
        ),
        (
            "DeleteRoutingProfile",
            deferred_missing_binding(
                &["InstanceId", "RoutingProfileId"],
                "Deletes a routing profile.",
            ),
        ),
        (
            "DeleteRule",
            deferred_missing_binding(
                &["InstanceId", "RuleId"],
                "Deletes a rule for the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteSecurityProfile",
            deferred_missing_binding(
                &["InstanceId", "SecurityProfileId"],
                "Deletes a security profile.",
            ),
        ),
        (
            "DeleteSession",
            deferred_missing_binding(
                &["InstanceId", "SessionId"],
                "Deletes a session for the specified Connect Customer instance.",
            ),
        ),
        (
            "DeleteTaskTemplate",
            deferred_missing_binding(
                &["InstanceId", "TaskTemplateId"],
                "Deletes the task template.",
            ),
        ),
        (
            "DeleteTestCase",
            deferred_missing_binding(
                &["InstanceId", "TestCaseId"],
                "Deletes the test case that has already been created for the specified Amazon Connect instance.",
            ),
        ),
        (
            "DeleteTrafficDistributionGroup",
            deferred_missing_binding(
                &["TrafficDistributionGroupId"],
                "Deletes a traffic distribution group. This API can be called only in the Region where the traffic distribution group is created. For more information about deleting traffic distribution groups, see Delete traffic distribution…",
            ),
        ),
        (
            "DeleteUseCase",
            deferred_missing_binding(
                &["InstanceId", "IntegrationAssociationId", "UseCaseId"],
                "Deletes a use case from an integration association.",
            ),
        ),
        (
            "DeleteUser",
            deferred_missing_binding(
                &["InstanceId", "UserId"],
                "Deletes a user account from the specified Connect Customer instance. For information about what happens to a user's data when their account is deleted, see Delete Users from Your Connect Customer Instance in the Connect Customer…",
            ),
        ),
        (
            "DeleteUserHierarchyGroup",
            deferred_missing_binding(
                &["HierarchyGroupId", "InstanceId"],
                "Deletes an existing user hierarchy group. It must not be associated with any agents or have any active child groups.",
            ),
        ),
        (
            "DeleteView",
            deferred_missing_binding(
                &["InstanceId", "ViewId"],
                "Deletes the view entirely. It deletes the view and all associated qualifiers (versions and aliases).",
            ),
        ),
        (
            "DeleteViewVersion",
            deferred_missing_binding(
                &["InstanceId", "ViewId", "ViewVersion"],
                "Deletes the particular version specified in ViewVersion identifier.",
            ),
        ),
        (
            "DeleteVocabulary",
            deferred_missing_binding(
                &["InstanceId", "VocabularyId"],
                "Deletes the vocabulary that has the given identifier.",
            ),
        ),
        (
            "DeleteWorkspace",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId"],
                "Deletes a workspace and removes all associated view and resource assignments.",
            ),
        ),
        (
            "DeleteWorkspaceMedia",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId", "MediaType"],
                "Deletes a media asset (such as a logo) from a workspace.",
            ),
        ),
        (
            "DeleteWorkspacePage",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId", "Page"],
                "Removes the association between a view and a page in a workspace. The page will display the default view after deletion.",
            ),
        ),
        (
            "DescribeAgentStatus",
            deferred_missing_binding(
                &["InstanceId", "AgentStatusId"],
                "Describes an agent status.",
            ),
        ),
        (
            "DescribeAttachedFilesConfiguration",
            deferred_missing_binding(
                &["InstanceId", "AttachmentScope"],
                "Describes the attached files configuration for the specified Connect Customer instance and attachment scope. If a custom configuration exists for the specified attachment scope, the custom configuration is returned. If no custom…",
            ),
        ),
        (
            "DescribeAuthenticationProfile",
            deferred_missing_binding(
                &["AuthenticationProfileId", "InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. To request access to this API, contact Amazon Web Services Support. Describes the target authentication profile.",
            ),
        ),
        (
            "DescribeContact",
            deferred_missing_binding(
                &["InstanceId", "ContactId"],
                "This API is in preview release for Connect Customer and is subject to change. Describes the specified contact. Use cases Following are common uses cases for this API: Retrieve contact information such as the caller's phone number…",
            ),
        ),
        (
            "DescribeContactEvaluation",
            deferred_missing_binding(
                &["InstanceId", "EvaluationId"],
                "Describes a contact evaluation in the specified Connect Customer instance.",
            ),
        ),
        (
            "DescribeContactFlow",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId"],
                "Describes the specified flow. You can also create and update flows using the Connect Customer Flow language . Use the $SAVED alias in the request to describe the SAVED content of a Flow. For example,…",
            ),
        ),
        (
            "DescribeContactFlowAlias",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId", "AliasId"],
                "Returns information about a specific flow alias, including the version that it points to.",
            ),
        ),
        (
            "DescribeContactFlowModule",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Describes the specified flow module. Use the $SAVED alias in the request to describe the SAVED content of a Flow. For example, arn:aws:.../contact-flow/{id}:$SAVED . After a flow is published, $SAVED needs to be supplied to view…",
            ),
        ),
        (
            "DescribeContactFlowModuleAlias",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId", "AliasId"],
                "Retrieves detailed information about a specific alias, including which version it currently points to and its metadata.",
            ),
        ),
        (
            "DescribeDataTable",
            deferred_missing_binding(
                &["InstanceId", "DataTableId"],
                "Returns all properties for a data table except for attributes and values. All properties from CreateDataTable are returned as well as properties for region replication, versioning, and system tables. \"Describe\" is a deprecated…",
            ),
        ),
    ])
}
