use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_alarms;
mod op_get_buckets;
mod op_get_certificates;
mod op_get_container_service_deployments;
mod op_get_container_services;
mod op_get_disk;
mod op_get_disk_snapshot;
mod op_get_disk_snapshots;
mod op_get_disks;
mod op_get_distributions;
mod op_get_domain;
mod op_get_domains;
mod op_get_instance;
mod op_get_instance_snapshot;
mod op_get_instance_snapshots;
mod op_get_instances;
mod op_get_load_balancer;
mod op_get_load_balancers;
mod op_get_relational_database_snapshot;
mod op_get_relational_database_snapshots;
mod op_get_static_ip;
mod op_get_static_ips;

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
    matches!(operation, "GetAlarms" | "get_alarms" | "GetBuckets" | "get_buckets" | "GetCertificates" | "get_certificates" | "GetContainerServiceDeployments" | "get_container_service_deployments" | "GetContainerServices" | "get_container_services" | "GetDisk" | "get_disk" | "GetDiskSnapshot" | "get_disk_snapshot" | "GetDiskSnapshots" | "get_disk_snapshots" | "GetDisks" | "get_disks" | "GetDistributions" | "get_distributions" | "GetDomain" | "get_domain" | "GetDomains" | "get_domains" | "GetInstance" | "get_instance" | "GetInstanceSnapshot" | "get_instance_snapshot" | "GetInstanceSnapshots" | "get_instance_snapshots" | "GetInstances" | "get_instances" | "GetLoadBalancer" | "get_load_balancer" | "GetLoadBalancers" | "get_load_balancers" | "GetRelationalDatabaseSnapshot" | "get_relational_database_snapshot" | "GetRelationalDatabaseSnapshots" | "get_relational_database_snapshots" | "GetStaticIp" | "get_static_ip" | "GetStaticIps" | "get_static_ips")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAlarms" | "get_alarms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_alarms::invoke(context, input)); future.await }
        "GetBuckets" | "get_buckets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_buckets::invoke(context, input)); future.await }
        "GetCertificates" | "get_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_certificates::invoke(context, input)); future.await }
        "GetContainerServiceDeployments" | "get_container_service_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_container_service_deployments::invoke(context, input)); future.await }
        "GetContainerServices" | "get_container_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_container_services::invoke(context, input)); future.await }
        "GetDisk" | "get_disk" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_disk::invoke(context, input)); future.await }
        "GetDiskSnapshot" | "get_disk_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_disk_snapshot::invoke(context, input)); future.await }
        "GetDiskSnapshots" | "get_disk_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_disk_snapshots::invoke(context, input)); future.await }
        "GetDisks" | "get_disks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_disks::invoke(context, input)); future.await }
        "GetDistributions" | "get_distributions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_distributions::invoke(context, input)); future.await }
        "GetDomain" | "get_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain::invoke(context, input)); future.await }
        "GetDomains" | "get_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domains::invoke(context, input)); future.await }
        "GetInstance" | "get_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_instance::invoke(context, input)); future.await }
        "GetInstanceSnapshot" | "get_instance_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_instance_snapshot::invoke(context, input)); future.await }
        "GetInstanceSnapshots" | "get_instance_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_instance_snapshots::invoke(context, input)); future.await }
        "GetInstances" | "get_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_instances::invoke(context, input)); future.await }
        "GetLoadBalancer" | "get_load_balancer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_load_balancer::invoke(context, input)); future.await }
        "GetLoadBalancers" | "get_load_balancers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_load_balancers::invoke(context, input)); future.await }
        "GetRelationalDatabaseSnapshot" | "get_relational_database_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_relational_database_snapshot::invoke(context, input)); future.await }
        "GetRelationalDatabaseSnapshots" | "get_relational_database_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_relational_database_snapshots::invoke(context, input)); future.await }
        "GetStaticIp" | "get_static_ip" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_static_ip::invoke(context, input)); future.await }
        "GetStaticIps" | "get_static_ips" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_static_ips::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lightsail"))),
    }
}
