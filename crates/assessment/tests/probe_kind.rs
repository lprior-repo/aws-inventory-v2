use inventory_core::{catalog::runtime::RuntimeCatalog, record::FieldId};

#[test]
fn probe_names() {
    let catalog =
        RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog")).unwrap();
    let wanted = [
        "VpcId",
        "State",
        "Name",
        "BucketRegion",
        "Status",
        "logGroupClass",
        "AssociationId",
        "InstanceId",
        "NetworkInterfaceId",
        "Code",
        "FifoTopic",
        "Attributes",
        "SubnetId",
        "VolumeId",
        "SnapshotId",
        "FunctionArn",
        "TopicArn",
        "NatGatewayId",
        "LoadBalancerName",
        "DBInstanceIdentifier",
        "ClusterName",
        "BucketName",
        "FunctionName",
        "QueueName",
        "TopicName",
        "LogGroupName",
        "BackupVaultName",
        "CertificateArn",
        "VpcEndpointId",
        "StackName",
        "FifoQueue",
        "QueueArn",
        "DBInstanceStatus",
        "LoadBalancerArn",
        "ClusterStatus",
        "status",
        "logGroupName",
        "VaultType",
        "FifoTopic",
        "TopicStatus",
        "VaultState",
    ];
    for id in 0..300_000u32 {
        let Ok(fid) = FieldId::new(id) else { continue };
        let Ok(name) = catalog.catalog().field_name(fid) else {
            continue;
        };
        if wanted.contains(&name) {
            println!("FIELD {} = {}", id, name);
        }
    }
}
