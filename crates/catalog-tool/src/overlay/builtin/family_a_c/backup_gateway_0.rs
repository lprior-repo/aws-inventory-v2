service_policy! { "backup-gateway";
    calls plans [
        ("GetGateway", arn_expanded("Gateway", "GatewayArn", &None, &["GatewayArn"], ("GatewayArn", "ListGateways", "GatewayArn"))?),
        ("GetHypervisor", arn_expanded("Hypervisor", "HypervisorArn", &None, &["HypervisorArn"], ("HypervisorArn", "ListHypervisors", "HypervisorArn"))?),
        ("GetVirtualMachine", arn_expanded("VirtualMachine", "ResourceArn", &None, &["ResourceArn"], ("ResourceArn", "ListVirtualMachines", "ResourceArn"))?),
        arn_listing("ListGateways", "Gateways", "GatewayArn", "NextToken")?,
        arn_listing("ListHypervisors", "Hypervisors", "HypervisorArn", "NextToken")?,
        arn_listing("ListVirtualMachines", "VirtualMachines", "ResourceArn", "NextToken")?,
    ]
    model [
        AssociateGatewayToServer, CreateGateway, DeleteGateway, DeleteHypervisor,
        DisassociateGatewayFromServer, GetBandwidthRateLimitSchedule, GetHypervisorPropertyMappings,
        ImportHypervisorConfiguration, ListTagsForResource, PutBandwidthRateLimitSchedule,
        PutHypervisorPropertyMappings, PutMaintenanceStartTime, StartVirtualMachinesMetadataSync,
        TagResource, TestHypervisorConfiguration, UntagResource, UpdateGatewayInformation,
        UpdateGatewaySoftwareNow, UpdateHypervisor,
    ]
}
