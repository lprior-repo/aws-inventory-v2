use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListSystems",
        items: "systemSummaries",
        identity: ResourceIdentity::Key(&["systemId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListServices",
        items: "serviceSummaries",
        identity: ResourceIdentity::Arn("serviceArn"),
        input: &[Input::Account("accountId")],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListPolicies",
        items: "policySummaries",
        identity: ResourceIdentity::Arn("policyArn"),
        input: &[Input::Account("accountId")],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListDependencies",
        items: "dependencySummaries",
        identity: ResourceIdentity::Key(&["serviceArn", "dependencyId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListTests",
        items: "tests",
        identity: ResourceIdentity::Correlated("serviceArn", &["testId"]),
        input: &[Input::Parent("serviceArn", "ListServices", "serviceArn")],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListInputSources",
        items: "inputSourceSummaries",
        identity: ResourceIdentity::Correlated("serviceArn", &["inputSourceId"]),
        input: &[Input::Parent("serviceArn", "ListServices", "serviceArn")],
        ..Inventory::LOWER_NEXT_REGION
    },
];
