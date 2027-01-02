use crate::{
    classes::DenyReason,
    overlay::{
        self, Binding, ContextSource, Identity, IdentityChoice, IdentityField, IdentityLeaf,
        OverlayClass, Paginator, RequestRouting, Scope,
    },
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn operation<'a>(
    policies: &'a [overlay::ServiceOverlay],
    service: &str,
    name: &str,
) -> Result<&'a overlay::OperationOverlay, Box<dyn std::error::Error>> {
    policies
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or_else(|| format!("missing service {service}"))?
        .operations()
        .iter()
        .find(|(operation, _)| operation.as_str() == name)
        .map(|(_, plan)| plan)
        .ok_or_else(|| format!("missing operation {service}/{name}").into())
}

#[test]
fn account_global_tag_endpoints_keep_account_scope_and_s3_control_routing() -> TestResult {
    let policies = super::overlays()?;
    for (service, name) in [
        ("route-53-domains", "ListTagsForDomain"),
        ("route53-recovery-readiness", "ListTagsForResources"),
        ("route53-recovery-control-config", "ListTagsForResource"),
        ("savingsplans", "ListTagsForResource"),
        ("shield", "ListTagsForResource"),
        ("synthetics", "ListTagsForResource"),
    ] {
        assert_eq!(
            operation(&policies, service, name)?.scope,
            Some(Scope::Account)
        );
    }
    let s3_control = operation(&policies, "s3-control", "ListTagsForResource")?;
    assert_eq!(s3_control.scope, Some(Scope::Region));
    assert_eq!(s3_control.routing, RequestRouting::S3Control);
    Ok(())
}

#[test]
fn global_accelerator_port_mapping_identity_keeps_endpoint_group_and_socket_identity() -> TestResult
{
    let policies = super::overlays()?;
    let identity = operation(
        &policies,
        "global-accelerator",
        "ListCustomRoutingPortMappings",
    )?
    .identity
    .as_ref()
    .ok_or("missing port mapping identity")?;
    let Identity::CorrelatedKey(fields) = identity else {
        return Err("port mappings require a correlated identity".into());
    };
    let fields_iter = fields.iter().map(identity_field_path).collect::<Vec<_>>();
    assert_eq!(
        fields_iter,
        [
            ("request", "AcceleratorArn"),
            ("selected", "EndpointGroupArn"),
            ("selected", "AcceleratorPort"),
            ("selected", "EndpointId"),
            ("selected", "DestinationSocketAddress.IpAddress"),
            ("selected", "DestinationSocketAddress.Port"),
        ]
    );
    Ok(())
}

fn identity_field_path(field: &IdentityField) -> (&'static str, &str) {
    match field {
        IdentityField::Request(path) => ("request", path.as_str()),
        IdentityField::Selected(path) => ("selected", path.as_str()),
        _ => ("other", ""),
    }
}

#[test]
fn marketplace_agreement_search_covers_each_supported_type_and_party() -> TestResult {
    let policies = super::overlays()?;
    let branches = &operation(&policies, "marketplace-agreement", "SearchAgreements")?.branches;
    assert_eq!(branches.len(), 4);
    let expected = [
        (
            "purchaseagreement-proposer",
            "PurchaseAgreement",
            "Proposer",
        ),
        (
            "purchaseagreement-acceptor",
            "PurchaseAgreement",
            "Acceptor",
        ),
        (
            "principalpurchaseagreement-proposer",
            "PrincipalPurchaseAgreement",
            "Proposer",
        ),
        (
            "principalpurchaseagreement-acceptor",
            "PrincipalPurchaseAgreement",
            "Acceptor",
        ),
    ];
    for (branch, (discriminator, agreement_type, party)) in branches.iter().zip(expected) {
        assert_eq!(branch.discriminator, discriminator);
        assert_eq!(branch.scope, Scope::Account);
        let expected_filters = overlay::FixedValue::list([
            overlay::FixedValue::structure([
                ("name", overlay::FixedValue::String("AgreementType".into())),
                (
                    "values",
                    overlay::FixedValue::Strings(vec![agreement_type.into()]),
                ),
            ])?,
            overlay::FixedValue::structure([
                ("name", overlay::FixedValue::String("PartyType".into())),
                ("values", overlay::FixedValue::Strings(vec![party.into()])),
            ])?,
        ]);
        assert_eq!(
            branch.fixed.get(&overlay::MemberPath::new("filters")?),
            Some(&expected_filters)
        );
    }
    Ok(())
}

