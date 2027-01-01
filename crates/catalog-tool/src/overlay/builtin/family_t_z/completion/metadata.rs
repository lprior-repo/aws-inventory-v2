use super::{
    ChildEligibility, ContextSource, Identity, NameError, RowOperand, RowPredicate, RowValueType,
    Scope, ServiceOverlay, bind, correlated, insert, inventory, name, path, paths, token,
};
use crate::overlay::FixedValue;

pub(super) fn apply(service: &mut ServiceOverlay) -> Result<(), NameError> {
    match service.service.as_str() {
        "wellarchitected" => lenses(service),
        "wisdom" => wisdom(service),
        "wickr" => bots(service),
        _ => Ok(()),
    }
}

fn lenses(service: &mut ServiceOverlay) -> Result<(), NameError> {
    let mut plan = inventory(
        "LensSummaries",
        Identity::Arn(path("LensArn")?),
        token("NextToken", "NextToken")?,
        Scope::Region,
    )?;
    plan.fixed.insert(
        path("LensType")?,
        FixedValue::String("CUSTOM_SELF".to_owned()),
    );
    plan.queryable = paths(&[
        "LensArn",
        "LensAlias",
        "LensName",
        "LensType",
        "LensVersion",
        "Owner",
        "LensStatus",
    ])?;
    insert(service, "ListLenses", plan)?;
    let profiles = inventory(
        "items",
        Identity::Arn(path("arn")?),
        token("nextToken", "nextToken")?,
        Scope::Region,
    )?;
    insert(service, "ListAgentProfiles", profiles)?;
    let mut goals = inventory(
        "items",
        correlated(&["profileArn"], &["id"])?,
        token("nextToken", "nextToken")?,
        Scope::Region,
    )?;
    bind(&mut goals, "profileArn", "ListAgentProfiles", "arn")?;
    insert(service, "ListAgentGoals", goals)
}

fn wisdom(service: &mut ServiceOverlay) -> Result<(), NameError> {
    [
        (
            "ListContents",
            "contentSummaries",
            Identity::Arn(path("contentArn")?),
        ),
        (
            "ListQuickResponses",
            "quickResponseSummaries",
            Identity::Arn(path("quickResponseArn")?),
        ),
        (
            "ListImportJobs",
            "importJobSummaries",
            correlated(&["knowledgeBaseId"], &["importJobId"])?,
        ),
    ]
    .into_iter()
    .try_for_each(|(operation, items, identity)| {
        let mut plan = inventory(
            items,
            identity,
            token("nextToken", "nextToken")?,
            Scope::Region,
        )?;
        bind(
            &mut plan,
            "knowledgeBaseId",
            "ListKnowledgeBases",
            "knowledgeBaseId",
        )?;
        if operation == "ListImportJobs" {
            plan.row_policy.child = Some(ChildEligibility {
                operation: name("ListKnowledgeBases")?,
                predicate: RowPredicate::StringIn {
                    operand: RowOperand {
                        source: ContextSource::SelectedItem,
                        path: path("knowledgeBaseType")?,
                        value_type: RowValueType::String,
                    },
                    values: vec!["QUICK_RESPONSES".to_owned()],
                },
            });
        }

        if operation != "ListImportJobs" {
            plan.tags = Some(path("tags")?);
        }
        insert(service, operation, plan)
    })
}

fn bots(service: &mut ServiceOverlay) -> Result<(), NameError> {
    let mut plan = inventory(
        "bots",
        correlated(&["networkId"], &["botId"])?,
        token("nextToken", "nextToken")?,
        Scope::Region,
    )?;
    bind(&mut plan, "networkId", "ListNetworks", "networkId")?;
    plan.queryable = paths(&[
        "botId",
        "displayName",
        "username",
        "uname",
        "pubkey",
        "status",
        "groupId",
        "hasChallenge",
        "suspended",
        "lastLogin",
    ])?;
    insert(service, "ListBots", plan)
}
