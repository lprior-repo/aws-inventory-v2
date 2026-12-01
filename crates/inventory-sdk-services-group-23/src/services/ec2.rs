use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ec2/op_describe_account_attributes.rs"]
mod op_describe_account_attributes;
#[path = "ec2/op_describe_address_transfers.rs"]
mod op_describe_address_transfers;
#[path = "ec2/op_describe_addresses.rs"]
mod op_describe_addresses;
#[path = "ec2/op_describe_addresses_attribute.rs"]
mod op_describe_addresses_attribute;
#[path = "ec2/op_describe_application_status_checks.rs"]
mod op_describe_application_status_checks;
#[path = "ec2/op_describe_bundle_tasks.rs"]
mod op_describe_bundle_tasks;
#[path = "ec2/op_describe_byoip_cidrs.rs"]
mod op_describe_byoip_cidrs;
#[path = "ec2/op_describe_capacity_block_status.rs"]
mod op_describe_capacity_block_status;
#[path = "ec2/op_describe_capacity_blocks.rs"]
mod op_describe_capacity_blocks;
#[path = "ec2/op_describe_capacity_manager_data_exports.rs"]
mod op_describe_capacity_manager_data_exports;
#[path = "ec2/op_describe_capacity_reservation_cancellation_quotes.rs"]
mod op_describe_capacity_reservation_cancellation_quotes;
#[path = "ec2/op_describe_capacity_reservation_date_change_quotes.rs"]
mod op_describe_capacity_reservation_date_change_quotes;
#[path = "ec2/op_describe_capacity_reservation_fleets.rs"]
mod op_describe_capacity_reservation_fleets;
#[path = "ec2/op_describe_capacity_reservation_topology.rs"]
mod op_describe_capacity_reservation_topology;
#[path = "ec2/op_describe_capacity_reservations.rs"]
mod op_describe_capacity_reservations;
#[path = "ec2/op_describe_carrier_gateways.rs"]
mod op_describe_carrier_gateways;
#[path = "ec2/op_describe_classic_link_instances.rs"]
mod op_describe_classic_link_instances;
#[path = "ec2/op_describe_client_vpn_connections.rs"]
mod op_describe_client_vpn_connections;
#[path = "ec2/op_describe_client_vpn_endpoints.rs"]
mod op_describe_client_vpn_endpoints;
#[path = "ec2/op_describe_client_vpn_target_networks.rs"]
mod op_describe_client_vpn_target_networks;
#[path = "ec2/op_describe_coip_pools.rs"]
mod op_describe_coip_pools;
#[path = "ec2/op_describe_customer_gateways.rs"]
mod op_describe_customer_gateways;
#[path = "ec2/op_describe_declarative_policies_reports.rs"]
mod op_describe_declarative_policies_reports;
#[path = "ec2/op_describe_dhcp_options.rs"]
mod op_describe_dhcp_options;
#[path = "ec2/op_describe_egress_only_internet_gateways.rs"]
mod op_describe_egress_only_internet_gateways;
#[path = "ec2/op_describe_elastic_gpus.rs"]
mod op_describe_elastic_gpus;
#[path = "ec2/op_describe_export_image_tasks.rs"]
mod op_describe_export_image_tasks;
#[path = "ec2/op_describe_export_tasks.rs"]
mod op_describe_export_tasks;
#[path = "ec2/op_describe_fast_launch_images.rs"]
mod op_describe_fast_launch_images;
#[path = "ec2/op_describe_fast_snapshot_restores.rs"]
mod op_describe_fast_snapshot_restores;
#[path = "ec2/op_describe_flow_logs.rs"]
mod op_describe_flow_logs;
#[path = "ec2/op_describe_fpga_images.rs"]
mod op_describe_fpga_images;
#[path = "ec2/op_describe_host_reservations.rs"]
mod op_describe_host_reservations;
#[path = "ec2/op_describe_hosts.rs"]
mod op_describe_hosts;
#[path = "ec2/op_describe_iam_instance_profile_associations.rs"]
mod op_describe_iam_instance_profile_associations;
#[path = "ec2/op_describe_id_format.rs"]
mod op_describe_id_format;
#[path = "ec2/op_describe_image_usage_report_entries.rs"]
mod op_describe_image_usage_report_entries;
#[path = "ec2/op_describe_image_usage_reports.rs"]
mod op_describe_image_usage_reports;
#[path = "ec2/op_describe_images.rs"]
mod op_describe_images;
#[path = "ec2/op_describe_instance_connect_endpoints.rs"]
mod op_describe_instance_connect_endpoints;
#[path = "ec2/op_describe_instance_credit_specifications.rs"]
mod op_describe_instance_credit_specifications;
#[path = "ec2/op_describe_instance_event_windows.rs"]
mod op_describe_instance_event_windows;
#[path = "ec2/op_describe_instance_image_metadata.rs"]
mod op_describe_instance_image_metadata;
#[path = "ec2/op_describe_instance_sql_ha_states.rs"]
mod op_describe_instance_sql_ha_states;
#[path = "ec2/op_describe_instance_status.rs"]
mod op_describe_instance_status;
#[path = "ec2/op_describe_instance_topology.rs"]
mod op_describe_instance_topology;
#[path = "ec2/op_describe_instances.rs"]
mod op_describe_instances;
#[path = "ec2/op_describe_internet_gateways.rs"]
mod op_describe_internet_gateways;
#[path = "ec2/op_describe_ipam_byoasn.rs"]
mod op_describe_ipam_byoasn;
#[path = "ec2/op_describe_ipam_internet_registry_associations.rs"]
mod op_describe_ipam_internet_registry_associations;
#[path = "ec2/op_describe_ipam_policies.rs"]
mod op_describe_ipam_policies;
#[path = "ec2/op_describe_ipam_pool_allocations.rs"]
mod op_describe_ipam_pool_allocations;
#[path = "ec2/op_describe_ipam_pools.rs"]
mod op_describe_ipam_pools;
#[path = "ec2/op_describe_ipam_prefix_list_resolver_targets.rs"]
mod op_describe_ipam_prefix_list_resolver_targets;
#[path = "ec2/op_describe_ipam_prefix_list_resolvers.rs"]
mod op_describe_ipam_prefix_list_resolvers;
#[path = "ec2/op_describe_ipam_resource_discoveries.rs"]
mod op_describe_ipam_resource_discoveries;
#[path = "ec2/op_describe_ipam_resource_discovery_associations.rs"]
mod op_describe_ipam_resource_discovery_associations;
#[path = "ec2/op_describe_ipam_scopes.rs"]
mod op_describe_ipam_scopes;
#[path = "ec2/op_describe_ipams.rs"]
mod op_describe_ipams;
#[path = "ec2/op_describe_ipv6_pools.rs"]
mod op_describe_ipv6_pools;
#[path = "ec2/op_describe_key_pairs.rs"]
mod op_describe_key_pairs;
#[path = "ec2/op_describe_launch_templates.rs"]
mod op_describe_launch_templates;
#[path = "ec2/op_describe_local_gateway_route_table_virtual_interface_group_associations.rs"]
mod op_describe_local_gateway_route_table_virtual_interface_group_associations;
#[path = "ec2/op_describe_local_gateway_route_table_vpc_associations.rs"]
mod op_describe_local_gateway_route_table_vpc_associations;
#[path = "ec2/op_describe_local_gateway_route_tables.rs"]
mod op_describe_local_gateway_route_tables;
#[path = "ec2/op_describe_local_gateway_virtual_interface_groups.rs"]
mod op_describe_local_gateway_virtual_interface_groups;
#[path = "ec2/op_describe_local_gateway_virtual_interfaces.rs"]
mod op_describe_local_gateway_virtual_interfaces;
#[path = "ec2/op_describe_local_gateways.rs"]
mod op_describe_local_gateways;
#[path = "ec2/op_describe_locked_snapshots.rs"]
mod op_describe_locked_snapshots;
#[path = "ec2/op_describe_mac_hosts.rs"]
mod op_describe_mac_hosts;
#[path = "ec2/op_describe_mac_modification_tasks.rs"]
mod op_describe_mac_modification_tasks;
#[path = "ec2/op_describe_managed_prefix_lists.rs"]
mod op_describe_managed_prefix_lists;
#[path = "ec2/op_describe_metric_categories.rs"]
mod op_describe_metric_categories;
#[path = "ec2/op_describe_moving_addresses.rs"]
mod op_describe_moving_addresses;
#[path = "ec2/op_describe_nat_gateways.rs"]
mod op_describe_nat_gateways;
#[path = "ec2/op_describe_network_acls.rs"]
mod op_describe_network_acls;
#[path = "ec2/op_describe_network_insights_access_scope_analyses.rs"]
mod op_describe_network_insights_access_scope_analyses;
#[path = "ec2/op_describe_network_insights_access_scopes.rs"]
mod op_describe_network_insights_access_scopes;
#[path = "ec2/op_describe_network_insights_analyses.rs"]
mod op_describe_network_insights_analyses;
#[path = "ec2/op_describe_network_insights_paths.rs"]
mod op_describe_network_insights_paths;
#[path = "ec2/op_describe_network_interface_permissions.rs"]
mod op_describe_network_interface_permissions;
#[path = "ec2/op_describe_network_interfaces.rs"]
mod op_describe_network_interfaces;
#[path = "ec2/op_describe_networking_flex_cost_allocation_policies.rs"]
mod op_describe_networking_flex_cost_allocation_policies;
#[path = "ec2/op_describe_networking_flex_cost_allocation_policy_associations.rs"]
mod op_describe_networking_flex_cost_allocation_policy_associations;
#[path = "ec2/op_describe_outpost_lags.rs"]
mod op_describe_outpost_lags;
#[path = "ec2/op_describe_placement_groups.rs"]
mod op_describe_placement_groups;
#[path = "ec2/op_describe_principal_id_format.rs"]
mod op_describe_principal_id_format;
#[path = "ec2/op_describe_public_ipv4_pools.rs"]
mod op_describe_public_ipv4_pools;
#[path = "ec2/op_describe_regions.rs"]
mod op_describe_regions;
#[path = "ec2/op_describe_replace_root_volume_tasks.rs"]
mod op_describe_replace_root_volume_tasks;
#[path = "ec2/op_describe_reserved_instances.rs"]
mod op_describe_reserved_instances;
#[path = "ec2/op_describe_reserved_instances_listings.rs"]
mod op_describe_reserved_instances_listings;
#[path = "ec2/op_describe_reserved_instances_modifications.rs"]
mod op_describe_reserved_instances_modifications;
#[path = "ec2/op_describe_route_server_endpoints.rs"]
mod op_describe_route_server_endpoints;
#[path = "ec2/op_describe_route_server_peers.rs"]
mod op_describe_route_server_peers;
#[path = "ec2/op_describe_route_servers.rs"]
mod op_describe_route_servers;
#[path = "ec2/op_describe_route_tables.rs"]
mod op_describe_route_tables;
#[path = "ec2/op_describe_scheduled_instances.rs"]
mod op_describe_scheduled_instances;
#[path = "ec2/op_describe_secondary_interfaces.rs"]
mod op_describe_secondary_interfaces;
#[path = "ec2/op_describe_secondary_network_acl_associations.rs"]
mod op_describe_secondary_network_acl_associations;
#[path = "ec2/op_describe_secondary_network_acl_entries.rs"]
mod op_describe_secondary_network_acl_entries;
#[path = "ec2/op_describe_secondary_network_acls.rs"]
mod op_describe_secondary_network_acls;
#[path = "ec2/op_describe_secondary_networks.rs"]
mod op_describe_secondary_networks;
#[path = "ec2/op_describe_secondary_subnets.rs"]
mod op_describe_secondary_subnets;
#[path = "ec2/op_describe_security_group_rules.rs"]
mod op_describe_security_group_rules;
#[path = "ec2/op_describe_security_group_vpc_associations.rs"]
mod op_describe_security_group_vpc_associations;
#[path = "ec2/op_describe_security_groups.rs"]
mod op_describe_security_groups;
#[path = "ec2/op_describe_service_link_virtual_interfaces.rs"]
mod op_describe_service_link_virtual_interfaces;
#[path = "ec2/op_describe_snapshot_tier_status.rs"]
mod op_describe_snapshot_tier_status;
#[path = "ec2/op_describe_snapshots.rs"]
mod op_describe_snapshots;
#[path = "ec2/op_describe_spot_datafeed_subscription.rs"]
mod op_describe_spot_datafeed_subscription;
#[path = "ec2/op_describe_stale_security_groups.rs"]
mod op_describe_stale_security_groups;
#[path = "ec2/op_describe_subnets.rs"]
mod op_describe_subnets;
#[path = "ec2/op_describe_tags.rs"]
mod op_describe_tags;
#[path = "ec2/op_describe_traffic_mirror_filter_rules.rs"]
mod op_describe_traffic_mirror_filter_rules;
#[path = "ec2/op_describe_traffic_mirror_filters.rs"]
mod op_describe_traffic_mirror_filters;
#[path = "ec2/op_describe_traffic_mirror_sessions.rs"]
mod op_describe_traffic_mirror_sessions;
#[path = "ec2/op_describe_traffic_mirror_targets.rs"]
mod op_describe_traffic_mirror_targets;
#[path = "ec2/op_describe_transit_gateway_attachments.rs"]
mod op_describe_transit_gateway_attachments;
#[path = "ec2/op_describe_transit_gateway_connect_peers.rs"]
mod op_describe_transit_gateway_connect_peers;
#[path = "ec2/op_describe_transit_gateway_connects.rs"]
mod op_describe_transit_gateway_connects;
#[path = "ec2/op_describe_transit_gateway_metering_policies.rs"]
mod op_describe_transit_gateway_metering_policies;
#[path = "ec2/op_describe_transit_gateway_multicast_domains.rs"]
mod op_describe_transit_gateway_multicast_domains;
#[path = "ec2/op_describe_transit_gateway_network_function_attachments.rs"]
mod op_describe_transit_gateway_network_function_attachments;
#[path = "ec2/op_describe_transit_gateway_peering_attachments.rs"]
mod op_describe_transit_gateway_peering_attachments;
#[path = "ec2/op_describe_transit_gateway_policy_tables.rs"]
mod op_describe_transit_gateway_policy_tables;
#[path = "ec2/op_describe_transit_gateway_route_table_announcements.rs"]
mod op_describe_transit_gateway_route_table_announcements;
#[path = "ec2/op_describe_transit_gateway_route_tables.rs"]
mod op_describe_transit_gateway_route_tables;
#[path = "ec2/op_describe_transit_gateway_vpc_attachments.rs"]
mod op_describe_transit_gateway_vpc_attachments;
#[path = "ec2/op_describe_transit_gateways.rs"]
mod op_describe_transit_gateways;
#[path = "ec2/op_describe_trunk_interface_associations.rs"]
mod op_describe_trunk_interface_associations;
#[path = "ec2/op_describe_verified_access_endpoints.rs"]
mod op_describe_verified_access_endpoints;
#[path = "ec2/op_describe_verified_access_groups.rs"]
mod op_describe_verified_access_groups;
#[path = "ec2/op_describe_verified_access_instance_logging_configurations.rs"]
mod op_describe_verified_access_instance_logging_configurations;
#[path = "ec2/op_describe_verified_access_instances.rs"]
mod op_describe_verified_access_instances;
#[path = "ec2/op_describe_verified_access_trust_providers.rs"]
mod op_describe_verified_access_trust_providers;
#[path = "ec2/op_describe_virtual_edge_network_gateway_allowed_advertisements.rs"]
mod op_describe_virtual_edge_network_gateway_allowed_advertisements;
#[path = "ec2/op_describe_virtual_edge_network_gateway_route_table_associations.rs"]
mod op_describe_virtual_edge_network_gateway_route_table_associations;
#[path = "ec2/op_describe_virtual_edge_network_gateway_route_table_fib.rs"]
mod op_describe_virtual_edge_network_gateway_route_table_fib;
#[path = "ec2/op_describe_virtual_edge_network_gateway_route_table_rib.rs"]
mod op_describe_virtual_edge_network_gateway_route_table_rib;
#[path = "ec2/op_describe_virtual_edge_network_gateway_route_tables.rs"]
mod op_describe_virtual_edge_network_gateway_route_tables;
#[path = "ec2/op_describe_virtual_edge_network_gateway_routes.rs"]
mod op_describe_virtual_edge_network_gateway_routes;
#[path = "ec2/op_describe_virtual_edge_network_gateways.rs"]
mod op_describe_virtual_edge_network_gateways;
#[path = "ec2/op_describe_virtual_edge_network_route_server_peers.rs"]
mod op_describe_virtual_edge_network_route_server_peers;
#[path = "ec2/op_describe_volume_status.rs"]
mod op_describe_volume_status;
#[path = "ec2/op_describe_volumes.rs"]
mod op_describe_volumes;
#[path = "ec2/op_describe_volumes_modifications.rs"]
mod op_describe_volumes_modifications;
#[path = "ec2/op_describe_vpc_block_public_access_exclusions.rs"]
mod op_describe_vpc_block_public_access_exclusions;
#[path = "ec2/op_describe_vpc_block_public_access_options.rs"]
mod op_describe_vpc_block_public_access_options;
#[path = "ec2/op_describe_vpc_classic_link.rs"]
mod op_describe_vpc_classic_link;
#[path = "ec2/op_describe_vpc_classic_link_dns_support.rs"]
mod op_describe_vpc_classic_link_dns_support;
#[path = "ec2/op_describe_vpc_encryption_controls.rs"]
mod op_describe_vpc_encryption_controls;
#[path = "ec2/op_describe_vpc_endpoint_associations.rs"]
mod op_describe_vpc_endpoint_associations;
#[path = "ec2/op_describe_vpc_endpoint_connection_notifications.rs"]
mod op_describe_vpc_endpoint_connection_notifications;
#[path = "ec2/op_describe_vpc_endpoint_connections.rs"]
mod op_describe_vpc_endpoint_connections;
#[path = "ec2/op_describe_vpc_endpoint_service_configurations.rs"]
mod op_describe_vpc_endpoint_service_configurations;
#[path = "ec2/op_describe_vpc_endpoint_service_permissions.rs"]
mod op_describe_vpc_endpoint_service_permissions;
#[path = "ec2/op_describe_vpc_endpoints.rs"]
mod op_describe_vpc_endpoints;
#[path = "ec2/op_describe_vpc_peering_connections.rs"]
mod op_describe_vpc_peering_connections;
#[path = "ec2/op_describe_vpcs.rs"]
mod op_describe_vpcs;
#[path = "ec2/op_describe_vpn_concentrators.rs"]
mod op_describe_vpn_concentrators;
#[path = "ec2/op_describe_vpn_connections.rs"]
mod op_describe_vpn_connections;
#[path = "ec2/op_describe_vpn_gateways.rs"]
mod op_describe_vpn_gateways;
#[path = "ec2/op_get_associated_ipv6_pool_cidrs.rs"]
mod op_get_associated_ipv6_pool_cidrs;
#[path = "ec2/op_get_client_vpn_endpoint_authorization_policy.rs"]
mod op_get_client_vpn_endpoint_authorization_policy;
#[path = "ec2/op_get_declarative_policies_report_summary.rs"]
mod op_get_declarative_policies_report_summary;
#[path = "ec2/op_get_groups_for_capacity_reservation.rs"]
mod op_get_groups_for_capacity_reservation;
#[path = "ec2/op_get_ipam_pool_allocations.rs"]
mod op_get_ipam_pool_allocations;
#[path = "ec2/op_get_ipam_pool_cidrs.rs"]
mod op_get_ipam_pool_cidrs;
#[path = "ec2/op_get_ipam_resource_cidrs.rs"]
mod op_get_ipam_resource_cidrs;
#[path = "ec2/op_get_network_insights_access_scope_analysis_findings.rs"]
mod op_get_network_insights_access_scope_analysis_findings;
#[path = "ec2/op_get_network_insights_access_scope_content.rs"]
mod op_get_network_insights_access_scope_content;
#[path = "ec2/op_get_networking_flex_cost_allocation_policy_versions.rs"]
mod op_get_networking_flex_cost_allocation_policy_versions;
#[path = "ec2/op_get_route_server_associations.rs"]
mod op_get_route_server_associations;
#[path = "ec2/op_get_route_server_propagations.rs"]
mod op_get_route_server_propagations;
#[path = "ec2/op_get_security_groups_for_vpc.rs"]
mod op_get_security_groups_for_vpc;
#[path = "ec2/op_get_transit_gateway_attachment_nat_configuration.rs"]
mod op_get_transit_gateway_attachment_nat_configuration;
#[path = "ec2/op_get_transit_gateway_attachment_propagations.rs"]
mod op_get_transit_gateway_attachment_propagations;
#[path = "ec2/op_get_transit_gateway_policy_table_associations.rs"]
mod op_get_transit_gateway_policy_table_associations;
#[path = "ec2/op_get_transit_gateway_prefix_list_references.rs"]
mod op_get_transit_gateway_prefix_list_references;
#[path = "ec2/op_get_transit_gateway_route_table_associations.rs"]
mod op_get_transit_gateway_route_table_associations;
#[path = "ec2/op_get_vpc_resources_blocking_encryption_enforcement.rs"]
mod op_get_vpc_resources_blocking_encryption_enforcement;
#[path = "ec2/op_list_images_in_recycle_bin.rs"]
mod op_list_images_in_recycle_bin;
#[path = "ec2/op_list_snapshots_in_recycle_bin.rs"]
mod op_list_snapshots_in_recycle_bin;
#[path = "ec2/op_list_volumes_in_recycle_bin.rs"]
mod op_list_volumes_in_recycle_bin;

