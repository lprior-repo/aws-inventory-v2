use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListAnalyses",
        items: "AnalysisSummaryList",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDashboards",
        items: "DashboardSummaryList",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDataSets",
        items: "DataSetSummaries",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        queryable: &["DataSetId"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDataSources",
        items: "DataSources",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFolders",
        items: "FolderSummaryList",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListThemes",
        items: "ThemeSummaryList",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[
            Input::Account("AwsAccountId"),
            Input::String("Type", "CUSTOM"),
        ],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListNamespaces",
        items: "Namespaces",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        queryable: &["Name"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListVPCConnections",
        items: "VPCConnectionSummaries",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCustomPermissions",
        items: "CustomPermissionsList",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Account("AwsAccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApprovalPolicies",
        items: "Policies",
        identity: ResourceIdentity::Arn("PolicyArn"),
        ..Inventory::NEXT_REGION
    },
];
