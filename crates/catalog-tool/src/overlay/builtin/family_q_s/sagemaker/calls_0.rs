use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListEndpoints",
        "Endpoints",
        "EndpointArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListEndpointConfigs",
        "EndpointConfigs",
        "EndpointConfigArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn("ListModels", "Models", "ModelArn", Inventory::NEXT_REGION),
    Inventory::arn(
        "ListNotebookInstances",
        "NotebookInstances",
        "NotebookInstanceArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListNotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListDomains",
        "Domains",
        "DomainArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListUserProfiles",
        "UserProfiles",
        &["DomainId", "UserProfileName"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListSpaces",
        "Spaces",
        &["DomainId", "SpaceName"],
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListFeatureGroups",
        "FeatureGroupSummaries",
        "FeatureGroupArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListModelPackageGroups",
        "ModelPackageGroupSummaryList",
        "ModelPackageGroupArn",
        Inventory::NEXT_REGION,
    )
    .query(&["ModelPackageGroupName"]),
];
