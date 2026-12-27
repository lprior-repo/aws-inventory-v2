use super::rows::{BindingSpec, Row};
use super::{Policy, reviewed};
use crate::overlay::{NameError, OperationOverlay, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-influxdb",
        plans()?,
        &[
            (
                "CreateDbBackup CreateDbCluster CreateDbInstance CreateDbParameterGroup DeleteDbBackup DeleteDbCluster DeleteDbInstance RebootDbCluster RebootDbInstance RestoreFromDbBackup TagResource UntagResource UpdateDbCluster UpdateDbInstance",
                Policy::Mutating,
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}

fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(&[
        Row::arn("GetDbBackup", "$", "arn", None, BACKUP_GET_FIELDS).bind(&[BindingSpec::From(
            "identifier",
            "ListDbBackups",
            "id",
        )]),
        Row::arn("GetDbCluster", "$", "arn", None, CLUSTER_GET_FIELDS).bind(&[BindingSpec::From(
            "dbClusterId",
            "ListDbClusters",
            "id",
        )]),
        Row::arn("GetDbInstance", "$", "arn", None, INSTANCE_GET_FIELDS)
            .bind(&[BindingSpec::From("identifier", "ListDbInstances", "id")]),
        Row::key(
            "GetDbParameterGroup",
            "$",
            &["id"],
            None,
            PARAMETER_GROUP_FIELDS,
        )
        .bind(&[BindingSpec::From(
            "identifier",
            "ListDbParameterGroups",
            "id",
        )]),
        Row::arn(
            "ListDbBackups",
            "items",
            "arn",
            Some(("nextToken", "nextToken")),
            BACKUPS_FIELDS,
        )
        .page(100),
        Row::arn(
            "ListDbClusters",
            "items",
            "arn",
            Some(("nextToken", "nextToken")),
            CLUSTERS_FIELDS,
        )
        .page(100),
        Row::arn(
            "ListDbInstances",
            "items",
            "arn",
            Some(("nextToken", "nextToken")),
            INSTANCES_FIELDS,
        )
        .page(100),
        Row::arn(
            "ListDbInstancesForCluster",
            "items",
            "arn",
            Some(("nextToken", "nextToken")),
            CLUSTER_INSTANCES_FIELDS,
        )
        .bind(&[BindingSpec::From("dbClusterId", "ListDbClusters", "id")])
        .page(100),
        Row::key(
            "ListDbParameterGroups",
            "items",
            &["id"],
            Some(("nextToken", "nextToken")),
            PARAMETER_GROUP_FIELDS,
        )
        .page(100),
    ])
}

const PARAMETER_GROUP_FIELDS: &[&str] = &["id", "name", "arn", "description"];

const BACKUP_GET_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "expiresAfter",
    "dbResourceId",
    "type",
    "engineType",
    "deploymentType",
    "kmsKeyId",
    "dbParameterGroupId",
    "dbInstanceType",
    "failoverMode",
    "dbStorageType",
    "allocatedStorage",
    "publiclyAccessible",
    "port",
    "networkType",
    "influxAuthParametersSecretArn",
];

const CLUSTER_GET_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "endpoint",
    "readerEndpoint",
    "port",
    "deploymentType",
    "dbInstanceType",
    "networkType",
    "dbStorageType",
    "allocatedStorage",
    "engineType",
    "publiclyAccessible",
    "dbParameterGroupIdentifier",
    "effectiveDbParameterGroupIdentifier",
    "influxAuthParametersSecretArn",
    "failoverMode",
    "kmsKeyId",
];

const INSTANCE_GET_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "endpoint",
    "port",
    "networkType",
    "dbInstanceType",
    "dbStorageType",
    "allocatedStorage",
    "deploymentType",
    "publiclyAccessible",
    "dbParameterGroupIdentifier",
    "availabilityZone",
    "secondaryAvailabilityZone",
    "influxAuthParametersSecretArn",
    "dbClusterId",
    "instanceMode",
    "kmsKeyId",
];

const BACKUPS_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "expiresAfter",
    "dbResourceId",
    "type",
    "engineType",
    "deploymentType",
    "kmsKeyId",
];

const CLUSTERS_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "endpoint",
    "readerEndpoint",
    "port",
    "deploymentType",
    "dbInstanceType",
    "networkType",
    "dbStorageType",
    "allocatedStorage",
    "engineType",
];

const INSTANCES_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "endpoint",
    "port",
    "networkType",
    "dbInstanceType",
    "dbStorageType",
    "allocatedStorage",
    "deploymentType",
];

const CLUSTER_INSTANCES_FIELDS: &[&str] = &[
    "id",
    "name",
    "arn",
    "status",
    "endpoint",
    "port",
    "networkType",
    "dbInstanceType",
    "dbStorageType",
    "allocatedStorage",
    "deploymentType",
    "instanceMode",
];
