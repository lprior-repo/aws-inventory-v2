use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListAccessPoints", "AccessPointList", "AccessPointArn").input(&[
        Input::Account("AccountId"),
        Input::String("DataSourceType", "ALL"),
    ]),
    arn(
        "ListAccessPointsForObjectLambda",
        "ObjectLambdaAccessPointList",
        "ObjectLambdaAccessPointArn",
    )
    .input(&[Input::Account("AccountId")]),
    arn(
        "ListStorageLensConfigurations",
        "StorageLensConfigurationList",
        "StorageLensArn",
    )
    .input(&[Input::Account("AccountId")]),
    arn(
        "ListStorageLensGroups",
        "StorageLensGroupList",
        "StorageLensGroupArn",
    )
    .input(&[Input::Account("AccountId")]),
    arn(
        "ListAccessGrantsInstances",
        "AccessGrantsInstancesList",
        "AccessGrantsInstanceArn",
    )
    .input(&[Input::Account("AccountId")]),
    arn(
        "ListAccessGrantsLocations",
        "AccessGrantsLocationsList",
        "AccessGrantsLocationArn",
    )
    .input(&[Input::Account("AccountId")])
    .query(&["IAMRoleArn"]),
    key("ListJobs", "Jobs", &["JobId"]).input(&[Input::Account("AccountId")]),
    arn("ListRegionalBuckets", "RegionalBucketList", "BucketArn")
        .input(&[Input::Account("AccountId")]),
    arn("ListAccessGrants", "AccessGrantsList", "AccessGrantArn")
        .input(&[Input::Account("AccountId")]),
    arn(
        "GetStorageLensGroup",
        "StorageLensGroup",
        "StorageLensGroupArn",
    )
    .none()
    .input(&[
        Input::Account("AccountId"),
        Input::Parent("Name", "ListStorageLensGroups", "Name"),
    ])
    .query(&["Name"]),
    arn("GetAccessGrantsInstance", "$", "AccessGrantsInstanceArn")
        .none()
        .input(&[Input::Account("AccountId")])
        .query(&[
            "AccessGrantsInstanceId",
            "IdentityCenterInstanceArn",
            "IdentityCenterApplicationArn",
        ]),
    arn("GetAccessGrant", "$", "AccessGrantArn")
        .none()
        .input(&[
            Input::Account("AccountId"),
            Input::Parent("AccessGrantId", "ListAccessGrants", "AccessGrantId"),
        ])
        .query(&[
            "AccessGrantId",
            "AccessGrantsLocationId",
            "Permission",
            "ApplicationArn",
        ]),
    arn("GetAccessGrantsLocation", "$", "AccessGrantsLocationArn")
        .none()
        .input(&[
            Input::Account("AccountId"),
            Input::Parent(
                "AccessGrantsLocationId",
                "ListAccessGrantsLocations",
                "AccessGrantsLocationId",
            ),
        ])
        .query(&["AccessGrantsLocationId", "LocationScope", "IAMRoleArn"]),
];
