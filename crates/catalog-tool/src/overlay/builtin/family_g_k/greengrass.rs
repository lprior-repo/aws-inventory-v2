const GREENGRASS_V1_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: AWS IoT Greengrass Version 1 reached full shutdown on October 7, 2026; definition, group, deployment and version listings are retired.";

reviewed_service! {
    "greengrass", vec![];
    defer GREENGRASS_V1_RETIRED => [
        GetAssociatedRole GetBulkDeploymentStatus GetConnectivityInfo GetConnectorDefinition
        GetConnectorDefinitionVersion GetCoreDefinition GetCoreDefinitionVersion GetDeploymentStatus
        GetDeviceDefinition GetDeviceDefinitionVersion GetFunctionDefinition
        GetFunctionDefinitionVersion GetGroup GetGroupCertificateAuthority
        GetGroupCertificateConfiguration GetGroupVersion GetLoggerDefinition GetLoggerDefinitionVersion
        GetResourceDefinition GetResourceDefinitionVersion GetServiceRoleForAccount
        GetSubscriptionDefinition GetSubscriptionDefinitionVersion GetThingRuntimeConfiguration
        ListBulkDeployments ListBulkDeploymentDetailedReports ListConnectorDefinitions
        ListConnectorDefinitionVersions ListCoreDefinitions ListCoreDefinitionVersions
        ListDeviceDefinitions ListDeviceDefinitionVersions ListDeployments ListFunctionDefinitions
        ListFunctionDefinitionVersions ListGroupCertificateAuthorities ListGroups ListGroupVersions
        ListLoggerDefinitions ListLoggerDefinitionVersions ListResourceDefinitions
        ListResourceDefinitionVersions ListSubscriptionDefinitions ListSubscriptionDefinitionVersions
        ListTagsForResource
    ];
    Mutating => [
        AssociateRoleToGroup AssociateServiceRoleToAccount CreateConnectorDefinition
        CreateConnectorDefinitionVersion CreateCoreDefinition CreateCoreDefinitionVersion
        CreateDeployment CreateDeviceDefinition CreateDeviceDefinitionVersion CreateFunctionDefinition
        CreateFunctionDefinitionVersion CreateGroup CreateGroupCertificateAuthority CreateGroupVersion
        CreateLoggerDefinition CreateLoggerDefinitionVersion CreateResourceDefinition
        CreateResourceDefinitionVersion CreateSoftwareUpdateJob CreateSubscriptionDefinition
        CreateSubscriptionDefinitionVersion DeleteConnectorDefinition DeleteCoreDefinition
        DeleteDeviceDefinition DeleteFunctionDefinition DeleteGroup DeleteLoggerDefinition
        DeleteResourceDefinition DeleteSubscriptionDefinition DisassociateRoleFromGroup
        DisassociateServiceRoleFromAccount ResetDeployments StartBulkDeployment StopBulkDeployment
        TagResource UntagResource UpdateConnectivityInfo UpdateConnectorDefinition UpdateCoreDefinition
        UpdateDeviceDefinition UpdateFunctionDefinition UpdateGroup UpdateGroupCertificateConfiguration
        UpdateLoggerDefinition UpdateResourceDefinition UpdateSubscriptionDefinition
        UpdateThingRuntimeConfiguration
    ];
}
