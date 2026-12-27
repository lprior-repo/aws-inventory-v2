use super::support::*;

plans! { part_0 {
    ("GetGateway", project!(
            super::regional_arn("Gateway", "GatewayArn", None)?, ["GatewayArn"],
            expand: from_binding("GatewayArn", "ListGateways", "GatewayArn")?)),
    ("GetHypervisor", project!(
            super::regional_arn("Hypervisor", "HypervisorArn", None)?, ["HypervisorArn"],
            expand: from_binding("HypervisorArn", "ListHypervisors", "HypervisorArn")?)),
    ("GetVirtualMachine", project!(
            super::regional_arn("VirtualMachine", "ResourceArn", None)?, ["ResourceArn"],
            expand: from_binding("ResourceArn", "ListVirtualMachines", "ResourceArn")?)),
    arn_listing("ListGateways", "Gateways", "GatewayArn", "NextToken")?,
    arn_listing("ListHypervisors", "Hypervisors", "HypervisorArn", "NextToken")?,
}}

plans! { part_1 {
    arn_listing("ListVirtualMachines", "VirtualMachines", "ResourceArn", "NextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AssociateGatewayToServer, CreateGateway, DeleteGateway, DeleteHypervisor,
    DisassociateGatewayFromServer, GetBandwidthRateLimitSchedule, GetHypervisorPropertyMappings,
    ImportHypervisorConfiguration, ListTagsForResource, PutBandwidthRateLimitSchedule,
    PutHypervisorPropertyMappings, PutMaintenanceStartTime, StartVirtualMachinesMetadataSync,
    TagResource, TestHypervisorConfiguration, UntagResource, UpdateGatewayInformation,
    UpdateGatewaySoftwareNow, UpdateHypervisor,
}
