use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListContactFlowModules",
            list_instance_items("ContactFlowModulesSummaryList")?,
        ),
        (
            "ListContactFlows",
            list_instance_items("ContactFlowSummaryList")?,
        ),
        reviewed_missing_binding(
            "ListContactReferences",
            &["InstanceId", "ContactId", "ReferenceTypes"],
            "This API is in preview release for Connect Customer and is subject to change. For the specified referenceTypes , returns a list of references associated with the contact. References are links to documents that are related to a…",
        ),
        ("ListDataTablePrimaryValues", denied(DenyReason::Content)),
        ("ListDataTableValues", denied(DenyReason::Content)),
        (
            "ListHoursOfOperations",
            list_instance_items("HoursOfOperationSummaryList")?,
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
        reviewed_missing_binding(
            "ListPhoneNumbers",
            &["InstanceId"],
            "Provides information about the phone numbers for the specified Connect Customer instance. For more information about phone numbers, see Set Up Phone Numbers for Your Contact Center in the Connect Customer Administrator Guide . We…",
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
        ("ListPrompts", list_instance_items("PromptSummaryList")?),
        ("ListQueues", list_instance_items("QueueSummaryList")?),
        (
            "ListQuickConnects",
            list_instance_items("QuickConnectSummaryList")?,
        ),
        (
            "ListRealtimeContactAnalysisSegmentsV2",
            denied(DenyReason::Content),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListRoutingProfiles",
            list_instance_items("RoutingProfileSummaryList")?,
        ),
        reviewed_missing_binding(
            "ListSecurityProfilePermissions",
            &["SecurityProfileId", "InstanceId"],
            "Lists the permissions granted to a security profile. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and user interface name of the…",
        ),
        (
            "ListSecurityProfiles",
            list_instance_items("SecurityProfileSummaryList")?,
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Lists the tags for the specified resource. For sample policies that use tags, see Connect Customer Identity-Based Policy Examples in the Connect Customer Administrator Guide .",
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
            "ListUserHierarchyGroups",
            list_instance_items("UserHierarchyGroupSummaryList")?,
        ),
        ("ListUsers", list_instance_items("UserSummaryList")?),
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
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "SearchSecurityProfiles",
            &["InstanceId"],
            "Searches security profiles in an Connect Customer instance, with optional filtering. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and…",
        ),
        reviewed_missing_binding(
            "SearchVocabularies",
            &["InstanceId"],
            "Searches for vocabularies within a specific Connect Customer instance using State , NameStartsWith , and LanguageCode .",
        ),
        reviewed_missing_binding(
            "SendOutboundEmail",
            &[
                "InstanceId",
                "FromEmailAddress",
                "DestinationEmailAddress",
                "EmailMessage",
                "TrafficType",
            ],
            "Send outbound email for outbound campaigns. For more information about outbound campaigns, see Set up Connect Customer outbound campaigns . Only the Connect Customer outbound campaigns service principal is allowed to assume a…",
        ),
        reviewed_missing_binding(
            "SendOutboundWebNotification",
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
        reviewed_missing_binding(
            "StartAssistantContact",
            &["InstanceId", "AiAgent", "ParticipantDetails"],
            "Starts a chat contact with an AI agent. Use the returned ParticipantToken with the CreateParticipantConnection operation. For more information about chat, see the following topics in the Connect Customer Administrator Guide :…",
        ),
        reviewed_missing_binding(
            "StartAttachedFileUpload",
            &[
                "InstanceId",
                "FileName",
                "FileSizeInBytes",
                "FileUseCaseType",
                "AssociatedResourceArn",
            ],
            "Provides a pre-signed Amazon S3 URL in response for uploading your content. You may only use this API to upload attachments to a Connect Customer Case , Connect Customer Email , or Connect Customer Task .",
        ),
    ])
}

fn list_instance_items(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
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
            items,
            Identity::Arn(path("Arn")?),
            Scope::Region,
            token("NextToken", "NextToken")?,
        )?
    })
}