fn client(context: &Context) -> Result<aws_sdk_ec2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ec2::Client>("aws_sdk_ec2", context.max_body_bytes(), || {
        let config = aws_sdk_ec2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ec2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => true,
        "DescribeAddressTransfers" | "describe_address_transfers" => true,
        "DescribeAddresses" | "describe_addresses" => true,
        "DescribeAddressesAttribute" | "describe_addresses_attribute" => true,
        "DescribeApplicationStatusChecks" | "describe_application_status_checks" => true,
        "DescribeBundleTasks" | "describe_bundle_tasks" => true,
        "DescribeByoipCidrs" | "describe_byoip_cidrs" => true,
        "DescribeCapacityBlockStatus" | "describe_capacity_block_status" => true,
        "DescribeCapacityBlocks" | "describe_capacity_blocks" => true,
        "DescribeCapacityManagerDataExports" | "describe_capacity_manager_data_exports" => true,
        "DescribeCapacityReservationCancellationQuotes" | "describe_capacity_reservation_cancellation_quotes" => true,
        "DescribeCapacityReservationDateChangeQuotes" | "describe_capacity_reservation_date_change_quotes" => true,
        "DescribeCapacityReservationFleets" | "describe_capacity_reservation_fleets" => true,
        "DescribeCapacityReservationTopology" | "describe_capacity_reservation_topology" => true,
        "DescribeCapacityReservations" | "describe_capacity_reservations" => true,
        "DescribeCarrierGateways" | "describe_carrier_gateways" => true,
        "DescribeClassicLinkInstances" | "describe_classic_link_instances" => true,
        "DescribeClientVpnConnections" | "describe_client_vpn_connections" => true,
        "DescribeClientVpnEndpoints" | "describe_client_vpn_endpoints" => true,
        "DescribeClientVpnTargetNetworks" | "describe_client_vpn_target_networks" => true,
        "DescribeCoipPools" | "describe_coip_pools" => true,
        "DescribeCustomerGateways" | "describe_customer_gateways" => true,
        "DescribeDeclarativePoliciesReports" | "describe_declarative_policies_reports" => true,
        "DescribeDhcpOptions" | "describe_dhcp_options" => true,
        "DescribeEgressOnlyInternetGateways" | "describe_egress_only_internet_gateways" => true,
        "DescribeElasticGpus" | "describe_elastic_gpus" => true,
        "DescribeExportImageTasks" | "describe_export_image_tasks" => true,
        "DescribeExportTasks" | "describe_export_tasks" => true,
        "DescribeFastLaunchImages" | "describe_fast_launch_images" => true,
        "DescribeFastSnapshotRestores" | "describe_fast_snapshot_restores" => true,
        "DescribeFlowLogs" | "describe_flow_logs" => true,
        "DescribeFpgaImages" | "describe_fpga_images" => true,
        "DescribeHostReservations" | "describe_host_reservations" => true,
        "DescribeHosts" | "describe_hosts" => true,
        "DescribeIamInstanceProfileAssociations" | "describe_iam_instance_profile_associations" => true,
        "DescribeIdFormat" | "describe_id_format" => true,
        "DescribeImageUsageReportEntries" | "describe_image_usage_report_entries" => true,
        "DescribeImageUsageReports" | "describe_image_usage_reports" => true,
        "DescribeImages" | "describe_images" => true,
        "DescribeInstanceConnectEndpoints" | "describe_instance_connect_endpoints" => true,
        "DescribeInstanceCreditSpecifications" | "describe_instance_credit_specifications" => true,
        "DescribeInstanceEventWindows" | "describe_instance_event_windows" => true,
        "DescribeInstanceImageMetadata" | "describe_instance_image_metadata" => true,
        "DescribeInstanceSqlHaStates" | "describe_instance_sql_ha_states" => true,
        "DescribeInstanceStatus" | "describe_instance_status" => true,
        "DescribeInstanceTopology" | "describe_instance_topology" => true,
        "DescribeInstances" | "describe_instances" => true,
        "DescribeInternetGateways" | "describe_internet_gateways" => true,
        "DescribeIpamByoasn" | "describe_ipam_byoasn" => true,
        "DescribeIpamInternetRegistryAssociations" | "describe_ipam_internet_registry_associations" => true,
        "DescribeIpamPolicies" | "describe_ipam_policies" => true,
        "DescribeIpamPoolAllocations" | "describe_ipam_pool_allocations" => true,
        "DescribeIpamPools" | "describe_ipam_pools" => true,
        "DescribeIpamPrefixListResolverTargets" | "describe_ipam_prefix_list_resolver_targets" => true,
        "DescribeIpamPrefixListResolvers" | "describe_ipam_prefix_list_resolvers" => true,
        "DescribeIpamResourceDiscoveries" | "describe_ipam_resource_discoveries" => true,
        "DescribeIpamResourceDiscoveryAssociations" | "describe_ipam_resource_discovery_associations" => true,
        "DescribeIpamScopes" | "describe_ipam_scopes" => true,
        "DescribeIpams" | "describe_ipams" => true,
        "DescribeIpv6Pools" | "describe_ipv6_pools" => true,
        "DescribeKeyPairs" | "describe_key_pairs" => true,
        "DescribeLaunchTemplates" | "describe_launch_templates" => true,
        "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" | "describe_local_gateway_route_table_virtual_interface_group_associations" => true,
        "DescribeLocalGatewayRouteTableVpcAssociations" | "describe_local_gateway_route_table_vpc_associations" => true,
        "DescribeLocalGatewayRouteTables" | "describe_local_gateway_route_tables" => true,
        "DescribeLocalGatewayVirtualInterfaceGroups" | "describe_local_gateway_virtual_interface_groups" => true,
        "DescribeLocalGatewayVirtualInterfaces" | "describe_local_gateway_virtual_interfaces" => true,
        "DescribeLocalGateways" | "describe_local_gateways" => true,
        "DescribeLockedSnapshots" | "describe_locked_snapshots" => true,
        "DescribeMacHosts" | "describe_mac_hosts" => true,
        "DescribeMacModificationTasks" | "describe_mac_modification_tasks" => true,
        "DescribeManagedPrefixLists" | "describe_managed_prefix_lists" => true,
        "DescribeMetricCategories" | "describe_metric_categories" => true,
        "DescribeMovingAddresses" | "describe_moving_addresses" => true,
        "DescribeNatGateways" | "describe_nat_gateways" => true,
        "DescribeNetworkAcls" | "describe_network_acls" => true,
        "DescribeNetworkInsightsAccessScopeAnalyses" | "describe_network_insights_access_scope_analyses" => true,
        "DescribeNetworkInsightsAccessScopes" | "describe_network_insights_access_scopes" => true,
        "DescribeNetworkInsightsAnalyses" | "describe_network_insights_analyses" => true,
        "DescribeNetworkInsightsPaths" | "describe_network_insights_paths" => true,
        "DescribeNetworkInterfacePermissions" | "describe_network_interface_permissions" => true,
        "DescribeNetworkInterfaces" | "describe_network_interfaces" => true,
        "DescribeNetworkingFlexCostAllocationPolicies" | "describe_networking_flex_cost_allocation_policies" => true,
        "DescribeNetworkingFlexCostAllocationPolicyAssociations" | "describe_networking_flex_cost_allocation_policy_associations" => true,
        "DescribeOutpostLags" | "describe_outpost_lags" => true,
        "DescribePlacementGroups" | "describe_placement_groups" => true,
        "DescribePrincipalIdFormat" | "describe_principal_id_format" => true,
        "DescribePublicIpv4Pools" | "describe_public_ipv4_pools" => true,
        "DescribeRegions" | "describe_regions" => true,
        "DescribeReplaceRootVolumeTasks" | "describe_replace_root_volume_tasks" => true,
        "DescribeReservedInstances" | "describe_reserved_instances" => true,
        "DescribeReservedInstancesListings" | "describe_reserved_instances_listings" => true,
        "DescribeReservedInstancesModifications" | "describe_reserved_instances_modifications" => true,
        "DescribeRouteServerEndpoints" | "describe_route_server_endpoints" => true,
        "DescribeRouteServerPeers" | "describe_route_server_peers" => true,
        "DescribeRouteServers" | "describe_route_servers" => true,
        "DescribeRouteTables" | "describe_route_tables" => true,
        "DescribeScheduledInstances" | "describe_scheduled_instances" => true,
        "DescribeSecondaryInterfaces" | "describe_secondary_interfaces" => true,
        "DescribeSecondaryNetworkAclAssociations" | "describe_secondary_network_acl_associations" => true,
        "DescribeSecondaryNetworkAclEntries" | "describe_secondary_network_acl_entries" => true,
        "DescribeSecondaryNetworkAcls" | "describe_secondary_network_acls" => true,
        "DescribeSecondaryNetworks" | "describe_secondary_networks" => true,
        "DescribeSecondarySubnets" | "describe_secondary_subnets" => true,
        "DescribeSecurityGroupRules" | "describe_security_group_rules" => true,
        "DescribeSecurityGroupVpcAssociations" | "describe_security_group_vpc_associations" => true,
        "DescribeSecurityGroups" | "describe_security_groups" => true,
        "DescribeServiceLinkVirtualInterfaces" | "describe_service_link_virtual_interfaces" => true,
        "DescribeSnapshotTierStatus" | "describe_snapshot_tier_status" => true,
        "DescribeSnapshots" | "describe_snapshots" => true,
        "DescribeSpotDatafeedSubscription" | "describe_spot_datafeed_subscription" => true,
        "DescribeStaleSecurityGroups" | "describe_stale_security_groups" => true,
        "DescribeSubnets" | "describe_subnets" => true,
        "DescribeTags" | "describe_tags" => true,
        "DescribeTrafficMirrorFilterRules" | "describe_traffic_mirror_filter_rules" => true,
        "DescribeTrafficMirrorFilters" | "describe_traffic_mirror_filters" => true,
        "DescribeTrafficMirrorSessions" | "describe_traffic_mirror_sessions" => true,
        "DescribeTrafficMirrorTargets" | "describe_traffic_mirror_targets" => true,
        "DescribeTransitGatewayAttachments" | "describe_transit_gateway_attachments" => true,
        "DescribeTransitGatewayConnectPeers" | "describe_transit_gateway_connect_peers" => true,
        "DescribeTransitGatewayConnects" | "describe_transit_gateway_connects" => true,
        "DescribeTransitGatewayMeteringPolicies" | "describe_transit_gateway_metering_policies" => true,
        "DescribeTransitGatewayMulticastDomains" | "describe_transit_gateway_multicast_domains" => true,
        "DescribeTransitGatewayNetworkFunctionAttachments" | "describe_transit_gateway_network_function_attachments" => true,
        "DescribeTransitGatewayPeeringAttachments" | "describe_transit_gateway_peering_attachments" => true,
        "DescribeTransitGatewayPolicyTables" | "describe_transit_gateway_policy_tables" => true,
        "DescribeTransitGatewayRouteTableAnnouncements" | "describe_transit_gateway_route_table_announcements" => true,
        "DescribeTransitGatewayRouteTables" | "describe_transit_gateway_route_tables" => true,
        "DescribeTransitGatewayVpcAttachments" | "describe_transit_gateway_vpc_attachments" => true,
        "DescribeTransitGateways" | "describe_transit_gateways" => true,
        "DescribeTrunkInterfaceAssociations" | "describe_trunk_interface_associations" => true,
        "DescribeVerifiedAccessEndpoints" | "describe_verified_access_endpoints" => true,
        "DescribeVerifiedAccessGroups" | "describe_verified_access_groups" => true,
        "DescribeVerifiedAccessInstanceLoggingConfigurations" | "describe_verified_access_instance_logging_configurations" => true,
        "DescribeVerifiedAccessInstances" | "describe_verified_access_instances" => true,
        "DescribeVerifiedAccessTrustProviders" | "describe_verified_access_trust_providers" => true,
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements" | "describe_virtual_edge_network_gateway_allowed_advertisements" => true,
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations" | "describe_virtual_edge_network_gateway_route_table_associations" => true,
        "DescribeVirtualEdgeNetworkGatewayRouteTableFib" | "describe_virtual_edge_network_gateway_route_table_fib" => true,
        "DescribeVirtualEdgeNetworkGatewayRouteTableRib" | "describe_virtual_edge_network_gateway_route_table_rib" => true,
        "DescribeVirtualEdgeNetworkGatewayRouteTables" | "describe_virtual_edge_network_gateway_route_tables" => true,
        "DescribeVirtualEdgeNetworkGatewayRoutes" | "describe_virtual_edge_network_gateway_routes" => true,
        "DescribeVirtualEdgeNetworkGateways" | "describe_virtual_edge_network_gateways" => true,
        "DescribeVirtualEdgeNetworkRouteServerPeers" | "describe_virtual_edge_network_route_server_peers" => true,
        "DescribeVolumeStatus" | "describe_volume_status" => true,
        "DescribeVolumes" | "describe_volumes" => true,
        "DescribeVolumesModifications" | "describe_volumes_modifications" => true,
        "DescribeVpcBlockPublicAccessExclusions" | "describe_vpc_block_public_access_exclusions" => true,
        "DescribeVpcBlockPublicAccessOptions" | "describe_vpc_block_public_access_options" => true,
        "DescribeVpcClassicLink" | "describe_vpc_classic_link" => true,
        "DescribeVpcClassicLinkDnsSupport" | "describe_vpc_classic_link_dns_support" => true,
        "DescribeVpcEncryptionControls" | "describe_vpc_encryption_controls" => true,
        "DescribeVpcEndpointAssociations" | "describe_vpc_endpoint_associations" => true,
        "DescribeVpcEndpointConnectionNotifications" | "describe_vpc_endpoint_connection_notifications" => true,
        "DescribeVpcEndpointConnections" | "describe_vpc_endpoint_connections" => true,
        "DescribeVpcEndpointServiceConfigurations" | "describe_vpc_endpoint_service_configurations" => true,
        "DescribeVpcEndpointServicePermissions" | "describe_vpc_endpoint_service_permissions" => true,
        "DescribeVpcEndpoints" | "describe_vpc_endpoints" => true,
        "DescribeVpcPeeringConnections" | "describe_vpc_peering_connections" => true,
        "DescribeVpcs" | "describe_vpcs" => true,
        "DescribeVpnConcentrators" | "describe_vpn_concentrators" => true,
        "DescribeVpnConnections" | "describe_vpn_connections" => true,
        "DescribeVpnGateways" | "describe_vpn_gateways" => true,
        "GetAssociatedIpv6PoolCidrs" | "get_associated_ipv6_pool_cidrs" => true,
        "GetClientVpnEndpointAuthorizationPolicy" | "get_client_vpn_endpoint_authorization_policy" => true,
        "GetDeclarativePoliciesReportSummary" | "get_declarative_policies_report_summary" => true,
        "GetGroupsForCapacityReservation" | "get_groups_for_capacity_reservation" => true,
        "GetIpamPoolAllocations" | "get_ipam_pool_allocations" => true,
        "GetIpamPoolCidrs" | "get_ipam_pool_cidrs" => true,
        "GetIpamResourceCidrs" | "get_ipam_resource_cidrs" => true,
        "GetNetworkInsightsAccessScopeAnalysisFindings" | "get_network_insights_access_scope_analysis_findings" => true,
        "GetNetworkInsightsAccessScopeContent" | "get_network_insights_access_scope_content" => true,
        "GetNetworkingFlexCostAllocationPolicyVersions" | "get_networking_flex_cost_allocation_policy_versions" => true,
        "GetRouteServerAssociations" | "get_route_server_associations" => true,
        "GetRouteServerPropagations" | "get_route_server_propagations" => true,
        "GetSecurityGroupsForVpc" | "get_security_groups_for_vpc" => true,
        "GetTransitGatewayAttachmentNatConfiguration" | "get_transit_gateway_attachment_nat_configuration" => true,
        "GetTransitGatewayAttachmentPropagations" | "get_transit_gateway_attachment_propagations" => true,
        "GetTransitGatewayPolicyTableAssociations" | "get_transit_gateway_policy_table_associations" => true,
        "GetTransitGatewayPrefixListReferences" | "get_transit_gateway_prefix_list_references" => true,
        "GetTransitGatewayRouteTableAssociations" | "get_transit_gateway_route_table_associations" => true,
        "GetVpcResourcesBlockingEncryptionEnforcement" | "get_vpc_resources_blocking_encryption_enforcement" => true,
        "ListImagesInRecycleBin" | "list_images_in_recycle_bin" => true,
        "ListSnapshotsInRecycleBin" | "list_snapshots_in_recycle_bin" => true,
        "ListVolumesInRecycleBin" | "list_volumes_in_recycle_bin" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => op_describe_account_attributes::invoke(context, input).await,
        "DescribeAddressTransfers" | "describe_address_transfers" => op_describe_address_transfers::invoke(context, input).await,
        "DescribeAddresses" | "describe_addresses" => op_describe_addresses::invoke(context, input).await,
        "DescribeAddressesAttribute" | "describe_addresses_attribute" => op_describe_addresses_attribute::invoke(context, input).await,
        "DescribeApplicationStatusChecks" | "describe_application_status_checks" => op_describe_application_status_checks::invoke(context, input).await,
        "DescribeBundleTasks" | "describe_bundle_tasks" => op_describe_bundle_tasks::invoke(context, input).await,
        "DescribeByoipCidrs" | "describe_byoip_cidrs" => op_describe_byoip_cidrs::invoke(context, input).await,
        "DescribeCapacityBlockStatus" | "describe_capacity_block_status" => op_describe_capacity_block_status::invoke(context, input).await,
        "DescribeCapacityBlocks" | "describe_capacity_blocks" => op_describe_capacity_blocks::invoke(context, input).await,
        "DescribeCapacityManagerDataExports" | "describe_capacity_manager_data_exports" => op_describe_capacity_manager_data_exports::invoke(context, input).await,
        "DescribeCapacityReservationCancellationQuotes" | "describe_capacity_reservation_cancellation_quotes" => op_describe_capacity_reservation_cancellation_quotes::invoke(context, input).await,
        "DescribeCapacityReservationDateChangeQuotes" | "describe_capacity_reservation_date_change_quotes" => op_describe_capacity_reservation_date_change_quotes::invoke(context, input).await,
        "DescribeCapacityReservationFleets" | "describe_capacity_reservation_fleets" => op_describe_capacity_reservation_fleets::invoke(context, input).await,
        "DescribeCapacityReservationTopology" | "describe_capacity_reservation_topology" => op_describe_capacity_reservation_topology::invoke(context, input).await,
        "DescribeCapacityReservations" | "describe_capacity_reservations" => op_describe_capacity_reservations::invoke(context, input).await,
        "DescribeCarrierGateways" | "describe_carrier_gateways" => op_describe_carrier_gateways::invoke(context, input).await,
        "DescribeClassicLinkInstances" | "describe_classic_link_instances" => op_describe_classic_link_instances::invoke(context, input).await,
        "DescribeClientVpnConnections" | "describe_client_vpn_connections" => op_describe_client_vpn_connections::invoke(context, input).await,
        "DescribeClientVpnEndpoints" | "describe_client_vpn_endpoints" => op_describe_client_vpn_endpoints::invoke(context, input).await,
        "DescribeClientVpnTargetNetworks" | "describe_client_vpn_target_networks" => op_describe_client_vpn_target_networks::invoke(context, input).await,
        "DescribeCoipPools" | "describe_coip_pools" => op_describe_coip_pools::invoke(context, input).await,
        "DescribeCustomerGateways" | "describe_customer_gateways" => op_describe_customer_gateways::invoke(context, input).await,
        "DescribeDeclarativePoliciesReports" | "describe_declarative_policies_reports" => op_describe_declarative_policies_reports::invoke(context, input).await,
        "DescribeDhcpOptions" | "describe_dhcp_options" => op_describe_dhcp_options::invoke(context, input).await,
        "DescribeEgressOnlyInternetGateways" | "describe_egress_only_internet_gateways" => op_describe_egress_only_internet_gateways::invoke(context, input).await,
        "DescribeElasticGpus" | "describe_elastic_gpus" => op_describe_elastic_gpus::invoke(context, input).await,
        "DescribeExportImageTasks" | "describe_export_image_tasks" => op_describe_export_image_tasks::invoke(context, input).await,
        "DescribeExportTasks" | "describe_export_tasks" => op_describe_export_tasks::invoke(context, input).await,
        "DescribeFastLaunchImages" | "describe_fast_launch_images" => op_describe_fast_launch_images::invoke(context, input).await,
        "DescribeFastSnapshotRestores" | "describe_fast_snapshot_restores" => op_describe_fast_snapshot_restores::invoke(context, input).await,
        "DescribeFlowLogs" | "describe_flow_logs" => op_describe_flow_logs::invoke(context, input).await,
        "DescribeFpgaImages" | "describe_fpga_images" => op_describe_fpga_images::invoke(context, input).await,
        "DescribeHostReservations" | "describe_host_reservations" => op_describe_host_reservations::invoke(context, input).await,
        "DescribeHosts" | "describe_hosts" => op_describe_hosts::invoke(context, input).await,
        "DescribeIamInstanceProfileAssociations" | "describe_iam_instance_profile_associations" => op_describe_iam_instance_profile_associations::invoke(context, input).await,
        "DescribeIdFormat" | "describe_id_format" => op_describe_id_format::invoke(context, input).await,
        "DescribeImageUsageReportEntries" | "describe_image_usage_report_entries" => op_describe_image_usage_report_entries::invoke(context, input).await,
        "DescribeImageUsageReports" | "describe_image_usage_reports" => op_describe_image_usage_reports::invoke(context, input).await,
        "DescribeImages" | "describe_images" => op_describe_images::invoke(context, input).await,
        "DescribeInstanceConnectEndpoints" | "describe_instance_connect_endpoints" => op_describe_instance_connect_endpoints::invoke(context, input).await,
        "DescribeInstanceCreditSpecifications" | "describe_instance_credit_specifications" => op_describe_instance_credit_specifications::invoke(context, input).await,
        "DescribeInstanceEventWindows" | "describe_instance_event_windows" => op_describe_instance_event_windows::invoke(context, input).await,
        "DescribeInstanceImageMetadata" | "describe_instance_image_metadata" => op_describe_instance_image_metadata::invoke(context, input).await,
        "DescribeInstanceSqlHaStates" | "describe_instance_sql_ha_states" => op_describe_instance_sql_ha_states::invoke(context, input).await,
        "DescribeInstanceStatus" | "describe_instance_status" => op_describe_instance_status::invoke(context, input).await,
        "DescribeInstanceTopology" | "describe_instance_topology" => op_describe_instance_topology::invoke(context, input).await,
        "DescribeInstances" | "describe_instances" => op_describe_instances::invoke(context, input).await,
        "DescribeInternetGateways" | "describe_internet_gateways" => op_describe_internet_gateways::invoke(context, input).await,
        "DescribeIpamByoasn" | "describe_ipam_byoasn" => op_describe_ipam_byoasn::invoke(context, input).await,
        "DescribeIpamInternetRegistryAssociations" | "describe_ipam_internet_registry_associations" => op_describe_ipam_internet_registry_associations::invoke(context, input).await,
        "DescribeIpamPolicies" | "describe_ipam_policies" => op_describe_ipam_policies::invoke(context, input).await,
        "DescribeIpamPoolAllocations" | "describe_ipam_pool_allocations" => op_describe_ipam_pool_allocations::invoke(context, input).await,
        "DescribeIpamPools" | "describe_ipam_pools" => op_describe_ipam_pools::invoke(context, input).await,
        "DescribeIpamPrefixListResolverTargets" | "describe_ipam_prefix_list_resolver_targets" => op_describe_ipam_prefix_list_resolver_targets::invoke(context, input).await,
        "DescribeIpamPrefixListResolvers" | "describe_ipam_prefix_list_resolvers" => op_describe_ipam_prefix_list_resolvers::invoke(context, input).await,
        "DescribeIpamResourceDiscoveries" | "describe_ipam_resource_discoveries" => op_describe_ipam_resource_discoveries::invoke(context, input).await,
        "DescribeIpamResourceDiscoveryAssociations" | "describe_ipam_resource_discovery_associations" => op_describe_ipam_resource_discovery_associations::invoke(context, input).await,
        "DescribeIpamScopes" | "describe_ipam_scopes" => op_describe_ipam_scopes::invoke(context, input).await,
        "DescribeIpams" | "describe_ipams" => op_describe_ipams::invoke(context, input).await,
        "DescribeIpv6Pools" | "describe_ipv6_pools" => op_describe_ipv6_pools::invoke(context, input).await,
        "DescribeKeyPairs" | "describe_key_pairs" => op_describe_key_pairs::invoke(context, input).await,
        "DescribeLaunchTemplates" | "describe_launch_templates" => op_describe_launch_templates::invoke(context, input).await,
        "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" | "describe_local_gateway_route_table_virtual_interface_group_associations" => op_describe_local_gateway_route_table_virtual_interface_group_associations::invoke(context, input).await,
        "DescribeLocalGatewayRouteTableVpcAssociations" | "describe_local_gateway_route_table_vpc_associations" => op_describe_local_gateway_route_table_vpc_associations::invoke(context, input).await,
        "DescribeLocalGatewayRouteTables" | "describe_local_gateway_route_tables" => op_describe_local_gateway_route_tables::invoke(context, input).await,
        "DescribeLocalGatewayVirtualInterfaceGroups" | "describe_local_gateway_virtual_interface_groups" => op_describe_local_gateway_virtual_interface_groups::invoke(context, input).await,
        "DescribeLocalGatewayVirtualInterfaces" | "describe_local_gateway_virtual_interfaces" => op_describe_local_gateway_virtual_interfaces::invoke(context, input).await,
        "DescribeLocalGateways" | "describe_local_gateways" => op_describe_local_gateways::invoke(context, input).await,
        "DescribeLockedSnapshots" | "describe_locked_snapshots" => op_describe_locked_snapshots::invoke(context, input).await,
        "DescribeMacHosts" | "describe_mac_hosts" => op_describe_mac_hosts::invoke(context, input).await,
        "DescribeMacModificationTasks" | "describe_mac_modification_tasks" => op_describe_mac_modification_tasks::invoke(context, input).await,
        "DescribeManagedPrefixLists" | "describe_managed_prefix_lists" => op_describe_managed_prefix_lists::invoke(context, input).await,
        "DescribeMetricCategories" | "describe_metric_categories" => op_describe_metric_categories::invoke(context, input).await,
        "DescribeMovingAddresses" | "describe_moving_addresses" => op_describe_moving_addresses::invoke(context, input).await,
        "DescribeNatGateways" | "describe_nat_gateways" => op_describe_nat_gateways::invoke(context, input).await,
        "DescribeNetworkAcls" | "describe_network_acls" => op_describe_network_acls::invoke(context, input).await,
        "DescribeNetworkInsightsAccessScopeAnalyses" | "describe_network_insights_access_scope_analyses" => op_describe_network_insights_access_scope_analyses::invoke(context, input).await,
        "DescribeNetworkInsightsAccessScopes" | "describe_network_insights_access_scopes" => op_describe_network_insights_access_scopes::invoke(context, input).await,
        "DescribeNetworkInsightsAnalyses" | "describe_network_insights_analyses" => op_describe_network_insights_analyses::invoke(context, input).await,
        "DescribeNetworkInsightsPaths" | "describe_network_insights_paths" => op_describe_network_insights_paths::invoke(context, input).await,
        "DescribeNetworkInterfacePermissions" | "describe_network_interface_permissions" => op_describe_network_interface_permissions::invoke(context, input).await,
        "DescribeNetworkInterfaces" | "describe_network_interfaces" => op_describe_network_interfaces::invoke(context, input).await,
        "DescribeNetworkingFlexCostAllocationPolicies" | "describe_networking_flex_cost_allocation_policies" => op_describe_networking_flex_cost_allocation_policies::invoke(context, input).await,
        "DescribeNetworkingFlexCostAllocationPolicyAssociations" | "describe_networking_flex_cost_allocation_policy_associations" => op_describe_networking_flex_cost_allocation_policy_associations::invoke(context, input).await,
        "DescribeOutpostLags" | "describe_outpost_lags" => op_describe_outpost_lags::invoke(context, input).await,
        "DescribePlacementGroups" | "describe_placement_groups" => op_describe_placement_groups::invoke(context, input).await,
        "DescribePrincipalIdFormat" | "describe_principal_id_format" => op_describe_principal_id_format::invoke(context, input).await,
        "DescribePublicIpv4Pools" | "describe_public_ipv4_pools" => op_describe_public_ipv4_pools::invoke(context, input).await,
        "DescribeRegions" | "describe_regions" => op_describe_regions::invoke(context, input).await,
        "DescribeReplaceRootVolumeTasks" | "describe_replace_root_volume_tasks" => op_describe_replace_root_volume_tasks::invoke(context, input).await,
        "DescribeReservedInstances" | "describe_reserved_instances" => op_describe_reserved_instances::invoke(context, input).await,
        "DescribeReservedInstancesListings" | "describe_reserved_instances_listings" => op_describe_reserved_instances_listings::invoke(context, input).await,
        "DescribeReservedInstancesModifications" | "describe_reserved_instances_modifications" => op_describe_reserved_instances_modifications::invoke(context, input).await,
        "DescribeRouteServerEndpoints" | "describe_route_server_endpoints" => op_describe_route_server_endpoints::invoke(context, input).await,
        "DescribeRouteServerPeers" | "describe_route_server_peers" => op_describe_route_server_peers::invoke(context, input).await,
        "DescribeRouteServers" | "describe_route_servers" => op_describe_route_servers::invoke(context, input).await,
        "DescribeRouteTables" | "describe_route_tables" => op_describe_route_tables::invoke(context, input).await,
        "DescribeScheduledInstances" | "describe_scheduled_instances" => op_describe_scheduled_instances::invoke(context, input).await,
        "DescribeSecondaryInterfaces" | "describe_secondary_interfaces" => op_describe_secondary_interfaces::invoke(context, input).await,
        "DescribeSecondaryNetworkAclAssociations" | "describe_secondary_network_acl_associations" => op_describe_secondary_network_acl_associations::invoke(context, input).await,
        "DescribeSecondaryNetworkAclEntries" | "describe_secondary_network_acl_entries" => op_describe_secondary_network_acl_entries::invoke(context, input).await,
        "DescribeSecondaryNetworkAcls" | "describe_secondary_network_acls" => op_describe_secondary_network_acls::invoke(context, input).await,
        "DescribeSecondaryNetworks" | "describe_secondary_networks" => op_describe_secondary_networks::invoke(context, input).await,
        "DescribeSecondarySubnets" | "describe_secondary_subnets" => op_describe_secondary_subnets::invoke(context, input).await,
        "DescribeSecurityGroupRules" | "describe_security_group_rules" => op_describe_security_group_rules::invoke(context, input).await,
        "DescribeSecurityGroupVpcAssociations" | "describe_security_group_vpc_associations" => op_describe_security_group_vpc_associations::invoke(context, input).await,
        "DescribeSecurityGroups" | "describe_security_groups" => op_describe_security_groups::invoke(context, input).await,
        "DescribeServiceLinkVirtualInterfaces" | "describe_service_link_virtual_interfaces" => op_describe_service_link_virtual_interfaces::invoke(context, input).await,
        "DescribeSnapshotTierStatus" | "describe_snapshot_tier_status" => op_describe_snapshot_tier_status::invoke(context, input).await,
        "DescribeSnapshots" | "describe_snapshots" => op_describe_snapshots::invoke(context, input).await,
        "DescribeSpotDatafeedSubscription" | "describe_spot_datafeed_subscription" => op_describe_spot_datafeed_subscription::invoke(context, input).await,
        "DescribeStaleSecurityGroups" | "describe_stale_security_groups" => op_describe_stale_security_groups::invoke(context, input).await,
        "DescribeSubnets" | "describe_subnets" => op_describe_subnets::invoke(context, input).await,
        "DescribeTags" | "describe_tags" => op_describe_tags::invoke(context, input).await,
        "DescribeTrafficMirrorFilterRules" | "describe_traffic_mirror_filter_rules" => op_describe_traffic_mirror_filter_rules::invoke(context, input).await,
        "DescribeTrafficMirrorFilters" | "describe_traffic_mirror_filters" => op_describe_traffic_mirror_filters::invoke(context, input).await,
        "DescribeTrafficMirrorSessions" | "describe_traffic_mirror_sessions" => op_describe_traffic_mirror_sessions::invoke(context, input).await,
        "DescribeTrafficMirrorTargets" | "describe_traffic_mirror_targets" => op_describe_traffic_mirror_targets::invoke(context, input).await,
        "DescribeTransitGatewayAttachments" | "describe_transit_gateway_attachments" => op_describe_transit_gateway_attachments::invoke(context, input).await,
        "DescribeTransitGatewayConnectPeers" | "describe_transit_gateway_connect_peers" => op_describe_transit_gateway_connect_peers::invoke(context, input).await,
        "DescribeTransitGatewayConnects" | "describe_transit_gateway_connects" => op_describe_transit_gateway_connects::invoke(context, input).await,
        "DescribeTransitGatewayMeteringPolicies" | "describe_transit_gateway_metering_policies" => op_describe_transit_gateway_metering_policies::invoke(context, input).await,
        "DescribeTransitGatewayMulticastDomains" | "describe_transit_gateway_multicast_domains" => op_describe_transit_gateway_multicast_domains::invoke(context, input).await,
        "DescribeTransitGatewayNetworkFunctionAttachments" | "describe_transit_gateway_network_function_attachments" => op_describe_transit_gateway_network_function_attachments::invoke(context, input).await,
        "DescribeTransitGatewayPeeringAttachments" | "describe_transit_gateway_peering_attachments" => op_describe_transit_gateway_peering_attachments::invoke(context, input).await,
        "DescribeTransitGatewayPolicyTables" | "describe_transit_gateway_policy_tables" => op_describe_transit_gateway_policy_tables::invoke(context, input).await,
        "DescribeTransitGatewayRouteTableAnnouncements" | "describe_transit_gateway_route_table_announcements" => op_describe_transit_gateway_route_table_announcements::invoke(context, input).await,
        "DescribeTransitGatewayRouteTables" | "describe_transit_gateway_route_tables" => op_describe_transit_gateway_route_tables::invoke(context, input).await,
        "DescribeTransitGatewayVpcAttachments" | "describe_transit_gateway_vpc_attachments" => op_describe_transit_gateway_vpc_attachments::invoke(context, input).await,
        "DescribeTransitGateways" | "describe_transit_gateways" => op_describe_transit_gateways::invoke(context, input).await,
        "DescribeTrunkInterfaceAssociations" | "describe_trunk_interface_associations" => op_describe_trunk_interface_associations::invoke(context, input).await,
        "DescribeVerifiedAccessEndpoints" | "describe_verified_access_endpoints" => op_describe_verified_access_endpoints::invoke(context, input).await,
        "DescribeVerifiedAccessGroups" | "describe_verified_access_groups" => op_describe_verified_access_groups::invoke(context, input).await,
        "DescribeVerifiedAccessInstanceLoggingConfigurations" | "describe_verified_access_instance_logging_configurations" => op_describe_verified_access_instance_logging_configurations::invoke(context, input).await,
        "DescribeVerifiedAccessInstances" | "describe_verified_access_instances" => op_describe_verified_access_instances::invoke(context, input).await,
        "DescribeVerifiedAccessTrustProviders" | "describe_verified_access_trust_providers" => op_describe_verified_access_trust_providers::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements" | "describe_virtual_edge_network_gateway_allowed_advertisements" => op_describe_virtual_edge_network_gateway_allowed_advertisements::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations" | "describe_virtual_edge_network_gateway_route_table_associations" => op_describe_virtual_edge_network_gateway_route_table_associations::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayRouteTableFib" | "describe_virtual_edge_network_gateway_route_table_fib" => op_describe_virtual_edge_network_gateway_route_table_fib::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayRouteTableRib" | "describe_virtual_edge_network_gateway_route_table_rib" => op_describe_virtual_edge_network_gateway_route_table_rib::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayRouteTables" | "describe_virtual_edge_network_gateway_route_tables" => op_describe_virtual_edge_network_gateway_route_tables::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGatewayRoutes" | "describe_virtual_edge_network_gateway_routes" => op_describe_virtual_edge_network_gateway_routes::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkGateways" | "describe_virtual_edge_network_gateways" => op_describe_virtual_edge_network_gateways::invoke(context, input).await,
        "DescribeVirtualEdgeNetworkRouteServerPeers" | "describe_virtual_edge_network_route_server_peers" => op_describe_virtual_edge_network_route_server_peers::invoke(context, input).await,
        "DescribeVolumeStatus" | "describe_volume_status" => op_describe_volume_status::invoke(context, input).await,
        "DescribeVolumes" | "describe_volumes" => op_describe_volumes::invoke(context, input).await,
        "DescribeVolumesModifications" | "describe_volumes_modifications" => op_describe_volumes_modifications::invoke(context, input).await,
        "DescribeVpcBlockPublicAccessExclusions" | "describe_vpc_block_public_access_exclusions" => op_describe_vpc_block_public_access_exclusions::invoke(context, input).await,
        "DescribeVpcBlockPublicAccessOptions" | "describe_vpc_block_public_access_options" => op_describe_vpc_block_public_access_options::invoke(context, input).await,
        "DescribeVpcClassicLink" | "describe_vpc_classic_link" => op_describe_vpc_classic_link::invoke(context, input).await,
        "DescribeVpcClassicLinkDnsSupport" | "describe_vpc_classic_link_dns_support" => op_describe_vpc_classic_link_dns_support::invoke(context, input).await,
        "DescribeVpcEncryptionControls" | "describe_vpc_encryption_controls" => op_describe_vpc_encryption_controls::invoke(context, input).await,
        "DescribeVpcEndpointAssociations" | "describe_vpc_endpoint_associations" => op_describe_vpc_endpoint_associations::invoke(context, input).await,
        "DescribeVpcEndpointConnectionNotifications" | "describe_vpc_endpoint_connection_notifications" => op_describe_vpc_endpoint_connection_notifications::invoke(context, input).await,
        "DescribeVpcEndpointConnections" | "describe_vpc_endpoint_connections" => op_describe_vpc_endpoint_connections::invoke(context, input).await,
        "DescribeVpcEndpointServiceConfigurations" | "describe_vpc_endpoint_service_configurations" => op_describe_vpc_endpoint_service_configurations::invoke(context, input).await,
        "DescribeVpcEndpointServicePermissions" | "describe_vpc_endpoint_service_permissions" => op_describe_vpc_endpoint_service_permissions::invoke(context, input).await,
        "DescribeVpcEndpoints" | "describe_vpc_endpoints" => op_describe_vpc_endpoints::invoke(context, input).await,
        "DescribeVpcPeeringConnections" | "describe_vpc_peering_connections" => op_describe_vpc_peering_connections::invoke(context, input).await,
        "DescribeVpcs" | "describe_vpcs" => op_describe_vpcs::invoke(context, input).await,
        "DescribeVpnConcentrators" | "describe_vpn_concentrators" => op_describe_vpn_concentrators::invoke(context, input).await,
        "DescribeVpnConnections" | "describe_vpn_connections" => op_describe_vpn_connections::invoke(context, input).await,
        "DescribeVpnGateways" | "describe_vpn_gateways" => op_describe_vpn_gateways::invoke(context, input).await,
        "GetAssociatedIpv6PoolCidrs" | "get_associated_ipv6_pool_cidrs" => op_get_associated_ipv6_pool_cidrs::invoke(context, input).await,
        "GetClientVpnEndpointAuthorizationPolicy" | "get_client_vpn_endpoint_authorization_policy" => op_get_client_vpn_endpoint_authorization_policy::invoke(context, input).await,
        "GetDeclarativePoliciesReportSummary" | "get_declarative_policies_report_summary" => op_get_declarative_policies_report_summary::invoke(context, input).await,
        "GetGroupsForCapacityReservation" | "get_groups_for_capacity_reservation" => op_get_groups_for_capacity_reservation::invoke(context, input).await,
        "GetIpamPoolAllocations" | "get_ipam_pool_allocations" => op_get_ipam_pool_allocations::invoke(context, input).await,
        "GetIpamPoolCidrs" | "get_ipam_pool_cidrs" => op_get_ipam_pool_cidrs::invoke(context, input).await,
        "GetIpamResourceCidrs" | "get_ipam_resource_cidrs" => op_get_ipam_resource_cidrs::invoke(context, input).await,
        "GetNetworkInsightsAccessScopeAnalysisFindings" | "get_network_insights_access_scope_analysis_findings" => op_get_network_insights_access_scope_analysis_findings::invoke(context, input).await,
        "GetNetworkInsightsAccessScopeContent" | "get_network_insights_access_scope_content" => op_get_network_insights_access_scope_content::invoke(context, input).await,
        "GetNetworkingFlexCostAllocationPolicyVersions" | "get_networking_flex_cost_allocation_policy_versions" => op_get_networking_flex_cost_allocation_policy_versions::invoke(context, input).await,
        "GetRouteServerAssociations" | "get_route_server_associations" => op_get_route_server_associations::invoke(context, input).await,
        "GetRouteServerPropagations" | "get_route_server_propagations" => op_get_route_server_propagations::invoke(context, input).await,
        "GetSecurityGroupsForVpc" | "get_security_groups_for_vpc" => op_get_security_groups_for_vpc::invoke(context, input).await,
        "GetTransitGatewayAttachmentNatConfiguration" | "get_transit_gateway_attachment_nat_configuration" => op_get_transit_gateway_attachment_nat_configuration::invoke(context, input).await,
        "GetTransitGatewayAttachmentPropagations" | "get_transit_gateway_attachment_propagations" => op_get_transit_gateway_attachment_propagations::invoke(context, input).await,
        "GetTransitGatewayPolicyTableAssociations" | "get_transit_gateway_policy_table_associations" => op_get_transit_gateway_policy_table_associations::invoke(context, input).await,
        "GetTransitGatewayPrefixListReferences" | "get_transit_gateway_prefix_list_references" => op_get_transit_gateway_prefix_list_references::invoke(context, input).await,
        "GetTransitGatewayRouteTableAssociations" | "get_transit_gateway_route_table_associations" => op_get_transit_gateway_route_table_associations::invoke(context, input).await,
        "GetVpcResourcesBlockingEncryptionEnforcement" | "get_vpc_resources_blocking_encryption_enforcement" => op_get_vpc_resources_blocking_encryption_enforcement::invoke(context, input).await,
        "ListImagesInRecycleBin" | "list_images_in_recycle_bin" => op_list_images_in_recycle_bin::invoke(context, input).await,
        "ListSnapshotsInRecycleBin" | "list_snapshots_in_recycle_bin" => op_list_snapshots_in_recycle_bin::invoke(context, input).await,
        "ListVolumesInRecycleBin" | "list_volumes_in_recycle_bin" => op_list_volumes_in_recycle_bin::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ec2"))),
    }
}
