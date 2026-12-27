use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListAnalyses", "AnalysisSummaryList", "Arn").input(&[Input::Account("AwsAccountId")]),
    arn("ListDashboards", "DashboardSummaryList", "Arn").input(&[Input::Account("AwsAccountId")]),
    arn("ListDataSets", "DataSetSummaries", "Arn")
        .input(&[Input::Account("AwsAccountId")])
        .query(&["DataSetId"]),
    arn("ListDataSources", "DataSources", "Arn").input(&[Input::Account("AwsAccountId")]),
    arn("ListFolders", "FolderSummaryList", "Arn").input(&[Input::Account("AwsAccountId")]),
    arn("ListThemes", "ThemeSummaryList", "Arn").input(&[
        Input::Account("AwsAccountId"),
        Input::String("Type", "CUSTOM"),
    ]),
    arn("ListNamespaces", "Namespaces", "Arn")
        .input(&[Input::Account("AwsAccountId")])
        .query(&["Name"]),
    arn("ListVPCConnections", "VPCConnectionSummaries", "Arn")
        .input(&[Input::Account("AwsAccountId")]),
    arn("ListCustomPermissions", "CustomPermissionsList", "Arn")
        .input(&[Input::Account("AwsAccountId")]),
    arn("ListApprovalPolicies", "Policies", "PolicyArn"),
];
