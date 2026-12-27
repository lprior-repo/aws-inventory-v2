use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListEndpoints",
        items: "Endpoints",
        identity: ResourceIdentity::Arn("EndpointArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListEndpointConfigs",
        items: "EndpointConfigs",
        identity: ResourceIdentity::Arn("EndpointConfigArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModels",
        items: "Models",
        identity: ResourceIdentity::Arn("ModelArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListNotebookInstances",
        items: "NotebookInstances",
        identity: ResourceIdentity::Arn("NotebookInstanceArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListNotebookInstanceLifecycleConfigs",
        items: "NotebookInstanceLifecycleConfigs",
        identity: ResourceIdentity::Arn("NotebookInstanceLifecycleConfigArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDomains",
        items: "Domains",
        identity: ResourceIdentity::Arn("DomainArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListUserProfiles",
        items: "UserProfiles",
        identity: ResourceIdentity::Key(&["DomainId", "UserProfileName"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListSpaces",
        items: "Spaces",
        identity: ResourceIdentity::Key(&["DomainId", "SpaceName"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFeatureGroups",
        items: "FeatureGroupSummaries",
        identity: ResourceIdentity::Arn("FeatureGroupArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelPackageGroups",
        items: "ModelPackageGroupSummaryList",
        identity: ResourceIdentity::Arn("ModelPackageGroupArn"),
        queryable: &["ModelPackageGroupName"],
        ..Inventory::NEXT_REGION
    },
];
