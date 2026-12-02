use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeAccountAttributes" | "describe_account_attributes" | "DescribeAddressTransfers" | "describe_address_transfers" | "DescribeAddresses" | "describe_addresses" | "DescribeAddressesAttribute" | "describe_addresses_attribute" | "DescribeApplicationStatusChecks" | "describe_application_status_checks" | "DescribeBundleTasks" | "describe_bundle_tasks" | "DescribeByoipCidrs" | "describe_byoip_cidrs" | "DescribeCapacityBlockStatus" | "describe_capacity_block_status" | "DescribeCapacityBlocks" | "describe_capacity_blocks" | "DescribeCapacityManagerDataExports" | "describe_capacity_manager_data_exports" | "DescribeCapacityReservationCancellationQuotes" | "describe_capacity_reservation_cancellation_quotes" | "DescribeCapacityReservationDateChangeQuotes" | "describe_capacity_reservation_date_change_quotes" | "DescribeCapacityReservationFleets" | "describe_capacity_reservation_fleets" | "DescribeCapacityReservationTopology" | "describe_capacity_reservation_topology" | "DescribeCapacityReservations" | "describe_capacity_reservations" | "DescribeCarrierGateways" | "describe_carrier_gateways" | "DescribeClassicLinkInstances" | "describe_classic_link_instances" | "DescribeClientVpnConnections" | "describe_client_vpn_connections" | "DescribeClientVpnEndpoints" | "describe_client_vpn_endpoints" | "DescribeClientVpnTargetNetworks" | "describe_client_vpn_target_networks" | "DescribeCoipPools" | "describe_coip_pools" | "DescribeCustomerGateways" | "describe_customer_gateways" | "DescribeDeclarativePoliciesReports" | "describe_declarative_policies_reports" | "DescribeDhcpOptions" | "describe_dhcp_options" | "DescribeEgressOnlyInternetGateways" | "describe_egress_only_internet_gateways" | "DescribeElasticGpus" | "describe_elastic_gpus" | "DescribeExportImageTasks" | "describe_export_image_tasks" | "DescribeExportTasks" | "describe_export_tasks" | "DescribeFastLaunchImages" | "describe_fast_launch_images" | "DescribeFastSnapshotRestores" | "describe_fast_snapshot_restores" | "DescribeFlowLogs" | "describe_flow_logs" | "DescribeFpgaImages" | "describe_fpga_images" | "DescribeHostReservations" | "describe_host_reservations" | "DescribeHosts" | "describe_hosts" | "DescribeIamInstanceProfileAssociations" | "describe_iam_instance_profile_associations" | "DescribeIdFormat" | "describe_id_format" | "DescribeImageUsageReportEntries" | "describe_image_usage_report_entries" | "DescribeImageUsageReports" | "describe_image_usage_reports" | "DescribeImages" | "describe_images" | "DescribeInstanceConnectEndpoints" | "describe_instance_connect_endpoints" | "DescribeInstanceCreditSpecifications" | "describe_instance_credit_specifications" | "DescribeInstanceEventWindows" | "describe_instance_event_windows" | "DescribeInstanceImageMetadata" | "describe_instance_image_metadata" | "DescribeInstanceSqlHaStates" | "describe_instance_sql_ha_states" | "DescribeInstanceStatus" | "describe_instance_status" | "DescribeInstanceTopology" | "describe_instance_topology" | "DescribeInstances" | "describe_instances" | "DescribeInternetGateways" | "describe_internet_gateways" | "DescribeIpamByoasn" | "describe_ipam_byoasn" | "DescribeIpamInternetRegistryAssociations" | "describe_ipam_internet_registry_associations" | "DescribeIpamPolicies" | "describe_ipam_policies" | "DescribeIpamPoolAllocations" | "describe_ipam_pool_allocations" | "DescribeIpamPools" | "describe_ipam_pools" | "DescribeIpamPrefixListResolverTargets" | "describe_ipam_prefix_list_resolver_targets" | "DescribeIpamPrefixListResolvers" | "describe_ipam_prefix_list_resolvers" | "DescribeIpamResourceDiscoveries" | "describe_ipam_resource_discoveries" | "DescribeIpamResourceDiscoveryAssociations" | "describe_ipam_resource_discovery_associations" | "DescribeIpamScopes" | "describe_ipam_scopes" | "DescribeIpams" | "describe_ipams" | "DescribeIpv6Pools" | "describe_ipv6_pools" | "DescribeKeyPairs" | "describe_key_pairs" | "DescribeLaunchTemplates" | "describe_launch_templates" | "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" | "describe_local_gateway_route_table_virtual_interface_group_associations" | "DescribeLocalGatewayRouteTableVpcAssociations" | "describe_local_gateway_route_table_vpc_associations" | "DescribeLocalGatewayRouteTables" | "describe_local_gateway_route_tables" | "DescribeLocalGatewayVirtualInterfaceGroups" | "describe_local_gateway_virtual_interface_groups" | "DescribeLocalGatewayVirtualInterfaces" | "describe_local_gateway_virtual_interfaces" | "DescribeLocalGateways" | "describe_local_gateways" | "DescribeLockedSnapshots" | "describe_locked_snapshots" | "DescribeMacHosts" | "describe_mac_hosts" | "DescribeMacModificationTasks" | "describe_mac_modification_tasks" | "DescribeManagedPrefixLists" | "describe_managed_prefix_lists" | "DescribeMetricCategories" | "describe_metric_categories" | "DescribeMovingAddresses" | "describe_moving_addresses" | "DescribeNatGateways" | "describe_nat_gateways" | "DescribeNetworkAcls" | "describe_network_acls" | "DescribeNetworkInsightsAccessScopeAnalyses" | "describe_network_insights_access_scope_analyses" | "DescribeNetworkInsightsAccessScopes" | "describe_network_insights_access_scopes" | "DescribeNetworkInsightsAnalyses" | "describe_network_insights_analyses" | "DescribeNetworkInsightsPaths" | "describe_network_insights_paths" | "DescribeNetworkInterfacePermissions" | "describe_network_interface_permissions" | "DescribeNetworkInterfaces" | "describe_network_interfaces" | "DescribeNetworkingFlexCostAllocationPolicies" | "describe_networking_flex_cost_allocation_policies" | "DescribeNetworkingFlexCostAllocationPolicyAssociations" | "describe_networking_flex_cost_allocation_policy_associations" | "DescribeOutpostLags" | "describe_outpost_lags" | "DescribePlacementGroups" | "describe_placement_groups" | "DescribePrincipalIdFormat" | "describe_principal_id_format" | "DescribePublicIpv4Pools" | "describe_public_ipv4_pools" | "DescribeRegions" | "describe_regions" | "DescribeReplaceRootVolumeTasks" | "describe_replace_root_volume_tasks" | "DescribeReservedInstances" | "describe_reserved_instances" | "DescribeReservedInstancesListings" | "describe_reserved_instances_listings" | "DescribeReservedInstancesModifications" | "describe_reserved_instances_modifications" | "DescribeRouteServerEndpoints" | "describe_route_server_endpoints" | "DescribeRouteServerPeers" | "describe_route_server_peers" | "DescribeRouteServers" | "describe_route_servers" | "DescribeRouteTables" | "describe_route_tables" | "DescribeScheduledInstances" | "describe_scheduled_instances" | "DescribeSecondaryInterfaces" | "describe_secondary_interfaces" | "DescribeSecondaryNetworkAclAssociations" | "describe_secondary_network_acl_associations" | "DescribeSecondaryNetworkAclEntries" | "describe_secondary_network_acl_entries" | "DescribeSecondaryNetworkAcls" | "describe_secondary_network_acls" | "DescribeSecondaryNetworks" | "describe_secondary_networks" | "DescribeSecondarySubnets" | "describe_secondary_subnets" | "DescribeSecurityGroupRules" | "describe_security_group_rules" | "DescribeSecurityGroupVpcAssociations" | "describe_security_group_vpc_associations" | "DescribeSecurityGroups" | "describe_security_groups" | "DescribeServiceLinkVirtualInterfaces" | "describe_service_link_virtual_interfaces" | "DescribeSnapshotTierStatus" | "describe_snapshot_tier_status" | "DescribeSnapshots" | "describe_snapshots" | "DescribeSpotDatafeedSubscription" | "describe_spot_datafeed_subscription" | "DescribeStaleSecurityGroups" | "describe_stale_security_groups" | "DescribeSubnets" | "describe_subnets" | "DescribeTags" | "describe_tags" | "DescribeTrafficMirrorFilterRules" | "describe_traffic_mirror_filter_rules" | "DescribeTrafficMirrorFilters" | "describe_traffic_mirror_filters" | "DescribeTrafficMirrorSessions" | "describe_traffic_mirror_sessions" | "DescribeTrafficMirrorTargets" | "describe_traffic_mirror_targets" | "DescribeTransitGatewayAttachments" | "describe_transit_gateway_attachments" | "DescribeTransitGatewayConnectPeers" | "describe_transit_gateway_connect_peers" | "DescribeTransitGatewayConnects" | "describe_transit_gateway_connects" | "DescribeTransitGatewayMeteringPolicies" | "describe_transit_gateway_metering_policies" | "DescribeTransitGatewayMulticastDomains" | "describe_transit_gateway_multicast_domains" | "DescribeTransitGatewayNetworkFunctionAttachments" | "describe_transit_gateway_network_function_attachments" | "DescribeTransitGatewayPeeringAttachments" | "describe_transit_gateway_peering_attachments" | "DescribeTransitGatewayPolicyTables" | "describe_transit_gateway_policy_tables" | "DescribeTransitGatewayRouteTableAnnouncements" | "describe_transit_gateway_route_table_announcements" | "DescribeTransitGatewayRouteTables" | "describe_transit_gateway_route_tables" | "DescribeTransitGatewayVpcAttachments" | "describe_transit_gateway_vpc_attachments" | "DescribeTransitGateways" | "describe_transit_gateways" | "DescribeTrunkInterfaceAssociations" | "describe_trunk_interface_associations" | "DescribeVerifiedAccessEndpoints" | "describe_verified_access_endpoints" | "DescribeVerifiedAccessGroups" | "describe_verified_access_groups" | "DescribeVerifiedAccessInstanceLoggingConfigurations" | "describe_verified_access_instance_logging_configurations" | "DescribeVerifiedAccessInstances" | "describe_verified_access_instances" | "DescribeVerifiedAccessTrustProviders" | "describe_verified_access_trust_providers" | "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements" | "describe_virtual_edge_network_gateway_allowed_advertisements" | "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations" | "describe_virtual_edge_network_gateway_route_table_associations" | "DescribeVirtualEdgeNetworkGatewayRouteTableFib" | "describe_virtual_edge_network_gateway_route_table_fib" | "DescribeVirtualEdgeNetworkGatewayRouteTableRib" | "describe_virtual_edge_network_gateway_route_table_rib" | "DescribeVirtualEdgeNetworkGatewayRouteTables" | "describe_virtual_edge_network_gateway_route_tables" | "DescribeVirtualEdgeNetworkGatewayRoutes" | "describe_virtual_edge_network_gateway_routes" | "DescribeVirtualEdgeNetworkGateways" | "describe_virtual_edge_network_gateways" | "DescribeVirtualEdgeNetworkRouteServerPeers" | "describe_virtual_edge_network_route_server_peers" | "DescribeVolumeStatus" | "describe_volume_status" | "DescribeVolumes" | "describe_volumes" | "DescribeVolumesModifications" | "describe_volumes_modifications" | "DescribeVpcBlockPublicAccessExclusions" | "describe_vpc_block_public_access_exclusions" | "DescribeVpcBlockPublicAccessOptions" | "describe_vpc_block_public_access_options" | "DescribeVpcClassicLink" | "describe_vpc_classic_link" | "DescribeVpcClassicLinkDnsSupport" | "describe_vpc_classic_link_dns_support" | "DescribeVpcEncryptionControls" | "describe_vpc_encryption_controls" | "DescribeVpcEndpointAssociations" | "describe_vpc_endpoint_associations" | "DescribeVpcEndpointConnectionNotifications" | "describe_vpc_endpoint_connection_notifications" | "DescribeVpcEndpointConnections" | "describe_vpc_endpoint_connections" | "DescribeVpcEndpointServiceConfigurations" | "describe_vpc_endpoint_service_configurations" | "DescribeVpcEndpointServicePermissions" | "describe_vpc_endpoint_service_permissions" | "DescribeVpcEndpoints" | "describe_vpc_endpoints" | "DescribeVpcPeeringConnections" | "describe_vpc_peering_connections" | "DescribeVpcs" | "describe_vpcs" | "DescribeVpnConcentrators" | "describe_vpn_concentrators" | "DescribeVpnConnections" | "describe_vpn_connections" | "DescribeVpnGateways" | "describe_vpn_gateways" | "GetAssociatedIpv6PoolCidrs" | "get_associated_ipv6_pool_cidrs" | "GetClientVpnEndpointAuthorizationPolicy" | "get_client_vpn_endpoint_authorization_policy" | "GetDeclarativePoliciesReportSummary" | "get_declarative_policies_report_summary" | "GetGroupsForCapacityReservation" | "get_groups_for_capacity_reservation" | "GetIpamPoolAllocations" | "get_ipam_pool_allocations" | "GetIpamPoolCidrs" | "get_ipam_pool_cidrs" | "GetIpamResourceCidrs" | "get_ipam_resource_cidrs" | "GetNetworkInsightsAccessScopeAnalysisFindings" | "get_network_insights_access_scope_analysis_findings" | "GetNetworkInsightsAccessScopeContent" | "get_network_insights_access_scope_content" | "GetNetworkingFlexCostAllocationPolicyVersions" | "get_networking_flex_cost_allocation_policy_versions" | "GetRouteServerAssociations" | "get_route_server_associations" | "GetRouteServerPropagations" | "get_route_server_propagations" | "GetSecurityGroupsForVpc" | "get_security_groups_for_vpc" | "GetTransitGatewayAttachmentNatConfiguration" | "get_transit_gateway_attachment_nat_configuration" | "GetTransitGatewayAttachmentPropagations" | "get_transit_gateway_attachment_propagations" | "GetTransitGatewayPolicyTableAssociations" | "get_transit_gateway_policy_table_associations" | "GetTransitGatewayPrefixListReferences" | "get_transit_gateway_prefix_list_references" | "GetTransitGatewayRouteTableAssociations" | "get_transit_gateway_route_table_associations" | "GetVpcResourcesBlockingEncryptionEnforcement" | "get_vpc_resources_blocking_encryption_enforcement" | "ListImagesInRecycleBin" | "list_images_in_recycle_bin" | "ListSnapshotsInRecycleBin" | "list_snapshots_in_recycle_bin" | "ListVolumesInRecycleBin" | "list_volumes_in_recycle_bin")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccountAttributes" | "describe_account_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_account_attributes::invoke(context, input)); future.await }
        "DescribeAddressTransfers" | "describe_address_transfers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_address_transfers::invoke(context, input)); future.await }
        "DescribeAddresses" | "describe_addresses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_addresses::invoke(context, input)); future.await }
        "DescribeAddressesAttribute" | "describe_addresses_attribute" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_addresses_attribute::invoke(context, input)); future.await }
        "DescribeApplicationStatusChecks" | "describe_application_status_checks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_application_status_checks::invoke(context, input)); future.await }
        "DescribeBundleTasks" | "describe_bundle_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_bundle_tasks::invoke(context, input)); future.await }
        "DescribeByoipCidrs" | "describe_byoip_cidrs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_byoip_cidrs::invoke(context, input)); future.await }
        "DescribeCapacityBlockStatus" | "describe_capacity_block_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_block_status::invoke(context, input)); future.await }
        "DescribeCapacityBlocks" | "describe_capacity_blocks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_blocks::invoke(context, input)); future.await }
        "DescribeCapacityManagerDataExports" | "describe_capacity_manager_data_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_manager_data_exports::invoke(context, input)); future.await }
        "DescribeCapacityReservationCancellationQuotes" | "describe_capacity_reservation_cancellation_quotes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_reservation_cancellation_quotes::invoke(context, input)); future.await }
        "DescribeCapacityReservationDateChangeQuotes" | "describe_capacity_reservation_date_change_quotes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_reservation_date_change_quotes::invoke(context, input)); future.await }
        "DescribeCapacityReservationFleets" | "describe_capacity_reservation_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_reservation_fleets::invoke(context, input)); future.await }
        "DescribeCapacityReservationTopology" | "describe_capacity_reservation_topology" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_reservation_topology::invoke(context, input)); future.await }
        "DescribeCapacityReservations" | "describe_capacity_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_capacity_reservations::invoke(context, input)); future.await }
        "DescribeCarrierGateways" | "describe_carrier_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_carrier_gateways::invoke(context, input)); future.await }
        "DescribeClassicLinkInstances" | "describe_classic_link_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_classic_link_instances::invoke(context, input)); future.await }
        "DescribeClientVpnConnections" | "describe_client_vpn_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_client_vpn_connections::invoke(context, input)); future.await }
        "DescribeClientVpnEndpoints" | "describe_client_vpn_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_client_vpn_endpoints::invoke(context, input)); future.await }
        "DescribeClientVpnTargetNetworks" | "describe_client_vpn_target_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_client_vpn_target_networks::invoke(context, input)); future.await }
        "DescribeCoipPools" | "describe_coip_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_coip_pools::invoke(context, input)); future.await }
        "DescribeCustomerGateways" | "describe_customer_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_customer_gateways::invoke(context, input)); future.await }
        "DescribeDeclarativePoliciesReports" | "describe_declarative_policies_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_declarative_policies_reports::invoke(context, input)); future.await }
        "DescribeDhcpOptions" | "describe_dhcp_options" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_dhcp_options::invoke(context, input)); future.await }
        "DescribeEgressOnlyInternetGateways" | "describe_egress_only_internet_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_egress_only_internet_gateways::invoke(context, input)); future.await }
        "DescribeElasticGpus" | "describe_elastic_gpus" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_elastic_gpus::invoke(context, input)); future.await }
        "DescribeExportImageTasks" | "describe_export_image_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_image_tasks::invoke(context, input)); future.await }
        "DescribeExportTasks" | "describe_export_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_export_tasks::invoke(context, input)); future.await }
        "DescribeFastLaunchImages" | "describe_fast_launch_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fast_launch_images::invoke(context, input)); future.await }
        "DescribeFastSnapshotRestores" | "describe_fast_snapshot_restores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fast_snapshot_restores::invoke(context, input)); future.await }
        "DescribeFlowLogs" | "describe_flow_logs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_flow_logs::invoke(context, input)); future.await }
        "DescribeFpgaImages" | "describe_fpga_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fpga_images::invoke(context, input)); future.await }
        "DescribeHostReservations" | "describe_host_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_host_reservations::invoke(context, input)); future.await }
        "DescribeHosts" | "describe_hosts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hosts::invoke(context, input)); future.await }
        "DescribeIamInstanceProfileAssociations" | "describe_iam_instance_profile_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_iam_instance_profile_associations::invoke(context, input)); future.await }
        "DescribeIdFormat" | "describe_id_format" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_id_format::invoke(context, input)); future.await }
        "DescribeImageUsageReportEntries" | "describe_image_usage_report_entries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_image_usage_report_entries::invoke(context, input)); future.await }
        "DescribeImageUsageReports" | "describe_image_usage_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_image_usage_reports::invoke(context, input)); future.await }
        "DescribeImages" | "describe_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_images::invoke(context, input)); future.await }
        "DescribeInstanceConnectEndpoints" | "describe_instance_connect_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_connect_endpoints::invoke(context, input)); future.await }
        "DescribeInstanceCreditSpecifications" | "describe_instance_credit_specifications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_credit_specifications::invoke(context, input)); future.await }
        "DescribeInstanceEventWindows" | "describe_instance_event_windows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_event_windows::invoke(context, input)); future.await }
        "DescribeInstanceImageMetadata" | "describe_instance_image_metadata" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_image_metadata::invoke(context, input)); future.await }
        "DescribeInstanceSqlHaStates" | "describe_instance_sql_ha_states" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_sql_ha_states::invoke(context, input)); future.await }
        "DescribeInstanceStatus" | "describe_instance_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_status::invoke(context, input)); future.await }
        "DescribeInstanceTopology" | "describe_instance_topology" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_topology::invoke(context, input)); future.await }
        "DescribeInstances" | "describe_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instances::invoke(context, input)); future.await }
        "DescribeInternetGateways" | "describe_internet_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_internet_gateways::invoke(context, input)); future.await }
        "DescribeIpamByoasn" | "describe_ipam_byoasn" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_byoasn::invoke(context, input)); future.await }
        "DescribeIpamInternetRegistryAssociations" | "describe_ipam_internet_registry_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_internet_registry_associations::invoke(context, input)); future.await }
        "DescribeIpamPolicies" | "describe_ipam_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_policies::invoke(context, input)); future.await }
        "DescribeIpamPoolAllocations" | "describe_ipam_pool_allocations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_pool_allocations::invoke(context, input)); future.await }
        "DescribeIpamPools" | "describe_ipam_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_pools::invoke(context, input)); future.await }
        "DescribeIpamPrefixListResolverTargets" | "describe_ipam_prefix_list_resolver_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_prefix_list_resolver_targets::invoke(context, input)); future.await }
        "DescribeIpamPrefixListResolvers" | "describe_ipam_prefix_list_resolvers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_prefix_list_resolvers::invoke(context, input)); future.await }
        "DescribeIpamResourceDiscoveries" | "describe_ipam_resource_discoveries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_resource_discoveries::invoke(context, input)); future.await }
        "DescribeIpamResourceDiscoveryAssociations" | "describe_ipam_resource_discovery_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_resource_discovery_associations::invoke(context, input)); future.await }
        "DescribeIpamScopes" | "describe_ipam_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipam_scopes::invoke(context, input)); future.await }
        "DescribeIpams" | "describe_ipams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipams::invoke(context, input)); future.await }
        "DescribeIpv6Pools" | "describe_ipv6_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ipv6_pools::invoke(context, input)); future.await }
        "DescribeKeyPairs" | "describe_key_pairs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_key_pairs::invoke(context, input)); future.await }
        "DescribeLaunchTemplates" | "describe_launch_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_launch_templates::invoke(context, input)); future.await }
        "DescribeLocalGatewayRouteTableVirtualInterfaceGroupAssociations" | "describe_local_gateway_route_table_virtual_interface_group_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateway_route_table_virtual_interface_group_associations::invoke(context, input)); future.await }
        "DescribeLocalGatewayRouteTableVpcAssociations" | "describe_local_gateway_route_table_vpc_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateway_route_table_vpc_associations::invoke(context, input)); future.await }
        "DescribeLocalGatewayRouteTables" | "describe_local_gateway_route_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateway_route_tables::invoke(context, input)); future.await }
        "DescribeLocalGatewayVirtualInterfaceGroups" | "describe_local_gateway_virtual_interface_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateway_virtual_interface_groups::invoke(context, input)); future.await }
        "DescribeLocalGatewayVirtualInterfaces" | "describe_local_gateway_virtual_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateway_virtual_interfaces::invoke(context, input)); future.await }
        "DescribeLocalGateways" | "describe_local_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_local_gateways::invoke(context, input)); future.await }
        "DescribeLockedSnapshots" | "describe_locked_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_locked_snapshots::invoke(context, input)); future.await }
        "DescribeMacHosts" | "describe_mac_hosts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_mac_hosts::invoke(context, input)); future.await }
        "DescribeMacModificationTasks" | "describe_mac_modification_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_mac_modification_tasks::invoke(context, input)); future.await }
        "DescribeManagedPrefixLists" | "describe_managed_prefix_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_managed_prefix_lists::invoke(context, input)); future.await }
        "DescribeMetricCategories" | "describe_metric_categories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_metric_categories::invoke(context, input)); future.await }
        "DescribeMovingAddresses" | "describe_moving_addresses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_moving_addresses::invoke(context, input)); future.await }
        "DescribeNatGateways" | "describe_nat_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_nat_gateways::invoke(context, input)); future.await }
        "DescribeNetworkAcls" | "describe_network_acls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_acls::invoke(context, input)); future.await }
        "DescribeNetworkInsightsAccessScopeAnalyses" | "describe_network_insights_access_scope_analyses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_insights_access_scope_analyses::invoke(context, input)); future.await }
        "DescribeNetworkInsightsAccessScopes" | "describe_network_insights_access_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_insights_access_scopes::invoke(context, input)); future.await }
        "DescribeNetworkInsightsAnalyses" | "describe_network_insights_analyses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_insights_analyses::invoke(context, input)); future.await }
        "DescribeNetworkInsightsPaths" | "describe_network_insights_paths" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_insights_paths::invoke(context, input)); future.await }
        "DescribeNetworkInterfacePermissions" | "describe_network_interface_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_interface_permissions::invoke(context, input)); future.await }
        "DescribeNetworkInterfaces" | "describe_network_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_network_interfaces::invoke(context, input)); future.await }
        "DescribeNetworkingFlexCostAllocationPolicies" | "describe_networking_flex_cost_allocation_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_networking_flex_cost_allocation_policies::invoke(context, input)); future.await }
        "DescribeNetworkingFlexCostAllocationPolicyAssociations" | "describe_networking_flex_cost_allocation_policy_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_networking_flex_cost_allocation_policy_associations::invoke(context, input)); future.await }
        "DescribeOutpostLags" | "describe_outpost_lags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_outpost_lags::invoke(context, input)); future.await }
        "DescribePlacementGroups" | "describe_placement_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_placement_groups::invoke(context, input)); future.await }
        "DescribePrincipalIdFormat" | "describe_principal_id_format" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_principal_id_format::invoke(context, input)); future.await }
        "DescribePublicIpv4Pools" | "describe_public_ipv4_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_public_ipv4_pools::invoke(context, input)); future.await }
        "DescribeRegions" | "describe_regions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_regions::invoke(context, input)); future.await }
        "DescribeReplaceRootVolumeTasks" | "describe_replace_root_volume_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replace_root_volume_tasks::invoke(context, input)); future.await }
        "DescribeReservedInstances" | "describe_reserved_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_instances::invoke(context, input)); future.await }
        "DescribeReservedInstancesListings" | "describe_reserved_instances_listings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_instances_listings::invoke(context, input)); future.await }
        "DescribeReservedInstancesModifications" | "describe_reserved_instances_modifications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_instances_modifications::invoke(context, input)); future.await }
        "DescribeRouteServerEndpoints" | "describe_route_server_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_route_server_endpoints::invoke(context, input)); future.await }
        "DescribeRouteServerPeers" | "describe_route_server_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_route_server_peers::invoke(context, input)); future.await }
        "DescribeRouteServers" | "describe_route_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_route_servers::invoke(context, input)); future.await }
        "DescribeRouteTables" | "describe_route_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_route_tables::invoke(context, input)); future.await }
        "DescribeScheduledInstances" | "describe_scheduled_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_scheduled_instances::invoke(context, input)); future.await }
        "DescribeSecondaryInterfaces" | "describe_secondary_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_interfaces::invoke(context, input)); future.await }
        "DescribeSecondaryNetworkAclAssociations" | "describe_secondary_network_acl_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_network_acl_associations::invoke(context, input)); future.await }
        "DescribeSecondaryNetworkAclEntries" | "describe_secondary_network_acl_entries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_network_acl_entries::invoke(context, input)); future.await }
        "DescribeSecondaryNetworkAcls" | "describe_secondary_network_acls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_network_acls::invoke(context, input)); future.await }
        "DescribeSecondaryNetworks" | "describe_secondary_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_networks::invoke(context, input)); future.await }
        "DescribeSecondarySubnets" | "describe_secondary_subnets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_secondary_subnets::invoke(context, input)); future.await }
        "DescribeSecurityGroupRules" | "describe_security_group_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_security_group_rules::invoke(context, input)); future.await }
        "DescribeSecurityGroupVpcAssociations" | "describe_security_group_vpc_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_security_group_vpc_associations::invoke(context, input)); future.await }
        "DescribeSecurityGroups" | "describe_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_security_groups::invoke(context, input)); future.await }
        "DescribeServiceLinkVirtualInterfaces" | "describe_service_link_virtual_interfaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_service_link_virtual_interfaces::invoke(context, input)); future.await }
        "DescribeSnapshotTierStatus" | "describe_snapshot_tier_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshot_tier_status::invoke(context, input)); future.await }
        "DescribeSnapshots" | "describe_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshots::invoke(context, input)); future.await }
        "DescribeSpotDatafeedSubscription" | "describe_spot_datafeed_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_spot_datafeed_subscription::invoke(context, input)); future.await }
        "DescribeStaleSecurityGroups" | "describe_stale_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_stale_security_groups::invoke(context, input)); future.await }
        "DescribeSubnets" | "describe_subnets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_subnets::invoke(context, input)); future.await }
        "DescribeTags" | "describe_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_tags::invoke(context, input)); future.await }
        "DescribeTrafficMirrorFilterRules" | "describe_traffic_mirror_filter_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_traffic_mirror_filter_rules::invoke(context, input)); future.await }
        "DescribeTrafficMirrorFilters" | "describe_traffic_mirror_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_traffic_mirror_filters::invoke(context, input)); future.await }
        "DescribeTrafficMirrorSessions" | "describe_traffic_mirror_sessions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_traffic_mirror_sessions::invoke(context, input)); future.await }
        "DescribeTrafficMirrorTargets" | "describe_traffic_mirror_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_traffic_mirror_targets::invoke(context, input)); future.await }
        "DescribeTransitGatewayAttachments" | "describe_transit_gateway_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_attachments::invoke(context, input)); future.await }
        "DescribeTransitGatewayConnectPeers" | "describe_transit_gateway_connect_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_connect_peers::invoke(context, input)); future.await }
        "DescribeTransitGatewayConnects" | "describe_transit_gateway_connects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_connects::invoke(context, input)); future.await }
        "DescribeTransitGatewayMeteringPolicies" | "describe_transit_gateway_metering_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_metering_policies::invoke(context, input)); future.await }
        "DescribeTransitGatewayMulticastDomains" | "describe_transit_gateway_multicast_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_multicast_domains::invoke(context, input)); future.await }
        "DescribeTransitGatewayNetworkFunctionAttachments" | "describe_transit_gateway_network_function_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_network_function_attachments::invoke(context, input)); future.await }
        "DescribeTransitGatewayPeeringAttachments" | "describe_transit_gateway_peering_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_peering_attachments::invoke(context, input)); future.await }
        "DescribeTransitGatewayPolicyTables" | "describe_transit_gateway_policy_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_policy_tables::invoke(context, input)); future.await }
        "DescribeTransitGatewayRouteTableAnnouncements" | "describe_transit_gateway_route_table_announcements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_route_table_announcements::invoke(context, input)); future.await }
        "DescribeTransitGatewayRouteTables" | "describe_transit_gateway_route_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_route_tables::invoke(context, input)); future.await }
        "DescribeTransitGatewayVpcAttachments" | "describe_transit_gateway_vpc_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateway_vpc_attachments::invoke(context, input)); future.await }
        "DescribeTransitGateways" | "describe_transit_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_transit_gateways::invoke(context, input)); future.await }
        "DescribeTrunkInterfaceAssociations" | "describe_trunk_interface_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trunk_interface_associations::invoke(context, input)); future.await }
        "DescribeVerifiedAccessEndpoints" | "describe_verified_access_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_access_endpoints::invoke(context, input)); future.await }
        "DescribeVerifiedAccessGroups" | "describe_verified_access_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_access_groups::invoke(context, input)); future.await }
        "DescribeVerifiedAccessInstanceLoggingConfigurations" | "describe_verified_access_instance_logging_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_access_instance_logging_configurations::invoke(context, input)); future.await }
        "DescribeVerifiedAccessInstances" | "describe_verified_access_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_access_instances::invoke(context, input)); future.await }
        "DescribeVerifiedAccessTrustProviders" | "describe_verified_access_trust_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_verified_access_trust_providers::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayAllowedAdvertisements" | "describe_virtual_edge_network_gateway_allowed_advertisements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_allowed_advertisements::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayRouteTableAssociations" | "describe_virtual_edge_network_gateway_route_table_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_route_table_associations::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayRouteTableFib" | "describe_virtual_edge_network_gateway_route_table_fib" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_route_table_fib::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayRouteTableRib" | "describe_virtual_edge_network_gateway_route_table_rib" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_route_table_rib::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayRouteTables" | "describe_virtual_edge_network_gateway_route_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_route_tables::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGatewayRoutes" | "describe_virtual_edge_network_gateway_routes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateway_routes::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkGateways" | "describe_virtual_edge_network_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_gateways::invoke(context, input)); future.await }
        "DescribeVirtualEdgeNetworkRouteServerPeers" | "describe_virtual_edge_network_route_server_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_virtual_edge_network_route_server_peers::invoke(context, input)); future.await }
        "DescribeVolumeStatus" | "describe_volume_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_volume_status::invoke(context, input)); future.await }
        "DescribeVolumes" | "describe_volumes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_volumes::invoke(context, input)); future.await }
        "DescribeVolumesModifications" | "describe_volumes_modifications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_volumes_modifications::invoke(context, input)); future.await }
        "DescribeVpcBlockPublicAccessExclusions" | "describe_vpc_block_public_access_exclusions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_block_public_access_exclusions::invoke(context, input)); future.await }
        "DescribeVpcBlockPublicAccessOptions" | "describe_vpc_block_public_access_options" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_block_public_access_options::invoke(context, input)); future.await }
        "DescribeVpcClassicLink" | "describe_vpc_classic_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_classic_link::invoke(context, input)); future.await }
        "DescribeVpcClassicLinkDnsSupport" | "describe_vpc_classic_link_dns_support" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_classic_link_dns_support::invoke(context, input)); future.await }
        "DescribeVpcEncryptionControls" | "describe_vpc_encryption_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_encryption_controls::invoke(context, input)); future.await }
        "DescribeVpcEndpointAssociations" | "describe_vpc_endpoint_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoint_associations::invoke(context, input)); future.await }
        "DescribeVpcEndpointConnectionNotifications" | "describe_vpc_endpoint_connection_notifications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoint_connection_notifications::invoke(context, input)); future.await }
        "DescribeVpcEndpointConnections" | "describe_vpc_endpoint_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoint_connections::invoke(context, input)); future.await }
        "DescribeVpcEndpointServiceConfigurations" | "describe_vpc_endpoint_service_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoint_service_configurations::invoke(context, input)); future.await }
        "DescribeVpcEndpointServicePermissions" | "describe_vpc_endpoint_service_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoint_service_permissions::invoke(context, input)); future.await }
        "DescribeVpcEndpoints" | "describe_vpc_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_endpoints::invoke(context, input)); future.await }
        "DescribeVpcPeeringConnections" | "describe_vpc_peering_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_peering_connections::invoke(context, input)); future.await }
        "DescribeVpcs" | "describe_vpcs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpcs::invoke(context, input)); future.await }
        "DescribeVpnConcentrators" | "describe_vpn_concentrators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpn_concentrators::invoke(context, input)); future.await }
        "DescribeVpnConnections" | "describe_vpn_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpn_connections::invoke(context, input)); future.await }
        "DescribeVpnGateways" | "describe_vpn_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpn_gateways::invoke(context, input)); future.await }
        "GetAssociatedIpv6PoolCidrs" | "get_associated_ipv6_pool_cidrs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_associated_ipv6_pool_cidrs::invoke(context, input)); future.await }
        "GetClientVpnEndpointAuthorizationPolicy" | "get_client_vpn_endpoint_authorization_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_client_vpn_endpoint_authorization_policy::invoke(context, input)); future.await }
        "GetDeclarativePoliciesReportSummary" | "get_declarative_policies_report_summary" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_declarative_policies_report_summary::invoke(context, input)); future.await }
        "GetGroupsForCapacityReservation" | "get_groups_for_capacity_reservation" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_groups_for_capacity_reservation::invoke(context, input)); future.await }
        "GetIpamPoolAllocations" | "get_ipam_pool_allocations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_ipam_pool_allocations::invoke(context, input)); future.await }
        "GetIpamPoolCidrs" | "get_ipam_pool_cidrs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_ipam_pool_cidrs::invoke(context, input)); future.await }
        "GetIpamResourceCidrs" | "get_ipam_resource_cidrs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_ipam_resource_cidrs::invoke(context, input)); future.await }
        "GetNetworkInsightsAccessScopeAnalysisFindings" | "get_network_insights_access_scope_analysis_findings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_network_insights_access_scope_analysis_findings::invoke(context, input)); future.await }
        "GetNetworkInsightsAccessScopeContent" | "get_network_insights_access_scope_content" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_network_insights_access_scope_content::invoke(context, input)); future.await }
        "GetNetworkingFlexCostAllocationPolicyVersions" | "get_networking_flex_cost_allocation_policy_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_networking_flex_cost_allocation_policy_versions::invoke(context, input)); future.await }
        "GetRouteServerAssociations" | "get_route_server_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_route_server_associations::invoke(context, input)); future.await }
        "GetRouteServerPropagations" | "get_route_server_propagations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_route_server_propagations::invoke(context, input)); future.await }
        "GetSecurityGroupsForVpc" | "get_security_groups_for_vpc" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_security_groups_for_vpc::invoke(context, input)); future.await }
        "GetTransitGatewayAttachmentNatConfiguration" | "get_transit_gateway_attachment_nat_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_transit_gateway_attachment_nat_configuration::invoke(context, input)); future.await }
        "GetTransitGatewayAttachmentPropagations" | "get_transit_gateway_attachment_propagations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_transit_gateway_attachment_propagations::invoke(context, input)); future.await }
        "GetTransitGatewayPolicyTableAssociations" | "get_transit_gateway_policy_table_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_transit_gateway_policy_table_associations::invoke(context, input)); future.await }
        "GetTransitGatewayPrefixListReferences" | "get_transit_gateway_prefix_list_references" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_transit_gateway_prefix_list_references::invoke(context, input)); future.await }
        "GetTransitGatewayRouteTableAssociations" | "get_transit_gateway_route_table_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_transit_gateway_route_table_associations::invoke(context, input)); future.await }
        "GetVpcResourcesBlockingEncryptionEnforcement" | "get_vpc_resources_blocking_encryption_enforcement" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_resources_blocking_encryption_enforcement::invoke(context, input)); future.await }
        "ListImagesInRecycleBin" | "list_images_in_recycle_bin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_images_in_recycle_bin::invoke(context, input)); future.await }
        "ListSnapshotsInRecycleBin" | "list_snapshots_in_recycle_bin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_snapshots_in_recycle_bin::invoke(context, input)); future.await }
        "ListVolumesInRecycleBin" | "list_volumes_in_recycle_bin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_volumes_in_recycle_bin::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ec2"))),
    }
}
