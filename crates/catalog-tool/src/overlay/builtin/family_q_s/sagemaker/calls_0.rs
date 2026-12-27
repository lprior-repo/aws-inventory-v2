use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn("ListEndpoints", "Endpoints", "EndpointArn"),
    Arn("ListEndpointConfigs", "EndpointConfigs", "EndpointConfigArn"),
    Arn("ListModels", "Models", "ModelArn"),
    Arn("ListNotebookInstances", "NotebookInstances", "NotebookInstanceArn"),
    Arn(
        "ListNotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigs",
        "NotebookInstanceLifecycleConfigArn"
    ),
    Arn("ListDomains", "Domains", "DomainArn"),
    Key("ListUserProfiles", "UserProfiles", &["DomainId", "UserProfileName"]),
    Key("ListSpaces", "Spaces", &["DomainId", "SpaceName"]),
    Arn("ListFeatureGroups", "FeatureGroupSummaries", "FeatureGroupArn"),
    Arn(
        "ListModelPackageGroups",
        "ModelPackageGroupSummaryList",
        "ModelPackageGroupArn"
    )
    .query(&["ModelPackageGroupName"]),
};
