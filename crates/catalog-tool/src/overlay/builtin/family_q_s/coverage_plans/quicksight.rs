use super::{NameError, ServiceOverlay, account, arn, parent, put, qualified};

pub(super) fn apply(service: &mut ServiceOverlay) -> Result<(), NameError> {
    list_operations(service)?;
    groups(service)?;
    schedules(service)
}

fn list_operations(service: &mut ServiceOverlay) -> Result<(), NameError> {
    [
        (
            "ListActionConnectors",
            "ActionConnectorSummaries",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListAgents",
            "AgentSummaries",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListApps",
            "AppSummaryList",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        ("ListBrands", "Brands", "Arn", "AwsAccountId", "NextToken"),
        (
            "ListDlpSettings",
            "DlpSettingSummaries",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListFlows",
            "FlowSummaryList",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListLimitsProfiles",
            "profiles",
            "arn",
            "accountId",
            "nextToken",
        ),
        (
            "ListOAuthClientApplications",
            "OAuthClientApplications",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListSpaces",
            "SpaceSummaries",
            "spaceArn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListTemplates",
            "TemplateSummaryList",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListTopics",
            "TopicsSummaries",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
        (
            "ListTopicsV2",
            "TopicSummaryList",
            "Arn",
            "AwsAccountId",
            "NextToken",
        ),
    ]
    .into_iter()
    .try_for_each(|(operation, items, field, account_id, token)| {
        let mut plan = arn(items, field, &Some((token, token)))?;
        account(&mut plan, account_id)?;
        put(service, operation, plan)
    })
}

fn groups(service: &mut ServiceOverlay) -> Result<(), NameError> {
    let mut plan = arn("GroupList", "Arn", &Some(("NextToken", "NextToken")))?;
    parent(&mut plan, "Namespace", "ListNamespaces", "Name")?;
    account(&mut plan, "AwsAccountId")?;
    put(service, "ListGroups", plan)
}

fn schedules(service: &mut ServiceOverlay) -> Result<(), NameError> {
    let mut plan = qualified("RefreshSchedules", &["DataSetId"], &["ScheduleId"], &None)?;
    parent(&mut plan, "DataSetId", "ListDataSets", "DataSetId")?;
    account(&mut plan, "AwsAccountId")?;
    put(service, "ListRefreshSchedules", plan)
}
