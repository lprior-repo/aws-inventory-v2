use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{ExecutionBranch, FixedValue, MemberPath, NameError, OperationOverlay, Scope};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListClusters" => plan!(Enumerate Region "clusterArns", arn("$")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100)),
        "ListContainerInstances" => plan!(
            Enumerate Region "containerInstanceArns", arn("$")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("cluster", "ListClusters", "$")?),
        "ListDaemonDeployments" => plan!(
            Enumerate Region "daemonDeployments", arn("daemonDeploymentArn")?, cursor("nextToken", "nextToken")?,
            bind: from_binding("daemonArn", "ListDaemons", "daemonArn")?,
            fixed: [(path("maxResults")?, FixedValue::Integer(100))].into_iter().collect()),
        "ListDaemons" => plan!(
            Enumerate Region "daemonSummariesList", arn("daemonArn")?, cursor("nextToken", "nextToken")?,
            bind: from_binding("clusterArn", "ListClusters", "$")?,
            fixed: [(path("maxResults")?, FixedValue::Integer(100))].into_iter().collect()),
        "ListServices" => plan!(Enumerate Region "serviceArns", arn("$")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("cluster", "ListClusters", "$")?),
        "ListTaskDefinitionFamilies" => plan!(
            Enumerate Region "families", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100)),
        "ListTaskDefinitions" => plan!(
            Enumerate Region "taskDefinitionArns", arn("$")?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            fixed: [(path("sort")?, FixedValue::String("ASC".to_owned()))].into_iter().collect(),
            branches: task_definition_status_branches()?),
    })
}
fn task_definition_status_branches() -> Result<Vec<ExecutionBranch>, NameError> {
    ["ACTIVE", "INACTIVE", "DELETE_IN_PROGRESS"]
        .into_iter()
        .map(|status| {
            Ok(ExecutionBranch {
                discriminator: status.to_owned(),
                fixed: [(
                    MemberPath::new("status")?,
                    FixedValue::String(status.to_owned()),
                )]
                .into_iter()
                .collect(),
                bind: Default::default(),
                emission: None,
                row_policy: None,
                scope: Scope::Region,
                request_region: None,
            })
        })
        .collect()
}
