use super::{bind, inventory, path, paths, reviewed, token};
use crate::{
    classes::DenyReason,
    overlay::{Identity, NameError, OperationOverlay, Paginator, Scope, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-influxdb",
        vec![
            (
                "GetDbBackup",
                get_db(
                    arn_identity()?,
                    "identifier",
                    "ListDbBackups",
                    BACKUP_GET_FIELDS,
                )?,
            ),
            (
                "GetDbCluster",
                get_db(
                    arn_identity()?,
                    "dbClusterId",
                    "ListDbClusters",
                    CLUSTER_GET_FIELDS,
                )?,
            ),
            (
                "GetDbInstance",
                get_db(
                    arn_identity()?,
                    "identifier",
                    "ListDbInstances",
                    INSTANCE_GET_FIELDS,
                )?,
            ),
            (
                "GetDbParameterGroup",
                get_db(
                    parameter_group_identity()?,
                    "identifier",
                    "ListDbParameterGroups",
                    PARAMETER_GROUP_FIELDS,
                )?,
            ),
            ("ListDbBackups", list_db(arn_identity()?, BACKUPS_FIELDS)?),
            ("ListDbClusters", list_db(arn_identity()?, CLUSTERS_FIELDS)?),
            (
                "ListDbInstances",
                list_db(arn_identity()?, INSTANCES_FIELDS)?,
            ),
            (
                "ListDbInstancesForCluster",
                list_cluster_instances(CLUSTER_INSTANCES_FIELDS)?,
            ),
            (
                "ListDbParameterGroups",
                list_db(parameter_group_identity()?, PARAMETER_GROUP_FIELDS)?,
            ),
        ],
        &[(
            DenyReason::Mutating,
            &[
                "CreateDbBackup",
                "CreateDbCluster",
                "CreateDbInstance",
                "CreateDbParameterGroup",
                "DeleteDbBackup",
                "DeleteDbCluster",
                "DeleteDbInstance",
                "RebootDbCluster",
                "RebootDbInstance",
                "RestoreFromDbBackup",
                "TagResource",
                "UntagResource",
                "UpdateDbCluster",
                "UpdateDbInstance",
            ],
        )],
        &[(
            "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
            &["ListTagsForResource"],
        )],
    )
}

const PARAMETER_GROUP_FIELDS: &[&str] = &["id", "name", "arn", "description"];

fn arn_identity() -> Result<Identity, NameError> {
    Ok(Identity::Arn(path("arn")?))
}

fn parameter_group_identity() -> Result<Identity, NameError> {
    Ok(Identity::Key(vec![path("id")?]))
}

fn get_db(
    identity: Identity,
    input: &str,
    parent: &str,
    fields: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut op = inventory("$", identity, Paginator::None, Scope::Region)?;
    op.queryable = paths(fields)?;
    bind(&mut op, input, parent, "id")?;
    Ok(op)
}

fn list_db(identity: Identity, fields: &[&str]) -> Result<OperationOverlay, NameError> {
    let mut op = inventory(
        "items",
        identity,
        token("nextToken", "nextToken")?,
        Scope::Region,
    )?;
    op.queryable = paths(fields)?;
    op.page_size = Some(100);
    Ok(op)
}

fn list_cluster_instances(fields: &[&str]) -> Result<OperationOverlay, NameError> {
    let mut op = list_db(arn_identity()?, fields)?;
    bind(&mut op, "dbClusterId", "ListDbClusters", "id")?;
    Ok(op)
}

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
