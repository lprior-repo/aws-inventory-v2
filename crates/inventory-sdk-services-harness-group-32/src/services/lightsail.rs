use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lightsail/op_allocate_static_ip.rs"]
mod op_allocate_static_ip;
#[path = "lightsail/op_create_bucket.rs"]
mod op_create_bucket;
#[path = "lightsail/op_create_certificate.rs"]
mod op_create_certificate;
#[path = "lightsail/op_create_disk.rs"]
mod op_create_disk;
#[path = "lightsail/op_create_disk_snapshot.rs"]
mod op_create_disk_snapshot;
#[path = "lightsail/op_create_distribution.rs"]
mod op_create_distribution;
#[path = "lightsail/op_create_domain.rs"]
mod op_create_domain;
#[path = "lightsail/op_create_instance_snapshot.rs"]
mod op_create_instance_snapshot;
#[path = "lightsail/op_create_instances.rs"]
mod op_create_instances;
#[path = "lightsail/op_create_load_balancer.rs"]
mod op_create_load_balancer;
#[path = "lightsail/op_create_relational_database.rs"]
mod op_create_relational_database;
#[path = "lightsail/op_create_relational_database_snapshot.rs"]
mod op_create_relational_database_snapshot;
#[path = "lightsail/op_put_alarm.rs"]
mod op_put_alarm;

fn client(context: &Context) -> Result<aws_sdk_lightsail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lightsail::Client>("aws_sdk_lightsail", context.max_body_bytes(), || {
        let config = aws_sdk_lightsail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lightsail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "AllocateStaticIp" | "allocate_static_ip" => true,
        "CreateBucket" | "create_bucket" => true,
        "CreateCertificate" | "create_certificate" => true,
        "CreateDisk" | "create_disk" => true,
        "CreateDiskSnapshot" | "create_disk_snapshot" => true,
        "CreateDistribution" | "create_distribution" => true,
        "CreateDomain" | "create_domain" => true,
        "CreateInstanceSnapshot" | "create_instance_snapshot" => true,
        "CreateInstances" | "create_instances" => true,
        "CreateLoadBalancer" | "create_load_balancer" => true,
        "CreateRelationalDatabase" | "create_relational_database" => true,
        "CreateRelationalDatabaseSnapshot" | "create_relational_database_snapshot" => true,
        "PutAlarm" | "put_alarm" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AllocateStaticIp" | "allocate_static_ip" => op_allocate_static_ip::invoke(context, input).await,
        "CreateBucket" | "create_bucket" => op_create_bucket::invoke(context, input).await,
        "CreateCertificate" | "create_certificate" => op_create_certificate::invoke(context, input).await,
        "CreateDisk" | "create_disk" => op_create_disk::invoke(context, input).await,
        "CreateDiskSnapshot" | "create_disk_snapshot" => op_create_disk_snapshot::invoke(context, input).await,
        "CreateDistribution" | "create_distribution" => op_create_distribution::invoke(context, input).await,
        "CreateDomain" | "create_domain" => op_create_domain::invoke(context, input).await,
        "CreateInstanceSnapshot" | "create_instance_snapshot" => op_create_instance_snapshot::invoke(context, input).await,
        "CreateInstances" | "create_instances" => op_create_instances::invoke(context, input).await,
        "CreateLoadBalancer" | "create_load_balancer" => op_create_load_balancer::invoke(context, input).await,
        "CreateRelationalDatabase" | "create_relational_database" => op_create_relational_database::invoke(context, input).await,
        "CreateRelationalDatabaseSnapshot" | "create_relational_database_snapshot" => op_create_relational_database_snapshot::invoke(context, input).await,
        "PutAlarm" | "put_alarm" => op_put_alarm::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lightsail"))),
    }
}
