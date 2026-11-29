use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListContactFlowModuleAliases",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Lists all aliases associated with a contact flow module, showing their current version mappings and metadata.",
            ),
        ),
        (
            "ListContactFlowModuleVersions",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Retrieves a paginated list of all versions for a specific contact flow module.",
            ),
        ),
        (
            "ListContactFlowModules",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "ContactFlowModulesSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListContactFlowVersions",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId"],
                "Returns all the available versions for the specified Connect Customer instance and flow identifier.",
            ),
        ),
        (
            "ListContactFlows",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "ContactFlowSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListContactReferences",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "ReferenceTypes"],
                "This API is in preview release for Connect Customer and is subject to change. For the specified referenceTypes , returns a list of references associated with the contact. References are links to documents that are related to a…",
            ),
        ),
        (
            "ListDataTableAttributes",
            deferred_missing_binding(
                &["InstanceId", "DataTableId"],
                "Returns all attributes for a specified data table. A maximum of 100 attributes per data table is allowed. Customers can request an increase by using Amazon Web Services Service Quotas. The response can be filtered by specific…",
            ),
        ),
        ("ListDataTablePrimaryValues", denied(DenyReason::Content)),
        ("ListDataTableValues", denied(DenyReason::Content)),
        (
            "ListDataTables",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists all data tables for the specified Amazon Connect instance. Returns summary information for each table including basic metadata and modification details.",
            ),
        ),
        (
            "ListDefaultVocabularies",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists the default vocabularies for the specified Connect Customer instance.",
            ),
        ),
        (
            "ListEntitySecurityProfiles",
            deferred_missing_binding(
                &["InstanceId", "EntityType", "EntityArn"],
                "Lists all security profiles attached to a Q in Connect AIAgent Entity in an Amazon Connect instance.",
            ),
        ),
        (
            "ListEvaluationFormAIVersions",
            deferred_missing_binding(
                &["InstanceId", "ContactInteractionType"],
                "Lists the available AI versions for evaluation forms in the specified Connect Customer instance.",
            ),
        ),
        (
            "ListEvaluationFormVersions",
            deferred_missing_binding(
                &["InstanceId", "EvaluationFormId"],
                "Lists versions of an evaluation form in the specified Connect Customer instance.",
            ),
        ),
        (
            "ListEvaluationForms",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists evaluation forms in the specified Connect Customer instance.",
            ),
        ),
        (
            "ListExtractionDefinitions",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists extraction definitions in the specified Connect Customer instance.",
            ),
        ),
        (
            "ListFlowAssociations",
            deferred_missing_binding(
                &["InstanceId"],
                "List the flow association based on the filters.",
            ),
        ),
        (
            "ListHoursOfOperationOverrides",
            deferred_missing_binding(
                &["InstanceId", "HoursOfOperationId"],
                "List the hours of operation overrides.",
            ),
        ),
        (
            "ListHoursOfOperations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "HoursOfOperationSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListInstanceAttributes",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Returns a paginated list of all attribute types for the given instance.",
            ),
        ),
        (
            "ListInstanceStorageConfigs",
            deferred_missing_binding(
                &["InstanceId", "ResourceType"],
                "This API is in preview release for Connect Customer and is subject to change. Returns a paginated list of storage configs for the identified instance and resource type.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListInstances",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "InstanceSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListIntegrationAssociations",
            deferred_missing_binding(
                &["InstanceId"],
                "Provides summary information about the Amazon Web Services resource associations for the specified Connect Customer instance.",
            ),
        ),
        (
            "ListLambdaFunctions",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Returns a paginated list of all Lambda functions that display in the dropdown options in the relevant flow blocks.",
            ),
        ),
        (
            "ListLexBots",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Returns a paginated list of all the Amazon Lex V1 bots currently associated with the instance. To return both Amazon Lex V1 and V2 bots, use the…",
            ),
        ),
        (
            "ListMetrics",
            deferred_missing_binding(
                &["InstanceId"],
                "Retrieves a paginated list of metric summaries for the specified Connect Customer instance. Use pagination to ensure that the operation returns quickly and successfully.",
            ),
        ),
        (
            "ListNotifications",
            deferred_missing_binding(
                &["InstanceId"],
                "Retrieves a paginated list of all notifications in the Amazon Connect instance.",
            ),
        ),
        (
            "ListPhoneNumbers",
            deferred_missing_binding(
                &["InstanceId"],
                "Provides information about the phone numbers for the specified Connect Customer instance. For more information about phone numbers, see Set Up Phone Numbers for Your Contact Center in the Connect Customer Administrator Guide . We…",
            ),
        ),
        (
            "ListPhoneNumbersV2",
            OperationOverlay {
                queryable: vec![path("PhoneNumberArn")?],
                exclude_response_members: vec![path("ListPhoneNumbersSummaryList.PhoneNumber")?],
                ..read(
                    "ListPhoneNumbersSummaryList",
                    Identity::Arn(path("PhoneNumberArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPredefinedAttributes",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists predefined attributes for the specified Connect Customer instance. A predefined attribute is made up of a name and a value. You can use predefined attributes for: Routing proficiency (for example, agent certification) that…",
            ),
        ),
        (
            "ListPrompts",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "PromptSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListQueueEmailAddresses",
            deferred_missing_binding(
                &["InstanceId", "QueueId"],
                "Lists all email addresses that are currently associated with a specific queue, providing details about which \"From\" email addresses agents can select when handling email contacts. This helps administrators manage agent email…",
            ),
        ),
        (
            "ListQueueQuickConnects",
            deferred_missing_binding(
                &["InstanceId", "QueueId"],
                "Lists the quick connects associated with a queue.",
            ),
        ),
        (
            "ListQueues",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "QueueSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListQuickConnects",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "QuickConnectSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRealtimeContactAnalysisSegmentsV2",
            denied(DenyReason::Content),
        ),
        (
            "ListReplicationFindings",
            deferred_missing_binding(
                &["InstanceId", "ResourceType"],
                "Lists replication findings for resources of a specified resource type in a specified Connect Customer instance. A replication finding describes a single resource whose replication to one or more Regions is incomplete or has…",
            ),
        ),
        (
            "ListRoutingProfileManualAssignmentQueues",
            deferred_missing_binding(
                &["InstanceId", "RoutingProfileId"],
                "Lists the manual assignment queues associated with a routing profile. Use cases Following are common uses cases for this API: This API returns list of queues where contacts can be manually assigned or picked by an agent who has…",
            ),
        ),
        (
            "ListRoutingProfileQueues",
            deferred_missing_binding(
                &["InstanceId", "RoutingProfileId"],
                "Lists the queues associated with a routing profile.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListRoutingProfiles",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "RoutingProfileSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRules",
            deferred_missing_binding(
                &["InstanceId"],
                "List all rules for the specified Connect Customer instance.",
            ),
        ),
        (
            "ListSecurityKeys",
            deferred_missing_binding(
                &["InstanceId"],
                "This API is in preview release for Connect Customer and is subject to change. Returns a paginated list of all security keys associated with the instance.",
            ),
        ),
        (
            "ListSecurityProfileAIAgents",
            deferred_missing_binding(
                &["SecurityProfileId", "InstanceId"],
                "Returns a list of the allowed AI agents in a specific security profile.",
            ),
        ),
        (
            "ListSecurityProfileApplications",
            deferred_missing_binding(
                &["SecurityProfileId", "InstanceId"],
                "Returns a list of third-party applications or MCP Servers in a specific security profile.",
            ),
        ),
        (
            "ListSecurityProfileFlowModules",
            deferred_missing_binding(
                &["SecurityProfileId", "InstanceId"],
                "A list of Flow Modules an AI Agent can invoke as a tool",
            ),
        ),
        (
            "ListSecurityProfilePermissions",
            deferred_missing_binding(
                &["SecurityProfileId", "InstanceId"],
                "Lists the permissions granted to a security profile. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and user interface name of the…",
            ),
        ),
        (
            "ListSecurityProfiles",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "SecurityProfileSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags for the specified resource. For sample policies that use tags, see Connect Customer Identity-Based Policy Examples in the Connect Customer Administrator Guide .",
            ),
        ),
        (
            "ListTaskTemplates",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists task templates for the specified Connect Customer instance.",
            ),
        ),
        (
            "ListTestCaseExecutionRecords",
            deferred_missing_binding(
                &["InstanceId", "TestCaseId", "TestCaseExecutionId"],
                "Lists detailed steps of test case execution that includes all observations along with actions taken and data associated in the specified Amazon Connect instance.",
            ),
        ),
        (
            "ListTestCaseExecutions",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists all test case executions and allows filtering by test case id, test case name, start time, end time or status of the execution for the specified Amazon Connect instance.",
            ),
        ),
        (
            "ListTestCases",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists the test cases present in the specific Amazon Connect instance.",
            ),
        ),
        (
            "ListTrafficDistributionGroupUsers",
            deferred_missing_binding(
                &["TrafficDistributionGroupId"],
                "Lists traffic distribution group users.",
            ),
        ),
        (
            "ListTrafficDistributionGroups",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "TrafficDistributionGroupSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListUseCases",
            deferred_missing_binding(
                &["InstanceId", "IntegrationAssociationId"],
                "Lists the use cases for the integration association.",
            ),
        ),
        (
            "ListUserHierarchyGroups",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "UserHierarchyGroupSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListUserNotifications",
            deferred_missing_binding(
                &["InstanceId", "UserId"],
                "Retrieves a paginated list of notifications for a specific user, including the notification status for that user.",
            ),
        ),
        (
            "ListUserProficiencies",
            deferred_missing_binding(
                &["InstanceId", "UserId"],
                "Lists proficiencies associated with a user.",
            ),
        ),
        (
            "ListUsers",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "UserSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListViewVersions",
            deferred_missing_binding(
                &["InstanceId", "ViewId"],
                "Returns all the available versions for the specified Connect Customer instance and view identifier. Results will be sorted from highest to lowest.",
            ),
        ),
        (
            "ListViews",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("InstanceId")?,
                    Binding::From {
                        operation: name("ListInstances")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(
                    path("Type")?,
                    FixedValue::String("CUSTOMER_MANAGED".to_owned()),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "ViewsSummaryList",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListWorkspaceMedia",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId"],
                "Lists media assets (such as logos) associated with a workspace.",
            ),
        ),
        (
            "ListWorkspacePages",
            deferred_missing_binding(
                &["InstanceId", "WorkspaceId"],
                "Lists the page configurations in a workspace, including the views assigned to each page.",
            ),
        ),
        (
            "ListWorkspaces",
            deferred_missing_binding(
                &["InstanceId"],
                "Lists the workspaces in an Amazon Connect instance.",
            ),
        ),
        (
            "MonitorContact",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "UserId"],
                "Initiates silent monitoring of a contact. The Contact Control Panel (CCP) of the user specified by userId will be set to silent monitoring mode on the contact.",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "PauseContact",
            deferred_missing_binding(
                &["ContactId", "InstanceId"],
                "Pauses an ongoing task or email contact.",
            ),
        ),
        (
            "PutUserStatus",
            deferred_missing_binding(
                &["UserId", "InstanceId", "AgentStatusId"],
                "Changes the current status of a user or agent in Connect Customer. If the agent is currently handling a contact, this sets the agent's next status. For more information, see Agent status and Set your next status in the Connect…",
            ),
        ),
        (
            "ReleasePhoneNumber",
            deferred_missing_binding(
                &["PhoneNumberId"],
                "Releases a phone number previously claimed to an Connect Customer instance or traffic distribution group. You can call this API only in the Amazon Web Services Region where the number was claimed. To release phone numbers from a…",
            ),
        ),
        (
            "ReplicateInstance",
            deferred_missing_binding(
                &["InstanceId", "ReplicaRegion"],
                "Replicates an Connect Customer instance in the specified Amazon Web Services Region and copies configuration information for Connect Customer resources across Amazon Web Services Regions. For more information about replicating an…",
            ),
        ),
        (
            "ResumeContact",
            deferred_missing_binding(
                &["ContactId", "InstanceId"],
                "Resumes a task or email contact in a paused state.",
            ),
        ),
        (
            "ResumeContactRecording",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "InitialContactId"],
                "When a contact is being recorded, and the recording has been suspended using SuspendContactRecording, this API resumes recording whatever recording is selected in the flow configuration: call, screen, or both. If only call…",
            ),
        ),
        (
            "SearchAgentStatuses",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches AgentStatuses in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchAvailablePhoneNumbers",
            deferred_missing_binding(
                &["PhoneNumberCountryCode", "PhoneNumberType"],
                "Searches for available phone numbers that you can claim to your Connect Customer instance or traffic distribution group. If the provided TargetArn is a traffic distribution group, you can call this API in both Amazon Web Services…",
            ),
        ),
        (
            "SearchContactEvaluations",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches contact evaluations in an Connect Customer instance, with optional filtering. Use cases Following are common uses cases for this API: Find contact evaluations by using specific search criteria. Find contact evaluations…",
            ),
        ),
        (
            "SearchContactFlowModules",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches the flow modules in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchContactFlows",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches the flows in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchContacts",
            deferred_missing_binding(
                &["InstanceId", "TimeRange"],
                "Searches contacts in an Connect Customer instance.",
            ),
        ),
        (
            "SearchDataTables",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for data tables based on the table's ID, name, and description. In the future, this operation can support searching on attribute names and possibly primary values. Follows other search operations closely and supports…",
            ),
        ),
        (
            "SearchEmailAddresses",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches email address in an instance, with optional filtering.",
            ),
        ),
        (
            "SearchEvaluationForms",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches evaluation forms in an Connect Customer instance, with optional filtering. Use cases Following are common uses cases for this API: List all evaluation forms in an instance. Find all evaluation forms that meet specific…",
            ),
        ),
        (
            "SearchHoursOfOperationOverrides",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches the hours of operation overrides.",
            ),
        ),
        (
            "SearchHoursOfOperations",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches the hours of operation in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchMetrics",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for metrics in the specified Connect Customer instance using search criteria and optional tag-based filters. Use pagination to ensure that the operation returns quickly and successfully.",
            ),
        ),
        (
            "SearchNotifications",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for notifications based on specified criteria and filters. Returns a paginated list of notifications matching the search parameters, ordered by descending creation time. Supports filtering by content and tags.",
            ),
        ),
        (
            "SearchPredefinedAttributes",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches predefined attributes that meet certain criteria. A predefined attribute is made up of a name and a value. You can use predefined attributes for: Routing proficiency (for example, agent certification) that has predefined…",
            ),
        ),
        (
            "SearchPrompts",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches prompts in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchQueues",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches queues in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchQuickConnects",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches quick connects in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchResourceTags",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches tags used in an Connect Customer instance using optional search criteria.",
            ),
        ),
        (
            "SearchRoutingProfiles",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches routing profiles in an Connect Customer instance, with optional filtering. SearchRoutingProfiles does not populate LastModifiedRegion, LastModifiedTime, MediaConcurrencies.CrossChannelBehavior, and AgentAvailabilityTimer…",
            ),
        ),
        (
            "SearchRules",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches rules in an Connect Customer instance, with optional filtering.",
            ),
        ),
        (
            "SearchSecurityProfiles",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches security profiles in an Connect Customer instance, with optional filtering. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and…",
            ),
        ),
        (
            "SearchTestCases",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for test cases in the specified Amazon Connect instance, with optional filtering.",
            ),
        ),
        (
            "SearchUserHierarchyGroups",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches UserHierarchyGroups in an Connect Customer instance, with optional filtering. The UserHierarchyGroup with \"LevelId\": \"0\" is the foundation for building levels on top of an instance. It is not user-definable, nor is it…",
            ),
        ),
        (
            "SearchUsers",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches users in an Connect Customer instance, with optional filtering. AfterContactWorkTimeLimit is returned in milliseconds.",
            ),
        ),
        (
            "SearchViews",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches views based on name, description, or tags.",
            ),
        ),
        (
            "SearchVocabularies",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for vocabularies within a specific Connect Customer instance using State , NameStartsWith , and LanguageCode .",
            ),
        ),
        (
            "SearchWorkspaceAssociations",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches for workspace associations with users or routing profiles based on various criteria.",
            ),
        ),
        (
            "SearchWorkspaces",
            deferred_missing_binding(
                &["InstanceId"],
                "Searches workspaces based on name, description, visibility, or tags.",
            ),
        ),
        (
            "SendChatIntegrationEvent",
            deferred_missing_binding(
                &["SourceId", "DestinationId", "Event"],
                "Processes chat integration events from Amazon Web Services or external integrations to Connect Customer. A chat integration event includes: SourceId, DestinationId, and Subtype: a set of identifiers, uniquely representing a chat…",
            ),
        ),
        (
            "SendOutboundEmail",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "FromEmailAddress",
                    "DestinationEmailAddress",
                    "EmailMessage",
                    "TrafficType",
                ],
                "Send outbound email for outbound campaigns. For more information about outbound campaigns, see Set up Connect Customer outbound campaigns . Only the Connect Customer outbound campaigns service principal is allowed to assume a…",
            ),
        ),
        (
            "SendOutboundWebNotification",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "BrowserId",
                    "SessionId",
                    "ExpiresAt",
                    "Source",
                    "Destination",
                    "Content",
                ],
                "Sends an outbound web notification to a customer's web browser for outbound campaigns. For more information about outbound campaigns, see Set up Connect Customer outbound campaigns . Only the Connect Customer outbound campaigns…",
            ),
        ),
        (
            "StartAssistantContact",
            deferred_missing_binding(
                &["InstanceId", "AiAgent", "ParticipantDetails"],
                "Starts a chat contact with an AI agent. Use the returned ParticipantToken with the CreateParticipantConnection operation. For more information about chat, see the following topics in the Connect Customer Administrator Guide :…",
            ),
        ),
        (
            "StartAttachedFileUpload",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "FileName",
                    "FileSizeInBytes",
                    "FileUseCaseType",
                    "AssociatedResourceArn",
                ],
                "Provides a pre-signed Amazon S3 URL in response for uploading your content. You may only use this API to upload attachments to a Connect Customer Case , Connect Customer Email , or Connect Customer Task .",
            ),
        ),
        (
            "StartChatContact",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId", "ParticipantDetails"],
                "Initiates a flow to start a new chat for the customer. Response of this API provides a token required to obtain credentials from the CreateParticipantConnection API in the Connect Customer Participant Service. When a new chat…",
            ),
        ),
        (
            "StartContactConversationalAnalyticsJob",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "ContactId",
                    "AnalyticsModes",
                    "AnalyticsConfiguration",
                ],
                "Starts a Contact Lens post-call analytics job for the specified contact. This API runs Conversational Analytics post-contact analysis on a voice recording that is already attached to the contact, generating transcription,…",
            ),
        ),
        (
            "StartContactEvaluation",
            deferred_missing_binding(
                &["InstanceId", "ContactId", "EvaluationFormId"],
                "Starts an empty evaluation in the specified Connect Customer instance, using the given evaluation form for the particular contact. The evaluation form version used for the contact evaluation corresponds to the currently activated…",
            ),
        ),
    ])
}
