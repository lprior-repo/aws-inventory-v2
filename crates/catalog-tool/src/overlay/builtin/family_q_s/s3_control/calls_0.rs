use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListAccessPoints",
        items: "AccessPointList",
        identity: ResourceIdentity::Arn("AccessPointArn"),
        input: &[
            Input::Account("AccountId"),
            Input::String("DataSourceType", "ALL"),
        ],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccessPointsForObjectLambda",
        items: "ObjectLambdaAccessPointList",
        identity: ResourceIdentity::Arn("ObjectLambdaAccessPointArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListStorageLensConfigurations",
        items: "StorageLensConfigurationList",
        identity: ResourceIdentity::Arn("StorageLensArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListStorageLensGroups",
        items: "StorageLensGroupList",
        identity: ResourceIdentity::Arn("StorageLensGroupArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccessGrantsInstances",
        items: "AccessGrantsInstancesList",
        identity: ResourceIdentity::Arn("AccessGrantsInstanceArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccessGrantsLocations",
        items: "AccessGrantsLocationsList",
        identity: ResourceIdentity::Arn("AccessGrantsLocationArn"),
        input: &[Input::Account("AccountId")],
        queryable: &["IAMRoleArn"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListJobs",
        items: "Jobs",
        identity: ResourceIdentity::Key(&["JobId"]),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRegionalBuckets",
        items: "RegionalBucketList",
        identity: ResourceIdentity::Arn("BucketArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccessGrants",
        items: "AccessGrantsList",
        identity: ResourceIdentity::Arn("AccessGrantArn"),
        input: &[Input::Account("AccountId")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "GetStorageLensGroup",
        items: "StorageLensGroup",
        identity: ResourceIdentity::Arn("StorageLensGroupArn"),
        input: &[
            Input::Account("AccountId"),
            Input::Parent("Name", "ListStorageLensGroups", "Name"),
        ],
        queryable: &["Name"],
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "GetAccessGrantsInstance",
        items: "$",
        identity: ResourceIdentity::Arn("AccessGrantsInstanceArn"),
        input: &[Input::Account("AccountId")],
        queryable: &[
            "AccessGrantsInstanceId",
            "IdentityCenterInstanceArn",
            "IdentityCenterApplicationArn",
        ],
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "GetAccessGrant",
        items: "$",
        identity: ResourceIdentity::Arn("AccessGrantArn"),
        input: &[
            Input::Account("AccountId"),
            Input::Parent("AccessGrantId", "ListAccessGrants", "AccessGrantId"),
        ],
        queryable: &[
            "AccessGrantId",
            "AccessGrantsLocationId",
            "Permission",
            "ApplicationArn",
        ],
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "GetAccessGrantsLocation",
        items: "$",
        identity: ResourceIdentity::Arn("AccessGrantsLocationArn"),
        input: &[
            Input::Account("AccountId"),
            Input::Parent(
                "AccessGrantsLocationId",
                "ListAccessGrantsLocations",
                "AccessGrantsLocationId",
            ),
        ],
        queryable: &["AccessGrantsLocationId", "LocationScope", "IAMRoleArn"],
        ..Inventory::NONE_REGION
    },
];
