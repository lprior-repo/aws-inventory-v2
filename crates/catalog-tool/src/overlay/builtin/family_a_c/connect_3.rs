use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeInstance",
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
                tags: Some(path("Tags")?),
                queryable: vec![path("Arn")?],
                ..read(
                    "Instance",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeSecurityProfile",
            deferred_missing_binding(
                &["SecurityProfileId", "InstanceId"],
                "Gets basic information about the security profile. For information about security profiles, see Security Profiles in the Connect Customer Administrator Guide . For a mapping of the API name and user interface name of the security…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DismissUserContact",
            deferred_missing_binding(
                &["UserId", "InstanceId", "ContactId"],
                "Dismisses contacts from an agent’s CCP and returns the agent to an available state, which allows the agent to receive a new routed contact. Contacts can only be dismissed if they are in a MISSED , ERROR , ENDED , or REJECTED…",
            ),
        ),
        (
            "GetAttachedFile",
            deferred_missing_binding(
                &["InstanceId", "FileId", "AssociatedResourceArn"],
                "Provides a pre-signed URL for download of an approved attached file. This API also returns metadata about the attached file. It will only return a downloadURL if the status of the attached file is APPROVED .",
            ),
        ),
        (
            "GetCurrentMetricData",
            deferred_missing_binding(
                &["InstanceId", "Filters", "CurrentMetrics"],
                "Gets the real-time metric data from the specified Connect Customer instance. For a description of each metric, see Metrics definitions in the Connect Customer Administrator Guide . When you make a successful API request, you can…",
            ),
        ),
        (
            "GetEvaluationFormValidation",
            deferred_missing_binding(
                &["InstanceId", "EvaluationFormId"],
                "Retrieves the status and results of a validation process started by StartEvaluationFormValidation . Returns the current execution status ( IN_PROGRESS , COMPLETED , or FAILED ), the validated form version, and when completed, a…",
            ),
        ),
        ("GetMetricData", denied(DenyReason::Paid)),
        (
            "GetMetricDataV2",
            deferred_missing_binding(
                &["ResourceArn", "StartTime", "EndTime", "Filters", "Metrics"],
                "Gets metric data from the specified Connect Customer instance. GetMetricDataV2 offers more features than GetMetricData , the previous version of this API. It has new metrics, offers filtering at a metric level, and offers the…",
            ),
        ),
        (
            "ListAgentStatuses",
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
                    path("AgentStatusTypes")?,
                    FixedValue::List(vec![FixedValue::String("CUSTOM".to_owned())]),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("Arn")?],
                ..read(
                    "AgentStatusSummaryList",
                    Identity::Arn(path("Arn")?),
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
            "StartContactMediaProcessing",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Enables in-flight message processing for an ongoing chat session. Message processing will stay active for the rest of the chat, even if an individual contact segment ends.",
            ),
        ),
        (
            "StartContactStreaming",
            deferred_missing_binding(
                &[
                    "InstanceId",
                    "ContactId",
                    "ChatStreamingConfiguration",
                    "ClientToken",
                ],
                "Initiates real-time message streaming for a new chat contact. For more information about message streaming, see Enable real-time chat message streaming in the Connect Customer Administrator Guide . For more information about…",
            ),
        ),
        (
            "StartOutboundVoiceContact",
            deferred_missing_binding(
                &["DestinationPhoneNumber", "ContactFlowId", "InstanceId"],
                "Places an outbound call to a contact, and then initiates the flow. It performs the actions in the flow that's specified (in ContactFlowId ). Agents do not initiate the outbound API, which means that they do not dial the contact.…",
            ),
        ),
        (
            "StartScreenSharing",
            deferred_missing_binding(
                &["InstanceId", "ContactId"],
                "Starts screen sharing for a contact. For more information about screen sharing, see Set up in-app, web, video calling, and screen sharing capabilities in the Connect Customer Administrator Guide .",
            ),
        ),
        (
            "StartTaskContact",
            deferred_missing_binding(
                &["InstanceId", "Name"],
                "Initiates a flow to start a new task contact. For more information about task contacts, see Concepts: Tasks in Connect Customer in the Connect Customer Administrator Guide . When using PreviousContactId and RelatedContactId input…",
            ),
        ),
        (
            "StopContactMediaProcessing",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Stops in-flight message processing for an ongoing chat session.",
            ),
        ),
        (
            "TagContact",
            deferred_missing_binding(
                &["ContactId", "InstanceId", "Tags"],
                "Adds the specified tags to the contact resource. For more information about this API is used, see Set up granular billing for a detailed view of your Connect Customer usage .",
            ),
        ),
        (
            "UntagContact",
            deferred_missing_binding(
                &["ContactId", "InstanceId", "TagKeys"],
                "Removes the specified tags from the contact resource. For more information about this API is used, see Set up granular billing for a detailed view of your Connect Customer usage .",
            ),
        ),
        (
            "UpdateContactFlowContent",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId", "Content"],
                "Updates the specified flow. You can also create and update flows using the Connect Customer Flow language . Use the $SAVED alias in the request to describe the SAVED content of a Flow. For example,…",
            ),
        ),
        (
            "UpdateContactFlowModuleContent",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowModuleId"],
                "Updates specified flow module for the specified Connect Customer instance. Use the $SAVED alias in the request to describe the SAVED content of a Flow. For example, arn:aws:.../contact-flow/{id}:$SAVED . After a flow is…",
            ),
        ),
        (
            "UpdateContactFlowName",
            deferred_missing_binding(
                &["InstanceId", "ContactFlowId"],
                "The name of the flow. You can also create and update flows using the Connect Customer Flow language .",
            ),
        ),
        (
            "UpdateContactRoutingData",
            deferred_missing_binding(
                &["InstanceId", "ContactId"],
                "Updates routing priority and age on the contact ( QueuePriority and QueueTimeAdjustmentInSeconds ). These properties can be used to change a customer's position in the queue. For example, you can move a contact to the back of the…",
            ),
        ),
        (
            "UpdateContactTaskTemplate",
            deferred_missing_binding(
                &["InstanceId", "TaskTemplateId", "ContactId"],
                "Updates the task template association on an existing task contact. You can update the task template on a contact before assignment to support tasks that are created without a template (for example Rules or disconnect flows ) or…",
            ),
        ),
        (
            "UpdateCrossRegionRouting",
            deferred_missing_binding(
                &["InstanceId", "IsolatedAll"],
                "Updates the cross-region routing configuration for an Amazon Connect Global Resiliency instance enabled for global routing. When invoked with IsolatedAll set to true , this operation disables cross-region routing, meaning…",
            ),
        ),
    ])
}
