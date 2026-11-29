use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateToConfiguration",
            deferred_missing_binding(
                &["Resource", "ChatConfiguration"],
                "Links a resource (for example, a custom action) to a channel configuration.",
            ),
        ),
        (
            "CreateChimeWebhookConfiguration",
            deferred_missing_binding(
                &[
                    "WebhookDescription",
                    "WebhookUrl",
                    "SnsTopicArns",
                    "IamRoleArn",
                    "ConfigurationName",
                ],
                "Creates an AWS Chatbot configuration for Amazon Chime.",
            ),
        ),
        (
            "CreateCustomAction",
            deferred_missing_binding(
                &["Definition", "ActionName"],
                "Creates a custom action that can be invoked as an alias or as a button on a notification.",
            ),
        ),
        (
            "CreateMicrosoftTeamsChannelConfiguration",
            deferred_missing_binding(
                &[
                    "ChannelId",
                    "TeamId",
                    "TenantId",
                    "IamRoleArn",
                    "ConfigurationName",
                ],
                "Creates an AWS Chatbot configuration for Microsoft Teams.",
            ),
        ),
        (
            "CreateSlackChannelConfiguration",
            deferred_missing_binding(
                &[
                    "SlackTeamId",
                    "SlackChannelId",
                    "IamRoleArn",
                    "ConfigurationName",
                ],
                "Creates an AWS Chatbot confugration for Slack.",
            ),
        ),
        (
            "DeleteChimeWebhookConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn"],
                "Deletes a Amazon Chime webhook configuration for AWS Chatbot.",
            ),
        ),
        (
            "DeleteCustomAction",
            deferred_missing_binding(&["CustomActionArn"], "Deletes a custom action."),
        ),
        (
            "DeleteMicrosoftTeamsChannelConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn"],
                "Deletes a Microsoft Teams channel configuration for AWS Chatbot",
            ),
        ),
        (
            "DeleteMicrosoftTeamsConfiguredTeam",
            deferred_missing_binding(
                &["TeamId"],
                "Deletes the Microsoft Teams team authorization allowing for channels to be configured in that Microsoft Teams team. Note that the Microsoft Teams team must have no channels configured to remove it.",
            ),
        ),
        (
            "DeleteMicrosoftTeamsUserIdentity",
            deferred_missing_binding(
                &["ChatConfigurationArn", "UserId"],
                "Identifes a user level permission for a channel configuration.",
            ),
        ),
        (
            "DeleteSlackChannelConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn"],
                "Deletes a Slack channel configuration for AWS Chatbot",
            ),
        ),
        (
            "DeleteSlackUserIdentity",
            deferred_missing_binding(
                &["ChatConfigurationArn", "SlackTeamId", "SlackUserId"],
                "Deletes a user level permission for a Slack channel configuration.",
            ),
        ),
        (
            "DeleteSlackWorkspaceAuthorization",
            deferred_missing_binding(
                &["SlackTeamId"],
                "Deletes the Slack workspace authorization that allows channels to be configured in that workspace. This requires all configured channels in the workspace to be deleted.",
            ),
        ),
        (
            "DescribeChimeWebhookConfigurations",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("ChatConfigurationArn")?],
                ..read(
                    "WebhookConfigurations",
                    Identity::Arn(path("ChatConfigurationArn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeSlackChannelConfigurations",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("ChatConfigurationArn")?],
                ..read(
                    "SlackChannelConfigurations",
                    Identity::Arn(path("ChatConfigurationArn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeSlackUserIdentities",
            deferred(
                "Slack user identity references are external to AWS. No reviewed complete parent binding and selected-item resource identity is authorized for this operation.",
            ),
        ),
        (
            "DescribeSlackWorkspaces",
            deferred(
                "Slack workspace authorizations are external to AWS. No reviewed complete parent binding and selected-item resource identity is authorized for this operation.",
            ),
        ),
        (
            "DisassociateFromConfiguration",
            deferred_missing_binding(
                &["Resource", "ChatConfiguration"],
                "Unlink a resource, for example a custom action, from a channel configuration.",
            ),
        ),
        (
            "GetAccountPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AccountPreferences; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns AWS Chatbot account preferences.",
            ),
        ),
        (
            "GetCustomAction",
            deferred_missing_binding(&["CustomActionArn"], "Returns a custom action."),
        ),
        (
            "GetMicrosoftTeamsChannelConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn"],
                "Returns a Microsoft Teams channel configuration in an AWS account.",
            ),
        ),
        (
            "ListAssociations",
            deferred(
                "Model requires ChatConfiguration. No reviewed complete parent binding and selected-item resource identity is authorized for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied. Model: Lists the resources associated with a channel configuration, for example, a custom action.",
            ),
        ),
        (
            "ListCustomActions",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "CustomActions",
                    Identity::Arn(path("$")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListMicrosoftTeamsChannelConfigurations",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("ChatConfigurationArn")?],
                ..read(
                    "TeamChannelConfigurations",
                    Identity::Arn(path("ChatConfigurationArn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListMicrosoftTeamsConfiguredTeams",
            deferred(
                "Microsoft Teams team references are external to AWS. No reviewed complete parent binding and selected-item resource identity is authorized for this operation.",
            ),
        ),
        (
            "ListMicrosoftTeamsUserIdentities",
            deferred(
                "Microsoft Teams user identity references are external to AWS. No reviewed complete parent binding and selected-item resource identity is authorized for this operation.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists all of the tags associated with the Amazon Resource Name (ARN) that you specify. The resource can be a user, server, or role.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Attaches a key-value pair to a resource, as identified by its Amazon Resource Name (ARN). Resources are users, servers, roles, and other entities.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Detaches a key-value pair from a resource, as identified by its Amazon Resource Name (ARN). Resources are users, servers, roles, and other entities.",
            ),
        ),
        (
            "UpdateAccountPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AccountPreferences; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates AWS Chatbot account preferences.",
            ),
        ),
        (
            "UpdateChimeWebhookConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn"],
                "Updates a Amazon Chime webhook configuration.",
            ),
        ),
        (
            "UpdateCustomAction",
            deferred_missing_binding(
                &["CustomActionArn", "Definition"],
                "Updates a custom action.",
            ),
        ),
        (
            "UpdateMicrosoftTeamsChannelConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn", "ChannelId"],
                "Updates an Microsoft Teams channel configuration.",
            ),
        ),
        (
            "UpdateSlackChannelConfiguration",
            deferred_missing_binding(
                &["ChatConfigurationArn", "SlackChannelId"],
                "Updates a Slack channel configuration.",
            ),
        ),
    ])
}
