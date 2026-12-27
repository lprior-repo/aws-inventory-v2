use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeAutoScalingConfiguration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "AutoScalingConfigurationArn",
                    "ListAutoScalingConfigurations",
                    "AutoScalingConfigurationArn",
                )?,
                queryable: vec![path("AutoScalingConfigurationArn")?],
                ..super::regional_arn(
                    "AutoScalingConfiguration",
                    "AutoScalingConfigurationArn",
                    None,
                )?
            },
        ),
        (
            "DescribeObservabilityConfiguration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "ObservabilityConfigurationArn",
                    "ListObservabilityConfigurations",
                    "ObservabilityConfigurationArn",
                )?,
                queryable: vec![path("ObservabilityConfigurationArn")?],
                ..super::regional_arn(
                    "ObservabilityConfiguration",
                    "ObservabilityConfigurationArn",
                    None,
                )?
            },
        ),
        (
            "DescribeService",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ServiceArn", "ListServices", "ServiceArn")?,
                queryable: vec![path("ServiceArn")?],
                exclude_response_members: vec![
                    path(
                        "Service.SourceConfiguration.CodeRepository.CodeConfiguration.CodeConfigurationValues.BuildCommand",
                    )?,
                    path(
                        "Service.SourceConfiguration.CodeRepository.CodeConfiguration.CodeConfigurationValues.StartCommand",
                    )?,
                    path(
                        "Service.SourceConfiguration.CodeRepository.CodeConfiguration.CodeConfigurationValues.RuntimeEnvironmentVariables",
                    )?,
                    path(
                        "Service.SourceConfiguration.CodeRepository.CodeConfiguration.CodeConfigurationValues.RuntimeEnvironmentSecrets",
                    )?,
                    path(
                        "Service.SourceConfiguration.ImageRepository.ImageConfiguration.StartCommand",
                    )?,
                    path(
                        "Service.SourceConfiguration.ImageRepository.ImageConfiguration.RuntimeEnvironmentVariables",
                    )?,
                    path(
                        "Service.SourceConfiguration.ImageRepository.ImageConfiguration.RuntimeEnvironmentSecrets",
                    )?,
                ],
                ..super::regional_arn("Service", "ServiceArn", None)?
            },
        ),
        (
            "DescribeVpcConnector",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("VpcConnectorArn", "ListVpcConnectors", "VpcConnectorArn")?,
                queryable: vec![path("VpcConnectorArn")?],
                ..super::regional_arn("VpcConnector", "VpcConnectorArn", None)?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeVpcIngressConnection",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "VpcIngressConnectionArn",
                    "ListVpcIngressConnections",
                    "VpcIngressConnectionArn",
                )?,
                queryable: vec![path("VpcIngressConnectionArn")?],
                ..super::regional_arn("VpcIngressConnection", "VpcIngressConnectionArn", None)?
            },
        ),
        (
            "ListAutoScalingConfigurations",
            OperationOverlay {
                fixed: [(path("LatestOnly")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("AutoScalingConfigurationArn")?],
                ..super::regional_arn(
                    "AutoScalingConfigurationSummaryList",
                    "AutoScalingConfigurationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing(
            "ListConnections",
            "ConnectionSummaryList",
            "ConnectionArn",
            "NextToken",
        )?,
        (
            "ListObservabilityConfigurations",
            OperationOverlay {
                fixed: [(path("LatestOnly")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("ObservabilityConfigurationArn")?],
                ..super::regional_arn(
                    "ObservabilityConfigurationSummaryList",
                    "ObservabilityConfigurationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing(
            "ListServices",
            "ServiceSummaryList",
            "ServiceArn",
            "NextToken",
        )?,
        arn_listing(
            "ListVpcConnectors",
            "VpcConnectors",
            "VpcConnectorArn",
            "NextToken",
        )?,
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![arn_listing(
        "ListVpcIngressConnections",
        "VpcIngressConnectionSummaryList",
        "VpcIngressConnectionArn",
        "NextToken",
    )?])
}

reviewed_deferrals! {
    "AssociateCustomDomain" => Requires(&["ServiceArn", "DomainName"], "Associate your own domain name with the App Runner subdomain URL of your App Runner service. After you call AssociateCustomDomain and receive a successful response, use the information in the CustomDomain record that's returned…"),
    "CreateAutoScalingConfiguration" => Requires(&["AutoScalingConfigurationName"], "Create an App Runner automatic scaling configuration resource. App Runner requires this resource when you create or update App Runner services and you require non-default auto scaling settings. You can share an auto scaling…"),
    "CreateConnection" => Requires(&["ConnectionName", "ProviderType"], "Create an App Runner connection resource. App Runner requires a connection resource when you create App Runner services that access private repositories from certain third-party providers. You can share a connection across…"),
    "CreateObservabilityConfiguration" => Requires(&["ObservabilityConfigurationName"], "Create an App Runner observability configuration resource. App Runner requires this resource when you create or update App Runner services and you want to enable non-default observability features. You can share an observability…"),
    "CreateService" => Requires(&["ServiceName", "SourceConfiguration"], "Create an App Runner service. After the service is created, the action also automatically starts a deployment. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations…"),
    "CreateVpcConnector" => Requires(&["VpcConnectorName", "Subnets"], "Create an App Runner VPC connector resource. App Runner requires this resource when you want to associate your App Runner service to a custom Amazon Virtual Private Cloud (Amazon VPC)."),
    "CreateVpcIngressConnection" => Requires(&["ServiceArn", "VpcIngressConnectionName", "IngressVpcConfiguration"], "Create an App Runner VPC Ingress Connection resource. App Runner requires this resource when you want to associate your App Runner service with an Amazon VPC endpoint."),
    "DeleteAutoScalingConfiguration" => Requires(&["AutoScalingConfigurationArn"], "Delete an App Runner automatic scaling configuration resource. You can delete a top level auto scaling configuration, a specific revision of one, or all revisions associated with the top level configuration. You can't delete the…"),
    "DeleteConnection" => Requires(&["ConnectionArn"], "Delete an App Runner connection. You must first ensure that there are no running App Runner services that use this connection. If there are any, the DeleteConnection action fails."),
    "DeleteObservabilityConfiguration" => Requires(&["ObservabilityConfigurationArn"], "Delete an App Runner observability configuration resource. You can delete a specific revision or the latest active revision. You can't delete a configuration that's used by one or more App Runner services."),
    "DeleteService" => Requires(&["ServiceArn"], "Delete an App Runner service. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations call to track the operation's progress. Make sure that you don't have any active…"),
    "DeleteVpcConnector" => Requires(&["VpcConnectorArn"], "Delete an App Runner VPC connector resource. You can't delete a connector that's used by one or more App Runner services."),
    "DeleteVpcIngressConnection" => Requires(&["VpcIngressConnectionArn"], "Delete an App Runner VPC Ingress Connection resource that's associated with an App Runner service. The VPC Ingress Connection must be in one of the following states to be deleted: AVAILABLE FAILED_CREATION FAILED_UPDATE…"),
    "DescribeCustomDomains" => Requires(&["ServiceArn"], "Return a description of custom domain names that are associated with an App Runner service."),
    "DisassociateCustomDomain" => Requires(&["ServiceArn", "DomainName"], "Disassociate a custom domain name from an App Runner service. Certificates tracking domain validity are associated with a custom domain and are stored in AWS Certificate Manager (ACM) . These certificates aren't deleted as part…"),
    "ListOperations" => Requires(&["ServiceArn"], "Return a list of operations that occurred on an App Runner service. The resulting list of OperationSummary objects is sorted in reverse chronological order. The first object on the list represents the last started operation."),
    "ListServicesForAutoScalingConfiguration" => Requires(&["AutoScalingConfigurationArn"], "Returns a list of the associated App Runner services using an auto scaling configuration."),
    "ListTagsForResource" => Requires(&["ResourceArn"], "List tags that are associated with for an App Runner resource. The response contains a list of tag key-value pairs."),
    "PauseService" => Requires(&["ServiceArn"], "Pause an active App Runner service. App Runner reduces compute capacity for the service to zero and loses state (for example, ephemeral storage is removed). This is an asynchronous operation. On a successful call, you can use the…"),
    "ResumeService" => Requires(&["ServiceArn"], "Resume an active App Runner service. App Runner provisions compute capacity for the service. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations call to track the…"),
    "StartDeployment" => Requires(&["ServiceArn"], "Initiate a manual deployment of the latest commit in a source code repository or the latest image in a source image repository to an App Runner service. For a source code repository, App Runner retrieves the commit and builds a…"),
    "TagResource" => Requires(&["ResourceArn", "Tags"], "Add tags to, or update the tag values of, an App Runner resource. A tag is a key-value pair."),
    "UntagResource" => Requires(&["ResourceArn", "TagKeys"], "Remove tags from an App Runner resource."),
    "UpdateDefaultAutoScalingConfiguration" => Requires(&["AutoScalingConfigurationArn"], "Update an auto scaling configuration to be the default. The existing default auto scaling configuration will be set to non-default automatically."),
    "UpdateService" => Requires(&["ServiceArn"], "Update an App Runner service. You can update the source configuration and instance configuration of the service. You can also update the ARN of the auto scaling configuration resource that's associated with the service. However,…"),
    "UpdateVpcIngressConnection" => Requires(&["VpcIngressConnectionArn", "IngressVpcConfiguration"], "Update an existing App Runner VPC Ingress Connection resource. The VPC Ingress Connection must be in one of the following states to be updated: AVAILABLE FAILED_CREATION FAILED_UPDATE"),
}
