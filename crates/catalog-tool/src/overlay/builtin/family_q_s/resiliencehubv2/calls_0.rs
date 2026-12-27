use super::super::construction::{Input, Inventory, arn, correlated, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListSystems", "systemSummaries", &["systemId"]).lower(),
    arn("ListServices", "serviceSummaries", "serviceArn")
        .lower()
        .input(&[Input::Account("accountId")]),
    arn("ListPolicies", "policySummaries", "policyArn")
        .lower()
        .input(&[Input::Account("accountId")]),
    key(
        "ListDependencies",
        "dependencySummaries",
        &["serviceArn", "dependencyId"],
    )
    .lower(),
    correlated("ListTests", "tests", "serviceArn", &["testId"])
        .lower()
        .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
    correlated(
        "ListInputSources",
        "inputSourceSummaries",
        "serviceArn",
        &["inputSourceId"],
    )
    .lower()
    .input(&[Input::Parent("serviceArn", "ListServices", "serviceArn")]),
];
