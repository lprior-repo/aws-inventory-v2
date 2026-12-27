use super::super::lowering::{arn, cursor, from_binding, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListActivities" => plan!(
            Enumerate Region "activities", arn("activityArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("name")?, path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect()),
        "DescribeActivity" => plan!(Expand Region "$", arn("activityArn")?, Paginator::None,
            queryable: vec![path("name")?, path("creationDate")?, path("encryptionConfiguration.type")?],
            bind: from_binding("activityArn", "ListActivities", "activityArn")?),
        "ListStateMachines" => plan!(
            Enumerate Region "stateMachines", arn("stateMachineArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("name")?, path("type")?, path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect()),
        "ListStateMachineAliases" => plan!(
            Expand Region "stateMachineAliases", arn("stateMachineAliasArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect(),
            bind: from_binding("stateMachineArn", "ListStateMachines", "stateMachineArn")?),
        "DescribeStateMachineAlias" => plan!(Expand Region "$", arn("stateMachineAliasArn")?, Paginator::None,
            queryable: vec![path("name")?, path("creationDate")?, path("updateDate")?],
            bind: from_binding("stateMachineAliasArn", "ListStateMachineAliases", "stateMachineAliasArn")?),
        "ListStateMachineVersions" => plan!(
            Expand Region "stateMachineVersions", arn("stateMachineVersionArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect(),
            bind: from_binding("stateMachineArn", "ListStateMachines", "stateMachineArn")?),
    })
}