#[test]
fn cloudfront_connection_functions_cover_both_stages_and_key_them_separately() -> TestResult {
    let policies = super::overlays()?;
    let plan = operation(&policies, "cloudfront", "ListConnectionFunctions")?;
    assert_eq!(plan.branches.len(), 2);
    assert_eq!(
        plan.identity,
        Some(Identity::Key(vec![
            overlay::MemberPath::new("Id")?,
            overlay::MemberPath::new("Stage")?,
        ]))
    );
    assert_eq!(
        plan.branches
            .iter()
            .map(|branch| branch.discriminator.as_str())
            .collect::<Vec<_>>(),
        ["DEVELOPMENT", "LIVE"]
    );
    Ok(())
}

#[test]
fn cloudfront_legacy_list_paginators_follow_pinned_response_shapes() -> TestResult {
    let policies = super::overlays()?;
    for (name, output) in [
        ("ListCachePolicies", "CachePolicyList"),
        (
            "ListContinuousDeploymentPolicies",
            "ContinuousDeploymentPolicyList",
        ),
        (
            "ListFieldLevelEncryptionConfigs",
            "FieldLevelEncryptionList",
        ),
        (
            "ListFieldLevelEncryptionProfiles",
            "FieldLevelEncryptionProfileList",
        ),
        ("ListFunctions", "FunctionList"),
        ("ListKeyGroups", "KeyGroupList"),
        ("ListKeyValueStores", "KeyValueStoreList"),
        ("ListOriginRequestPolicies", "OriginRequestPolicyList"),
        ("ListResponseHeadersPolicies", "ResponseHeadersPolicyList"),
    ] {
        let plan = operation(&policies, "cloudfront", name)?;
        let Some(Paginator::Token(pair)) = plan.paginator.as_ref() else {
            return Err(format!("{name} is missing its cursor paginator").into());
        };
        assert_eq!(pair.input.as_str(), "Marker", "{name}");
        assert_eq!(
            pair.output.as_str(),
            format!("{output}.NextMarker"),
            "{name}"
        );
    }
    let distributions = operation(&policies, "cloudfront", "ListDistributions")?;
    assert!(
        matches!(distributions.paginator, Some(Paginator::Tokens { truncated: Some(ref path), .. }) if path.as_str() == "DistributionList.IsTruncated")
    );
    Ok(())
}

#[test]
fn elastic_ip_identity_prefers_allocation_id_and_falls_back_to_public_ip() -> TestResult {
    let policies = super::overlays()?;
    let identity = operation(&policies, "ec2", "DescribeAddresses")?
        .identity
        .as_ref()
        .ok_or("missing address identity")?;
    let Identity::Choice(IdentityChoice::Discriminated(branches)) = identity else {
        return Err("elastic IP identity is not discriminated".into());
    };
    assert_eq!(branches.len(), 2);
    assert_eq!(
        branches[0].predicate,
        overlay::IdentityPredicate::Present(overlay::MemberPath::new("AllocationId")?)
    );
    assert_eq!(
        branches[0].identity,
        IdentityLeaf::Key(vec![overlay::MemberPath::new("AllocationId")?])
    );
    assert_eq!(
        branches[1].predicate,
        overlay::IdentityPredicate::Present(overlay::MemberPath::new("PublicIp")?)
    );
    assert_eq!(
        branches[1].identity,
        IdentityLeaf::Key(vec![overlay::MemberPath::new("PublicIp")?])
    );
    Ok(())
}

