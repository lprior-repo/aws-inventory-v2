use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListSystems",
        "systemSummaries",
        &["systemId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListServices",
        "serviceSummaries",
        "serviceArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Account("accountId")]),
    Inventory::arn(
        "ListPolicies",
        "policySummaries",
        "policyArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Account("accountId")]),
    Inventory::key(
        "ListDependencies",
        "dependencySummaries",
        &["serviceArn", "dependencyId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::correlated(
        "ListTests",
        "tests",
        "serviceArn",
        &["testId"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
    Inventory::correlated(
        "ListInputSources",
        "inputSourceSummaries",
        "serviceArn",
        &["inputSourceId"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
];
