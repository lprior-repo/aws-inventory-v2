use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lightsail/op_get_alarms.rs"]
mod op_get_alarms;
#[path = "lightsail/op_get_buckets.rs"]
mod op_get_buckets;
#[path = "lightsail/op_get_certificates.rs"]
mod op_get_certificates;
#[path = "lightsail/op_get_container_service_deployments.rs"]
mod op_get_container_service_deployments;
#[path = "lightsail/op_get_container_services.rs"]
mod op_get_container_services;
#[path = "lightsail/op_get_disk.rs"]
mod op_get_disk;
#[path = "lightsail/op_get_disk_snapshot.rs"]
mod op_get_disk_snapshot;
#[path = "lightsail/op_get_disk_snapshots.rs"]
mod op_get_disk_snapshots;
#[path = "lightsail/op_get_disks.rs"]
mod op_get_disks;
#[path = "lightsail/op_get_distributions.rs"]
mod op_get_distributions;
#[path = "lightsail/op_get_domain.rs"]
mod op_get_domain;
#[path = "lightsail/op_get_domains.rs"]
mod op_get_domains;
#[path = "lightsail/op_get_instance.rs"]
mod op_get_instance;
#[path = "lightsail/op_get_instance_snapshot.rs"]
mod op_get_instance_snapshot;
#[path = "lightsail/op_get_instance_snapshots.rs"]
mod op_get_instance_snapshots;
#[path = "lightsail/op_get_instances.rs"]
mod op_get_instances;
#[path = "lightsail/op_get_load_balancer.rs"]
mod op_get_load_balancer;
#[path = "lightsail/op_get_load_balancers.rs"]
mod op_get_load_balancers;
#[path = "lightsail/op_get_relational_database_snapshot.rs"]
mod op_get_relational_database_snapshot;
#[path = "lightsail/op_get_relational_database_snapshots.rs"]
mod op_get_relational_database_snapshots;
#[path = "lightsail/op_get_static_ip.rs"]
mod op_get_static_ip;
#[path = "lightsail/op_get_static_ips.rs"]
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
    match operation {
        "GetAlarms" | "get_alarms" => true,
        "GetBuckets" | "get_buckets" => true,
        "GetCertificates" | "get_certificates" => true,
        "GetContainerServiceDeployments" | "get_container_service_deployments" => true,
        "GetContainerServices" | "get_container_services" => true,
        "GetDisk" | "get_disk" => true,
        "GetDiskSnapshot" | "get_disk_snapshot" => true,
        "GetDiskSnapshots" | "get_disk_snapshots" => true,
        "GetDisks" | "get_disks" => true,
        "GetDistributions" | "get_distributions" => true,
        "GetDomain" | "get_domain" => true,
        "GetDomains" | "get_domains" => true,
        "GetInstance" | "get_instance" => true,
        "GetInstanceSnapshot" | "get_instance_snapshot" => true,
        "GetInstanceSnapshots" | "get_instance_snapshots" => true,
        "GetInstances" | "get_instances" => true,
        "GetLoadBalancer" | "get_load_balancer" => true,
        "GetLoadBalancers" | "get_load_balancers" => true,
        "GetRelationalDatabaseSnapshot" | "get_relational_database_snapshot" => true,
        "GetRelationalDatabaseSnapshots" | "get_relational_database_snapshots" => true,
        "GetStaticIp" | "get_static_ip" => true,
        "GetStaticIps" | "get_static_ips" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAlarms" | "get_alarms" => op_get_alarms::invoke(context, input).await,
        "GetBuckets" | "get_buckets" => op_get_buckets::invoke(context, input).await,
        "GetCertificates" | "get_certificates" => op_get_certificates::invoke(context, input).await,
        "GetContainerServiceDeployments" | "get_container_service_deployments" => op_get_container_service_deployments::invoke(context, input).await,
        "GetContainerServices" | "get_container_services" => op_get_container_services::invoke(context, input).await,
        "GetDisk" | "get_disk" => op_get_disk::invoke(context, input).await,
        "GetDiskSnapshot" | "get_disk_snapshot" => op_get_disk_snapshot::invoke(context, input).await,
        "GetDiskSnapshots" | "get_disk_snapshots" => op_get_disk_snapshots::invoke(context, input).await,
        "GetDisks" | "get_disks" => op_get_disks::invoke(context, input).await,
        "GetDistributions" | "get_distributions" => op_get_distributions::invoke(context, input).await,
        "GetDomain" | "get_domain" => op_get_domain::invoke(context, input).await,
        "GetDomains" | "get_domains" => op_get_domains::invoke(context, input).await,
        "GetInstance" | "get_instance" => op_get_instance::invoke(context, input).await,
        "GetInstanceSnapshot" | "get_instance_snapshot" => op_get_instance_snapshot::invoke(context, input).await,
        "GetInstanceSnapshots" | "get_instance_snapshots" => op_get_instance_snapshots::invoke(context, input).await,
        "GetInstances" | "get_instances" => op_get_instances::invoke(context, input).await,
        "GetLoadBalancer" | "get_load_balancer" => op_get_load_balancer::invoke(context, input).await,
        "GetLoadBalancers" | "get_load_balancers" => op_get_load_balancers::invoke(context, input).await,
        "GetRelationalDatabaseSnapshot" | "get_relational_database_snapshot" => op_get_relational_database_snapshot::invoke(context, input).await,
        "GetRelationalDatabaseSnapshots" | "get_relational_database_snapshots" => op_get_relational_database_snapshots::invoke(context, input).await,
        "GetStaticIp" | "get_static_ip" => op_get_static_ip::invoke(context, input).await,
        "GetStaticIps" | "get_static_ips" => op_get_static_ips::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lightsail"))),
    }
}