#[test]
fn lambda_code_signing_function_list_selects_items_and_paginates() -> TestResult {
    let policies = super::overlays()?;
    let plan = operation(&policies, "lambda", "ListFunctionsByCodeSigningConfig")?;
    assert_eq!(plan.class, Some(OverlayClass::Expand));
    assert!(matches!(
        &plan.items,
        Some(overlay::ItemSelector::Member(path)) if path.as_str() == "FunctionArns"
    ));
    assert_eq!(plan.page_size, Some(50));
    assert!(matches!(plan.paginator, Some(Paginator::Token(_))));
    let functions = operation(&policies, "lambda", "ListFunctions")?;
    let [bulk_versions] = functions.additional_resources.as_slice() else {
        return Err("expected a single version emission for bulk Lambda inventory".into());
    };
    assert_eq!(bulk_versions.key, "function_versions");
    assert_eq!(Some(&bulk_versions.items), functions.items.as_ref());
    assert_eq!(Some(&bulk_versions.identity), functions.identity.as_ref());
    Ok(())
}

#[test]
fn kms_describe_key_is_read_only_and_expands_known_key_metadata() -> TestResult {
    let policies = super::overlays()?;
    let plan = operation(&policies, "kms", "DescribeKey")?;
    assert_eq!(plan.class, Some(OverlayClass::Expand));
    assert!(
        matches!(plan.bind.get(&overlay::MemberPath::new("KeyId")?), Some(Binding::From { operation, path }) if operation.as_str() == "ListKeys" && path.as_str() == "KeyArn")
    );
    Ok(())
}

#[test]
fn bound_read_only_operations_are_expand_and_mutations_are_denied() -> TestResult {
    let policies = super::overlays()?;
    for (service, name) in [
        ("eks", "DescribeCluster"),
        ("eks", "ListAccessEntries"),
        ("eks", "ListAddons"),
        ("eks", "ListFargateProfiles"),
        ("eks", "ListIdentityProviderConfigs"),
        ("eks", "ListNodegroups"),
        ("elastic-load-balancing-v2", "DescribeListeners"),
        ("elastic-load-balancing-v2", "DescribeRules"),
        ("lambda", "ListVersionsByFunction"),
    ] {
        assert_eq!(
            operation(&policies, service, name)?.class,
            Some(OverlayClass::Expand),
            "{service}/{name}"
        );
    }
    assert!(
        operation(&policies, "ec2", "DescribeReplaceRootVolumeTasks")?
            .bind
            .is_empty()
    );
    Ok(())
}

#[test]
fn multi_parent_expansions_reuse_correlated_parent_request_context() -> TestResult {
    let policies = super::overlays()?;
    for (service, operation_name, input, parent, source) in [
        ("amplify", "GetBranch", "appId", "ListBranches", "appId"),
        ("appsync", "ListResolvers", "apiId", "ListTypes", "apiId"),
        (
            "cognito-identity-provider",
            "ListClientMetadataURLs",
            "UserPoolId",
            "ListCIMDPolicies",
            "UserPoolId",
        ),
        (
            "devops-agent",
            "ListAssetFiles",
            "agentSpaceId",
            "ListAssets",
            "agentSpaceId",
        ),
        (
            "devops-agent",
            "ListAssetVersions",
            "agentSpaceId",
            "ListAssets",
            "agentSpaceId",
        ),
    ] {
        let plan = operation(&policies, service, operation_name)?;
        assert_eq!(
            plan.bind.get(&overlay::MemberPath::new(input)?),
            Some(&Binding::Context {
                operation: overlay::OperationName::new(parent)?,
                source: ContextSource::Request,
                path: overlay::MemberPath::new(source)?,
            }),
            "{service}/{operation_name}",
        );
    }
    let evs = operation(&policies, "evs", "ListVmEntitlements")?;
    for member in ["environmentId", "connectorId"] {
        assert_eq!(
            evs.bind.get(&overlay::MemberPath::new(member)?),
            Some(&Binding::From {
                operation: overlay::OperationName::new("ListEnvironmentConnectors")?,
                path: overlay::MemberPath::new(member)?,
            }),
        );
    }
    Ok(())
}

