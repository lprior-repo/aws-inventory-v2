use super::rows::{NEXT_LOWER, Row};
use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-influxdb",
        super::rows::compiled(ROWS)?,
        &[
            (
                "CreateDbBackup CreateDbCluster CreateDbInstance CreateDbParameterGroup DeleteDbBackup DeleteDbCluster DeleteDbInstance RebootDbCluster RebootDbInstance RestoreFromDbBackup TagResource UntagResource UpdateDbCluster UpdateDbInstance",
                Policy::Mutating,
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}

const ROWS: &[Row] = &[
    Row::get_arn("GetDbBackup", "$", "arn", BACKUP_GET_FIELDS).from(
        "identifier",
        "ListDbBackups",
        "id",
    ),
    Row::get_arn("GetDbCluster", "$", "arn", CLUSTER_GET_FIELDS).from(
        "dbClusterId",
        "ListDbClusters",
        "id",
    ),
    Row::get_arn("GetDbInstance", "$", "arn", INSTANCE_GET_FIELDS).from(
        "identifier",
        "ListDbInstances",
        "id",
    ),
    Row::get_key("GetDbParameterGroup", "$", &["id"], PARAMETER_GROUP_FIELDS).from(
        "identifier",
        "ListDbParameterGroups",
        "id",
    ),
    Row::list_arn(
        "ListDbBackups",
        "items",
        "arn",
        NEXT_LOWER,
        100,
        BACKUPS_FIELDS,
    ),
    Row::list_arn(
        "ListDbClusters",
        "items",
        "arn",
        NEXT_LOWER,
        100,
        CLUSTERS_FIELDS,
    ),
    Row::list_arn(
        "ListDbInstances",
        "items",
        "arn",
        NEXT_LOWER,
        100,
        INSTANCES_FIELDS,
    ),
    Row::list_arn(
        "ListDbInstancesForCluster",
        "items",
        "arn",
        NEXT_LOWER,
        100,
        CLUSTER_INSTANCES_FIELDS,
    )
    .from("dbClusterId", "ListDbClusters", "id"),
    Row::list_key(
        "ListDbParameterGroups",
        "items",
        &["id"],
        NEXT_LOWER,
        100,
        PARAMETER_GROUP_FIELDS,
    ),
];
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
