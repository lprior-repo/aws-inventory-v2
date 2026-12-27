use super::rows::{BindingSpec, NEXT_LOWER, Row};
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

const ROWS: &[Row] = plans! {
    GetDbBackup => "$", Arn("arn"), BACKUP_GET_FIELDS,
        bindings: &[BindingSpec::From("identifier", "ListDbBackups", "id")];
    GetDbCluster => "$", Arn("arn"), CLUSTER_GET_FIELDS,
        bindings: &[BindingSpec::From("dbClusterId", "ListDbClusters", "id")];
    GetDbInstance => "$", Arn("arn"), INSTANCE_GET_FIELDS,
        bindings: &[BindingSpec::From("identifier", "ListDbInstances", "id")];
    GetDbParameterGroup => "$", Key(&["id"]), PARAMETER_GROUP_FIELDS,
        bindings: &[BindingSpec::From("identifier", "ListDbParameterGroups", "id")];
    ListDbBackups => "items", Arn("arn"), BACKUPS_FIELDS, tokens: NEXT_LOWER, page_size: Some(100);
    ListDbClusters => "items", Arn("arn"), CLUSTERS_FIELDS, tokens: NEXT_LOWER, page_size: Some(100);
    ListDbInstances => "items", Arn("arn"), INSTANCES_FIELDS, tokens: NEXT_LOWER, page_size: Some(100);
    ListDbInstancesForCluster => "items", Arn("arn"), CLUSTER_INSTANCES_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(100), bindings: &[BindingSpec::From("dbClusterId", "ListDbClusters", "id")];
    ListDbParameterGroups => "items", Key(&["id"]), PARAMETER_GROUP_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(100);
};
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