#[test]
fn bedrock_agent_children_enumerate_published_versions() -> TestResult {
    let policies = super::overlays()?;
    assert_eq!(
        operation(&policies, "bedrock-agent", "ListAgentVersions")?.class,
        Some(OverlayClass::Expand)
    );
    for name in [
        "ListAgentActionGroups",
        "ListAgentCollaborators",
        "ListAgentKnowledgeBases",
    ] {
        let plan = operation(&policies, "bedrock-agent", name)?;
        assert_eq!(plan.class, Some(OverlayClass::Expand), "{name}");
        assert_eq!(
            plan.bind.get(&overlay::MemberPath::new("agentVersion")?),
            Some(&Binding::From {
                operation: overlay::OperationName::new("ListAgentVersions")?,
                path: overlay::MemberPath::new("agentVersion")?,
            }),
            "{name}",
        );
    }
    assert!(matches!(
        operation(&policies, "sagemaker", "ListClusterExtensions")?.identity,
        Some(Identity::Arn(_))
    ));
    Ok(())
}

#[test]
fn scope_filters_cover_shared_owned_inventory_and_child_request_scope() -> TestResult {
    let policies = super::overlays()?;
    let endpoints = operation(&policies, "eventbridge", "ListEndpoints")?;
    assert_eq!(endpoints.scope, Some(Scope::Region));
    let images = operation(&policies, "appstream", "DescribeImages")?;
    let branches = &images.branches;
    assert_eq!(branches.len(), 2);
    for value in ["PRIVATE", "SHARED"] {
        assert!(branches.iter().any(|branch| {
            branch.fixed.get(&overlay::MemberPath::new("Type").unwrap())
                == Some(&overlay::FixedValue::String(value.to_owned()))
        }));
    }
    let firewall_rules = operation(&policies, "route53globalresolver", "ListFirewallRules")?;
    assert!(
        matches!(firewall_rules.identity, Some(Identity::CorrelatedKey(ref fields)) if fields.iter().any(|field| matches!(field, IdentityField::Request(path) if path.as_str() == "dnsViewId")))
    );
    Ok(())
}

#[test]
fn eks_child_expansions_use_the_documented_page_ceiling() -> TestResult {
    let policies = super::overlays()?;
    for name in [
        "DescribeCluster",
        "ListAccessEntries",
        "ListAddons",
        "ListFargateProfiles",
        "ListIdentityProviderConfigs",
        "ListNodegroups",
    ] {
        assert_eq!(
            operation(&policies, "eks", name)?.class,
            Some(OverlayClass::Expand),
            "{name}"
        );
    }
    for name in [
        "ListCapabilities",
        "ListClusters",
        "ListPodIdentityAssociations",
    ] {
        assert_eq!(
            operation(&policies, "eks", name)?.page_size,
            Some(100),
            "{name}"
        );
    }
    assert_eq!(
        operation(&policies, "elastic-load-balancing-v2", "DescribeListeners")?.class,
        Some(OverlayClass::Expand)
    );
    assert_eq!(
        operation(&policies, "elastic-load-balancing-v2", "DescribeRules")?.class,
        Some(OverlayClass::Expand)
    );
    assert_eq!(
        operation(&policies, "lambda", "ListVersionsByFunction")?.class,
        Some(OverlayClass::Expand)
    );
    Ok(())
}

#[test]
fn cloudwatch_anomaly_detector_identity_has_a_stable_fallback() -> TestResult {
    let policies = super::overlays()?;
    let plan = operation(&policies, "cloudwatch", "DescribeAnomalyDetectors")?;
    assert!(matches!(plan.identity, Some(Identity::Choice(_))));
    Ok(())
}

