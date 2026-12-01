use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeChimeWebhookConfigurations",
            list_channel_configurations("WebhookConfigurations")?,
        ),
        (
            "DescribeSlackChannelConfigurations",
            list_channel_configurations("SlackChannelConfigurations")?,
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
            "GetAccountPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AccountPreferences; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns AWS Chatbot account preferences.",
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
            list_channel_configurations("TeamChannelConfigurations")?,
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
            "UpdateAccountPreferences",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AccountPreferences; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates AWS Chatbot account preferences.",
            ),
        ),
    ])
}

fn list_channel_configurations(items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        tags: Some(path("Tags")?),
        queryable: vec![path("ChatConfigurationArn")?],
        ..read(
            items,
            Identity::Arn(path("ChatConfigurationArn")?),
            Scope::Account,
            token("NextToken", "NextToken")?,
        )?
    })
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateToConfiguration",
    "CreateChimeWebhookConfiguration",
    "CreateCustomAction",
    "CreateMicrosoftTeamsChannelConfiguration",
    "CreateSlackChannelConfiguration",
    "DeleteChimeWebhookConfiguration",
    "DeleteCustomAction",
    "DeleteMicrosoftTeamsChannelConfiguration",
    "DeleteMicrosoftTeamsConfiguredTeam",
    "DeleteMicrosoftTeamsUserIdentity",
    "DeleteSlackChannelConfiguration",
    "DeleteSlackUserIdentity",
    "DeleteSlackWorkspaceAuthorization",
    "DisassociateFromConfiguration",
    "GetCustomAction",
    "GetMicrosoftTeamsChannelConfiguration",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateChimeWebhookConfiguration",
    "UpdateCustomAction",
    "UpdateMicrosoftTeamsChannelConfiguration",
    "UpdateSlackChannelConfiguration",
];
