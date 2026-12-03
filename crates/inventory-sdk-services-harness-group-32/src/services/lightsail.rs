use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_allocate_static_ip;
mod op_create_bucket;
mod op_create_certificate;
mod op_create_disk;
mod op_create_disk_snapshot;
mod op_create_distribution;
mod op_create_domain;
mod op_create_instance_snapshot;
mod op_create_instances;
mod op_create_load_balancer;
mod op_create_relational_database;
mod op_create_relational_database_snapshot;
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
    matches!(operation, "AllocateStaticIp" | "allocate_static_ip" | "CreateBucket" | "create_bucket" | "CreateCertificate" | "create_certificate" | "CreateDisk" | "create_disk" | "CreateDiskSnapshot" | "create_disk_snapshot" | "CreateDistribution" | "create_distribution" | "CreateDomain" | "create_domain" | "CreateInstanceSnapshot" | "create_instance_snapshot" | "CreateInstances" | "create_instances" | "CreateLoadBalancer" | "create_load_balancer" | "CreateRelationalDatabase" | "create_relational_database" | "CreateRelationalDatabaseSnapshot" | "create_relational_database_snapshot" | "PutAlarm" | "put_alarm")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AllocateStaticIp" | "allocate_static_ip" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_allocate_static_ip::invoke(context, input)); future.await }
        "CreateBucket" | "create_bucket" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bucket::invoke(context, input)); future.await }
        "CreateCertificate" | "create_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_certificate::invoke(context, input)); future.await }
        "CreateDisk" | "create_disk" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_disk::invoke(context, input)); future.await }
        "CreateDiskSnapshot" | "create_disk_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_disk_snapshot::invoke(context, input)); future.await }
        "CreateDistribution" | "create_distribution" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_distribution::invoke(context, input)); future.await }
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateInstanceSnapshot" | "create_instance_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_instance_snapshot::invoke(context, input)); future.await }
        "CreateInstances" | "create_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_instances::invoke(context, input)); future.await }
        "CreateLoadBalancer" | "create_load_balancer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_load_balancer::invoke(context, input)); future.await }
        "CreateRelationalDatabase" | "create_relational_database" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_relational_database::invoke(context, input)); future.await }
        "CreateRelationalDatabaseSnapshot" | "create_relational_database_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_relational_database_snapshot::invoke(context, input)); future.await }
        "PutAlarm" | "put_alarm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_alarm::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lightsail"))),
    }
}