#[test]
fn selected_read_only_kms_and_other_services_are_not_mutating_denials() -> TestResult {
    let policies = super::overlays()?;
    for (service, name) in [
        ("kms", "DescribeKey"),
        ("quicksight", "DescribeTopicRefreshSchedule"),
        ("sagemaker", "GetScalingConfigurationRecommendation"),
        ("supplychain", "GetDataIntegrationEvent"),
        ("supplychain", "GetDataIntegrationFlow"),
        ("supplychain", "GetDataLakeDataset"),
        ("supplychain", "GetDataLakeNamespace"),
        ("supplychain", "GetInstance"),
        ("supplychain", "ListDataIntegrationEvents"),
        ("supplychain", "ListDataIntegrationFlows"),
    ] {
        assert_ne!(
            operation(&policies, service, name)?.class,
            Some(OverlayClass::Deny(DenyReason::Mutating)),
            "{service}/{name}"
        );
    }
    for (service, name) in [
        ("opensearchserverless", "BatchGetCollection"),
        ("opensearchserverless", "BatchGetCollectionGroup"),
        ("opensearchserverless", "BatchGetEffectiveLifecyclePolicy"),
        ("opensearchserverless", "BatchGetLifecyclePolicy"),
        ("opensearchserverless", "BatchGetVpcEndpoint"),
        ("macie2", "BatchGetCustomDataIdentifiers"),
        ("marketplace-catalog", "BatchDescribeEntities"),
        ("mediaconnect", "BatchGetDestinationEndpoint"),
        ("mediaconnect", "BatchGetRouterInput"),
        ("mediaconnect", "BatchGetRouterNetworkInterface"),
        ("mediaconnect", "BatchGetRouterOutput"),
        ("mediaconnect", "BatchGetSourceEndpoint"),
    ] {
        assert_ne!(
            operation(&policies, service, name)?.class,
            Some(OverlayClass::Deny(DenyReason::Mutating)),
            "{service}/{name}"
        );
    }
    assert_eq!(
        operation(&policies, "location", "BatchGetDevicePosition")?.class,
        Some(OverlayClass::Deny(DenyReason::Content))
    );
    Ok(())
}

