use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateCustomDomain",
            deferred_missing_binding(
                &["ServiceArn", "DomainName"],
                "Associate your own domain name with the App Runner subdomain URL of your App Runner service. After you call AssociateCustomDomain and receive a successful response, use the information in the CustomDomain record that's returned…",
            ),
        ),
        (
            "CreateAutoScalingConfiguration",
            deferred_missing_binding(
                &["AutoScalingConfigurationName"],
                "Create an App Runner automatic scaling configuration resource. App Runner requires this resource when you create or update App Runner services and you require non-default auto scaling settings. You can share an auto scaling…",
            ),
        ),
        (
            "CreateConnection",
            deferred_missing_binding(
                &["ConnectionName", "ProviderType"],
                "Create an App Runner connection resource. App Runner requires a connection resource when you create App Runner services that access private repositories from certain third-party providers. You can share a connection across…",
            ),
        ),
        (
            "CreateObservabilityConfiguration",
            deferred_missing_binding(
                &["ObservabilityConfigurationName"],
                "Create an App Runner observability configuration resource. App Runner requires this resource when you create or update App Runner services and you want to enable non-default observability features. You can share an observability…",
            ),
        ),
        (
            "CreateService",
            deferred_missing_binding(
                &["ServiceName", "SourceConfiguration"],
                "Create an App Runner service. After the service is created, the action also automatically starts a deployment. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations…",
            ),
        ),
        (
            "CreateVpcConnector",
            deferred_missing_binding(
                &["VpcConnectorName", "Subnets"],
                "Create an App Runner VPC connector resource. App Runner requires this resource when you want to associate your App Runner service to a custom Amazon Virtual Private Cloud (Amazon VPC).",
            ),
        ),
        (
            "CreateVpcIngressConnection",
            deferred_missing_binding(
                &[
                    "ServiceArn",
                    "VpcIngressConnectionName",
                    "IngressVpcConfiguration",
                ],
                "Create an App Runner VPC Ingress Connection resource. App Runner requires this resource when you want to associate your App Runner service with an Amazon VPC endpoint.",
            ),
        ),
        (
            "DeleteAutoScalingConfiguration",
            deferred_missing_binding(
                &["AutoScalingConfigurationArn"],
                "Delete an App Runner automatic scaling configuration resource. You can delete a top level auto scaling configuration, a specific revision of one, or all revisions associated with the top level configuration. You can't delete the…",
            ),
        ),
        (
            "DeleteConnection",
            deferred_missing_binding(
                &["ConnectionArn"],
                "Delete an App Runner connection. You must first ensure that there are no running App Runner services that use this connection. If there are any, the DeleteConnection action fails.",
            ),
        ),
        (
            "DeleteObservabilityConfiguration",
            deferred_missing_binding(
                &["ObservabilityConfigurationArn"],
                "Delete an App Runner observability configuration resource. You can delete a specific revision or the latest active revision. You can't delete a configuration that's used by one or more App Runner services.",
            ),
        ),
        (
            "DeleteService",
            deferred_missing_binding(
                &["ServiceArn"],
                "Delete an App Runner service. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations call to track the operation's progress. Make sure that you don't have any active…",
            ),
        ),
        (
            "DeleteVpcConnector",
            deferred_missing_binding(
                &["VpcConnectorArn"],
                "Delete an App Runner VPC connector resource. You can't delete a connector that's used by one or more App Runner services.",
            ),
        ),
        (
            "DeleteVpcIngressConnection",
            deferred_missing_binding(
                &["VpcIngressConnectionArn"],
                "Delete an App Runner VPC Ingress Connection resource that's associated with an App Runner service. The VPC Ingress Connection must be in one of the following states to be deleted: AVAILABLE FAILED_CREATION FAILED_UPDATE…",
            ),
        ),
        (
            "DescribeAutoScalingConfiguration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("AutoScalingConfigurationArn")?,
                    Binding::From {
                        operation: name("ListAutoScalingConfigurations")?,
                        path: path("AutoScalingConfigurationArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("AutoScalingConfigurationArn")?],
                ..read(
                    "AutoScalingConfiguration",
                    Identity::Arn(path("AutoScalingConfigurationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeCustomDomains",
            deferred_missing_binding(
                &["ServiceArn"],
                "Return a description of custom domain names that are associated with an App Runner service.",
            ),
        ),
        (
            "DescribeObservabilityConfiguration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ObservabilityConfigurationArn")?,
                    Binding::From {
                        operation: name("ListObservabilityConfigurations")?,
                        path: path("ObservabilityConfigurationArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ObservabilityConfigurationArn")?],
                ..read(
                    "ObservabilityConfiguration",
                    Identity::Arn(path("ObservabilityConfigurationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeService",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ServiceArn")?,
                    Binding::From {
                        operation: name("ListServices")?,
                        path: path("ServiceArn")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                ..read(
                    "Service",
                    Identity::Arn(path("ServiceArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeVpcConnector",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("VpcConnectorArn")?,
                    Binding::From {
                        operation: name("ListVpcConnectors")?,
                        path: path("VpcConnectorArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("VpcConnectorArn")?],
                ..read(
                    "VpcConnector",
                    Identity::Arn(path("VpcConnectorArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
                bind: [(
                    path("VpcIngressConnectionArn")?,
                    Binding::From {
                        operation: name("ListVpcIngressConnections")?,
                        path: path("VpcIngressConnectionArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("VpcIngressConnectionArn")?],
                ..read(
                    "VpcIngressConnection",
                    Identity::Arn(path("VpcIngressConnectionArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DisassociateCustomDomain",
            deferred_missing_binding(
                &["ServiceArn", "DomainName"],
                "Disassociate a custom domain name from an App Runner service. Certificates tracking domain validity are associated with a custom domain and are stored in AWS Certificate Manager (ACM) . These certificates aren't deleted as part…",
            ),
        ),
        (
            "ListAutoScalingConfigurations",
            OperationOverlay {
                fixed: [(path("LatestOnly")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("AutoScalingConfigurationArn")?],
                ..read(
                    "AutoScalingConfigurationSummaryList",
                    Identity::Arn(path("AutoScalingConfigurationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListConnections",
            OperationOverlay {
                queryable: vec![path("ConnectionArn")?],
                ..read(
                    "ConnectionSummaryList",
                    Identity::Arn(path("ConnectionArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListObservabilityConfigurations",
            OperationOverlay {
                fixed: [(path("LatestOnly")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("ObservabilityConfigurationArn")?],
                ..read(
                    "ObservabilityConfigurationSummaryList",
                    Identity::Arn(path("ObservabilityConfigurationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListOperations",
            deferred_missing_binding(
                &["ServiceArn"],
                "Return a list of operations that occurred on an App Runner service. The resulting list of OperationSummary objects is sorted in reverse chronological order. The first object on the list represents the last started operation.",
            ),
        ),
        (
            "ListServices",
            OperationOverlay {
                queryable: vec![path("ServiceArn")?],
                ..read(
                    "ServiceSummaryList",
                    Identity::Arn(path("ServiceArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListServicesForAutoScalingConfiguration",
            deferred_missing_binding(
                &["AutoScalingConfigurationArn"],
                "Returns a list of the associated App Runner services using an auto scaling configuration.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "List tags that are associated with for an App Runner resource. The response contains a list of tag key-value pairs.",
            ),
        ),
        (
            "ListVpcConnectors",
            OperationOverlay {
                queryable: vec![path("VpcConnectorArn")?],
                ..read(
                    "VpcConnectors",
                    Identity::Arn(path("VpcConnectorArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListVpcIngressConnections",
            OperationOverlay {
                queryable: vec![path("VpcIngressConnectionArn")?],
                ..read(
                    "VpcIngressConnectionSummaryList",
                    Identity::Arn(path("VpcIngressConnectionArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "PauseService",
            deferred_missing_binding(
                &["ServiceArn"],
                "Pause an active App Runner service. App Runner reduces compute capacity for the service to zero and loses state (for example, ephemeral storage is removed). This is an asynchronous operation. On a successful call, you can use the…",
            ),
        ),
        (
            "ResumeService",
            deferred_missing_binding(
                &["ServiceArn"],
                "Resume an active App Runner service. App Runner provisions compute capacity for the service. This is an asynchronous operation. On a successful call, you can use the returned OperationId and the ListOperations call to track the…",
            ),
        ),
        (
            "StartDeployment",
            deferred_missing_binding(
                &["ServiceArn"],
                "Initiate a manual deployment of the latest commit in a source code repository or the latest image in a source image repository to an App Runner service. For a source code repository, App Runner retrieves the commit and builds a…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Add tags to, or update the tag values of, an App Runner resource. A tag is a key-value pair.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Remove tags from an App Runner resource.",
            ),
        ),
        (
            "UpdateDefaultAutoScalingConfiguration",
            deferred_missing_binding(
                &["AutoScalingConfigurationArn"],
                "Update an auto scaling configuration to be the default. The existing default auto scaling configuration will be set to non-default automatically.",
            ),
        ),
        (
            "UpdateService",
            deferred_missing_binding(
                &["ServiceArn"],
                "Update an App Runner service. You can update the source configuration and instance configuration of the service. You can also update the ARN of the auto scaling configuration resource that's associated with the service. However,…",
            ),
        ),
        (
            "UpdateVpcIngressConnection",
            deferred_missing_binding(
                &["VpcIngressConnectionArn", "IngressVpcConfiguration"],
                "Update an existing App Runner VPC Ingress Connection resource. The VPC Ingress Connection must be in one of the following states to be updated: AVAILABLE FAILED_CREATION FAILED_UPDATE",
            ),
        ),
    ])
}
