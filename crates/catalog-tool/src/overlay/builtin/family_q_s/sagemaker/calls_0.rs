use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListEndpoints", "Endpoints", "EndpointArn"),
    arn(
        "ListEndpointConfigs",
        "EndpointConfigs",
        "EndpointConfigArn",
    ),
    arn("ListModels", "Models", "ModelArn"),
    arn(
        "ListNotebookInstances",
        "NotebookInstances",
        "NotebookInstanceArn",
    ),
    arn(
        "ListNotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigArn",
    ),
    arn("ListDomains", "Domains", "DomainArn"),
    key(
        "ListUserProfiles",
        "UserProfiles",
        &["DomainId", "UserProfileName"],
    ),
    key("ListSpaces", "Spaces", &["DomainId", "SpaceName"]),
    arn(
        "ListFeatureGroups",
        "FeatureGroupSummaries",
        "FeatureGroupArn",
    ),
    arn(
        "ListModelPackageGroups",
        "ModelPackageGroupSummaryList",
        "ModelPackageGroupArn",
    )
    .query(&["ModelPackageGroupName"]),
];