#[test]
fn all_reported_side_effecting_operations_are_denied_as_mutating() -> TestResult {
    let policies = super::overlays()?;
    for (service, name) in [
        ("pricing-plan-manager", "ApprovePaidSubscription"),
        ("pinpoint-sms-voice-v2", "VerifyDestinationNumber"),
        ("lightsail", "PeerVpc"),
        ("lightsail", "UnpeerVpc"),
        ("lightsail", "OpenInstancePublicPorts"),
        ("lightsail", "TestAlarm"),
        ("mgn", "MarkAsArchived"),
        ("mgn", "UnarchiveApplication"),
        ("mgn", "UnarchiveWave"),
        ("mturk", "ApproveAssignment"),
        ("opensearch", "InsightFeedback"),
        ("opensearch", "UpgradeDomain"),
        ("swf", "DeprecateActivityType"),
        ("swf", "UndeprecateActivityType"),
        ("swf", "DeprecateDomain"),
        ("swf", "DeprecateWorkflowType"),
        ("swf", "UndeprecateDomain"),
        ("swf", "UndeprecateWorkflowType"),
        ("swf", "PollForActivityTask"),
        ("swf", "PollForDecisionTask"),
        ("swf", "RespondActivityTaskCanceled"),
        ("swf", "RespondActivityTaskFailed"),
        ("swf", "RespondDecisionTaskCompleted"),
        ("swf", "RecordActivityTaskHeartbeat"),
        ("swf", "RespondActivityTaskCompleted"),
        ("swf", "SignalWorkflowExecution"),
        ("qconnect", "ActivateMessageTemplate"),
        ("qconnect", "DeactivateMessageTemplate"),
        ("ram", "PromotePermissionCreatedFromPolicy"),
        ("ram", "PromoteResourceShareCreatedFromPolicy"),
        ("rbin", "LockRule"),
        ("rbin", "UnlockRule"),
        ("rds-data", "CommitTransaction"),
        ("rds-data", "RollbackTransaction"),
        ("redshift", "AuthorizeDataShare"),
        ("redshift", "AuthorizeEndpointAccess"),
        ("redshift", "AuthorizeSnapshotAccess"),
        ("redshift", "DeauthorizeDataShare"),
        ("redshift-serverless", "ConvertRecoveryPointToSnapshot"),
        ("rekognition", "IndexFaces"),
        ("rekognition", "DistributeDatasetEntries"),
        ("resiliencehub", "PublishAppVersion"),
        ("resiliencehub", "ResolveAppVersionResources"),
        ("route-53-domains", "PushDomain"),
        ("route-53-domains", "RenewDomain"),
        ("route-53-domains", "ResendOperationAuthorization"),
        ("route-53-domains", "ResendContactReachabilityEmail"),
        ("route-53-domains", "TransferDomain"),
        ("s3-control", "DissociateAccessGrantsIdentityCenter"),
        ("s3tables", "CompleteTableMigration"),
        ("s3tables", "RenameTable"),
        ("s3tables", "SyncTableMigration"),
        ("sagemaker", "BatchReplaceClusterNodes"),
        ("sagemaker", "ExtendTrainingPlan"),
        ("sagemaker", "RetryPipelineExecution"),
        ("s3-control", "CreateAccessPoint"),
        ("s3tables", "CreateTableBucket"),
        ("sagemaker", "CreateEndpoint"),
        ("sagemakerjobruntime", "CompleteRollout"),
        ("secrets-manager", "ReplicateSecretToRegions"),
        ("security-ir", "CloseCase"),
        ("securityagent", "InitiateProviderRegistration"),
        ("securityagent", "VerifyTargetDomain"),
        ("securityhub", "BatchUpdateFindings"),
        ("serverlessapplicationrepository", "CreateApplication"),
        (
            "service-catalog",
            "NotifyProvisionProductEngineWorkflowResult",
        ),
        (
            "service-catalog",
            "NotifyTerminateProvisionedProductEngineWorkflowResult",
        ),
        (
            "service-catalog",
            "NotifyUpdateProvisionedProductEngineWorkflowResult",
        ),
        ("service-catalog-appregistry", "SyncResource"),
        ("ses", "SendEmail"),
        ("socialmessaging", "DeprecateWhatsAppFlow"),
        ("socialmessaging", "PostWhatsAppMessageMedia"),
        ("socialmessaging", "PublishWhatsAppFlow"),
        ("ssm", "SendCommand"),
        ("ssm-contacts", "ActivateContactChannel"),
        ("ssm-contacts", "DeactivateContactChannel"),
        ("ssm", "LabelParameterVersion"),
        ("storage-gateway", "ActivateGateway"),
        ("storage-gateway", "AssignTapePool"),
        ("storage-gateway", "RefreshCache"),
        ("storage-gateway", "ShutdownGateway"),
        ("support", "CompleteAttachmentUpload"),
        ("support", "RefreshTrustedAdvisorCheck"),
        ("support", "ResolveCase"),
    ] {
        assert_eq!(
            operation(&policies, service, name)?.class,
            Some(OverlayClass::Deny(DenyReason::Mutating)),
            "{service}/{name}"
        );
    }
    Ok(())
}

#[test]
fn ec2_describe_regions_runs_once_in_home_region() -> TestResult {
    let policies = super::overlays()?;
    let regions = operation(&policies, "ec2", "DescribeRegions")?;
    assert_eq!(regions.scope, Some(Scope::HomeRegion));
    assert_eq!(regions.class, Some(OverlayClass::Enumerate));
    Ok(())
}

#[test]
fn ec2_root_lists_use_model_maximum_page_size() -> TestResult {
    let policies = super::overlays()?;
    for name in ["DescribeVpcs", "DescribeSubnets", "DescribeSecurityGroups"] {
        assert_eq!(
            operation(&policies, "ec2", name)?.page_size,
            Some(1000),
            "ec2/{name}"
        );
    }
    Ok(())
}
