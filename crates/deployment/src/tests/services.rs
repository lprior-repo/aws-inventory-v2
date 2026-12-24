//! Account-level service records (DHCP option sets, Config rules, GuardDuty,
//! Security Hub, KMS keys) with the shapes the saved sweep stored. Each test
//! names the exact decision so a regressed rule fails it.

use super::*;

/// Classifies one record alone in the test account and Region.
fn decide(kind: &str, value: &Value) -> Result<Deployment> {
    let catalog = Catalog::open(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    let record = Record::encode(value)?;
    let row = stored(kind, record.as_bytes());
    let mut evidence = Evidence::default();
    evidence.observe(row, catalog)?;
    Ok(classify(row, catalog, &evidence)?)
}

#[test]
fn ebs_snapshots_distinguish_owned_live_shared_recycled_and_unknown() -> Result<()> {
    let kind = "AWS::EC2::Snapshot";
    let snapshot = |owner: &str, state: &str| {
        map(vec![
            ("OwnerId", text_value(owner)),
            ("State", text_value(state)),
        ])
    };
    for state in ["pending", "completed", "recovering"] {
        assert_eq!(
            decide(kind, &snapshot(ACCOUNT, state))?,
            Deployment::Deployed
        );
    }
    for state in ["error", "recoverable"] {
        assert_eq!(
            decide(kind, &snapshot(ACCOUNT, state))?,
            Deployment::Excluded
        );
    }
    assert_eq!(
        decide(kind, &snapshot("123456789012", "completed"))?,
        Deployment::Excluded
    );
    for uncertain in [
        snapshot(ACCOUNT, "future-state"),
        snapshot("unknown-owner", "completed"),
        map(vec![("State", text_value("completed"))]),
        map(vec![("OwnerId", text_value(ACCOUNT))]),
    ] {
        assert_eq!(decide(kind, &uncertain)?, Deployment::Unclassified);
    }
    Ok(())
}

#[test]
fn efs_file_system_counts_only_known_live_caller_owned_resources() -> Result<()> {
    let kind = "AWS::EFS::FileSystem";
    for state in ["creating", "available", "updating", "deleting"] {
        let owner = map(vec![
            ("LifeCycleState", text_value(state)),
            ("OwnerId", text_value(ACCOUNT)),
        ]);
        assert_eq!(decide(kind, &owner)?, Deployment::Deployed, "{state}");
    }
    let other = map(vec![
        ("LifeCycleState", text_value("available")),
        ("OwnerId", text_value("123456789012")),
    ]);
    assert_eq!(decide(kind, &other)?, Deployment::Excluded);
    let deleted = map(vec![
        ("LifeCycleState", text_value("deleted")),
        ("OwnerId", text_value(ACCOUNT)),
    ]);
    assert_eq!(decide(kind, &deleted)?, Deployment::Excluded);
    for state in ["error", "future-state"] {
        let ambiguous = map(vec![
            ("LifeCycleState", text_value(state)),
            ("OwnerId", text_value(ACCOUNT)),
        ]);
        assert_eq!(decide(kind, &ambiguous)?, Deployment::Unclassified);
    }
    let missing_state = map(vec![("OwnerId", text_value(ACCOUNT))]);
    let missing_owner = map(vec![("LifeCycleState", text_value("available"))]);
    assert_eq!(decide(kind, &missing_state)?, Deployment::Unclassified);
    assert_eq!(decide(kind, &missing_owner)?, Deployment::Unclassified);
    Ok(())
}

fn dhcp(configurations: &[(&str, &[&str])]) -> Value {
    let configurations = configurations
        .iter()
        .map(|(key, values)| {
            map(vec![
                ("Key", text_value(key)),
                (
                    "Values",
                    Value::List(
                        values
                            .iter()
                            .map(|value| map(vec![("Value", text_value(value))]))
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();
    map(vec![
        ("DhcpConfigurations", Value::List(configurations)),
        ("DhcpOptionsId", text_value("dopt-4d451c2a")),
        ("OwnerId", text_value("294022175841")),
        ("Tags", Value::List(Vec::new())),
    ])
}

#[test]
fn dhcp_options_aws_default_excluded_owner_configured_deployed() -> Result<()> {
    let kind = "AWS::EC2::DHCPOptions";
    // The test Region is us-east-1, so its default domains are `ec2.internal`
    // and `us-east-1.compute.internal`.
    for domain in ["ec2.internal", "us-east-1.compute.internal"] {
        let default = dhcp(&[
            ("domain-name", &[domain]),
            ("domain-name-servers", &["AmazonProvidedDNS"]),
        ]);
        assert_eq!(decide(kind, &default)?, Deployment::Excluded, "{domain}");
    }
    let owner_sets: [&[(&str, &[&str])]; 6] = [
        &[
            ("domain-name", &["corp.example.com"]),
            ("domain-name-servers", &["AmazonProvidedDNS"]),
        ],
        &[
            ("domain-name", &["ec2.internal"]),
            ("domain-name-servers", &["10.0.0.2"]),
        ],
        &[
            ("domain-name", &["ec2.internal"]),
            ("domain-name-servers", &["AmazonProvidedDNS"]),
            ("ntp-servers", &["169.254.169.123"]),
        ],
        &[("domain-name-servers", &["AmazonProvidedDNS"])],
        // A custom domain that merely ends in `.compute.internal` is owner
        // configured, not the AWS default: its prefix is not this Region.
        &[
            ("domain-name", &["corp.compute.internal"]),
            ("domain-name-servers", &["AmazonProvidedDNS"]),
        ],
        // Another Region's compute domain in us-east-1 is also owner configured.
        &[
            ("domain-name", &["ap-northeast-1.compute.internal"]),
            ("domain-name-servers", &["AmazonProvidedDNS"]),
        ],
    ];
    for set in owner_sets {
        assert_eq!(decide(kind, &dhcp(set))?, Deployment::Deployed, "{set:?}");
    }
    let unreadable = map(vec![("DhcpOptionsId", text_value("dopt-1"))]);
    assert_eq!(decide(kind, &unreadable)?, Deployment::Unclassified);
    Ok(())
}

fn config_rule(created_by: Option<&str>) -> Value {
    let arn = "arn:aws:config:us-east-1:294022175841:config-rule/config-rule-07vdkx";
    let mut fields = vec![
        ("ConfigRuleArn", text_value(arn)),
        ("ConfigRuleId", text_value("config-rule-07vdkx")),
        (
            "ConfigRuleName",
            text_value("securityhub-rds-cluster-encrypted-at-rest-b8344ede"),
        ),
        ("ConfigRuleState", text_value("ACTIVE")),
        (
            "Description",
            text_value("Checks if an RDS cluster is encrypted."),
        ),
    ];
    if let Some(principal) = created_by {
        fields.push(("CreatedBy", text_value(principal)));
    }
    map(fields)
}

#[test]
fn config_rules_created_by_a_service_are_excluded_owner_rules_deployed() -> Result<()> {
    let kind = "AWS::Config::ConfigRule";
    assert_eq!(
        decide(kind, &config_rule(Some("securityhub.amazonaws.com")))?,
        Deployment::Excluded
    );
    assert_eq!(decide(kind, &config_rule(None))?, Deployment::Deployed);
    Ok(())
}

#[test]
fn guardduty_detector_and_security_hub_hub_are_deployed() -> Result<()> {
    let detector = map(vec![("$", text_value("5367ced921504e06b6397fc72160d5bb"))]);
    assert_eq!(
        decide("AWS::GuardDuty::Detector", &detector)?,
        Deployment::Deployed
    );
    let hub = map(vec![
        ("AutoEnableControls", Value::Bool(true)),
        ("ControlFindingGenerator", text_value("SECURITY_CONTROL")),
        (
            "HubArn",
            text_value("arn:aws:securityhub:us-east-1:294022175841:hub/default"),
        ),
        ("SubscribedAt", text_value("2026-11-17T14:06:48.701Z")),
    ]);
    assert_eq!(decide("AWS::SecurityHub::Hub", &hub)?, Deployment::Deployed);
    Ok(())
}

#[test]
fn security_hub_standards_and_product_subscriptions_are_excluded() -> Result<()> {
    let standard = map(vec![
        (
            "StandardsArn",
            text_value(
                "arn:aws:securityhub:us-east-1::standards/aws-foundational-security-best-practices/v/1.0.0",
            ),
        ),
        ("Provider", text_value("AWS")),
        (
            "StandardsControlsUpdatable",
            text_value("READY_FOR_UPDATES"),
        ),
        ("StandardsInput", map(Vec::new())),
        ("StandardsStatus", text_value("INCOMPLETE")),
        (
            "StandardsSubscriptionArn",
            text_value(
                "arn:aws:securityhub:us-east-1:294022175841:subscription/aws-foundational-security-best-practices/v/1.0.0",
            ),
        ),
    ]);
    assert_eq!(
        decide("AWS::SecurityHub::Standard", &standard)?,
        Deployment::Excluded
    );
    let product = map(vec![(
        "$",
        text_value(
            "arn:aws:securityhub:us-east-1:294022175841:product-subscription/aws/access-analyzer",
        ),
    )]);
    assert_eq!(
        decide("AWS::SecurityHub::ProductSubscription", &product)?,
        Deployment::Excluded
    );
    Ok(())
}

/// The sweep's six keys with neither a `KeyManager` nor any alias naming
/// them: nothing proves who created them, so they stay unclassified rather
/// than counted or hidden.
#[test]
fn kms_keys_without_alias_or_key_manager_stay_unclassified() -> Result<()> {
    let ids = [
        "156664bd-ac57-493a-84bf-3d74dbd92cff",
        "446ed0da-97f5-410e-ae2d-d118948b6701",
        "a1b2c3d4-0000-4000-8000-000000000003",
        "a1b2c3d4-0000-4000-8000-000000000004",
        "a1b2c3d4-0000-4000-8000-000000000005",
        "a1b2c3d4-0000-4000-8000-000000000006",
    ];
    let arns = ids.map(|id| format!("arn:aws:kms:us-east-1:294022175841:key/{id}"));
    let mut rows = arns
        .iter()
        .zip(ids)
        .map(|(arn, id)| {
            (
                "AWS::KMS::Key",
                arn.as_str(),
                map(vec![("KeyArn", text_value(arn)), ("KeyId", text_value(id))]),
            )
        })
        .collect::<Vec<_>>();
    rows.push((
        "AWS::KMS::Alias",
        "alias/aws/dynamodb",
        map(vec![
            ("AliasName", text_value("alias/aws/dynamodb")),
            (
                "TargetKeyId",
                text_value("348cf4ef-77b7-4c93-abcf-89061fa25135"),
            ),
        ]),
    ));
    let (counts, deployed) = run(&rows)?;
    assert!(deployed.is_empty(), "{deployed:?}");
    assert_eq!((counts.excluded, counts.unclassified), (1, 6));
    assert_eq!(
        counts.unclassified_kinds,
        BTreeMap::from([("AWS::KMS::Key".to_owned(), 6)])
    );
    Ok(())
}

#[test]
fn composite_and_log_alarms_count_like_metric_alarms() -> Result<()> {
    for (kind, name) in [
        ("AWS::CloudWatch::Alarm", "inventory-metric"),
        ("AWS::CloudWatch::CompositeAlarm", "inventory-composite"),
        ("AWS::CloudWatch::LogAlarm", "inventory-log"),
    ] {
        let arn = format!("arn:aws:cloudwatch:us-east-1:294022175841:alarm:{name}");
        let alarm = map(vec![
            ("AlarmArn", text_value(&arn)),
            ("AlarmName", text_value(name)),
            ("StateValue", text_value("OK")),
        ]);
        assert_eq!(decide(kind, &alarm)?, Deployment::Deployed, "{kind}");
    }
    assert_eq!(
        decide("AWS::CloudWatch::FutureAlarm", &map(Vec::new()))?,
        Deployment::Unclassified
    );
    Ok(())
}

#[test]
fn kinesis_stream_remains_deployed_while_listed_in_a_known_state() -> Result<()> {
    let kind = "AWS::Kinesis::Stream";
    for state in ["CREATING", "ACTIVE", "UPDATING", "DELETING"] {
        let payload = map(vec![("StreamStatus", text_value(state))]);
        assert_eq!(decide(kind, &payload)?, Deployment::Deployed);
    }
    assert_eq!(decide(kind, &map(vec![]))?, Deployment::Unclassified);
    assert_eq!(
        decide(kind, &map(vec![("StreamStatus", text_value("FUTURE"))]))?,
        Deployment::Unclassified
    );
    Ok(())
}

#[test]
fn cloudformation_stacks_count_in_every_existing_state() -> Result<()> {
    let stack = |status: &str| {
        map(vec![
            (
                "StackId",
                text_value(
                    "arn:aws:cloudformation:us-east-1:294022175841:stack/backstage/1f2e3d4c",
                ),
            ),
            ("StackName", text_value("backstage")),
            ("StackStatus", text_value(status)),
        ])
    };
    for kind in [
        "AWS::CloudFormation::Stack",
        "AWS::ApiOnly::CloudFormationStack",
    ] {
        for status in [
            "CREATE_IN_PROGRESS",
            "CREATE_FAILED",
            "CREATE_COMPLETE",
            "ROLLBACK_COMPLETE",
            "DELETE_IN_PROGRESS",
            "DELETE_FAILED",
            "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS",
            "UPDATE_ROLLBACK_FAILED",
            "UPDATE_ROLLBACK_COMPLETE",
            "IMPORT_ROLLBACK_IN_PROGRESS",
        ] {
            assert_eq!(
                decide(kind, &stack(status))?,
                Deployment::Deployed,
                "{status}"
            );
        }
        for status in ["DELETE_COMPLETE", "REVIEW_IN_PROGRESS"] {
            assert_eq!(
                decide(kind, &stack(status))?,
                Deployment::Excluded,
                "{status}"
            );
        }
        assert_eq!(
            decide(kind, &stack("SOMETHING_NEW"))?,
            Deployment::Unclassified
        );
    }
    Ok(())
}

#[test]
fn identity_center_saml_provider_is_excluded_owner_providers_deployed() -> Result<()> {
    let provider = |name: &str| {
        map(vec![(
            "Arn",
            text_value(&format!("arn:aws:iam::294022175841:saml-provider/{name}")),
        )])
    };
    let kind = "AWS::IAM::SAMLProvider";
    assert_eq!(
        decide(kind, &provider("AWSSSO_b739addef9c44881_DO_NOT_DELETE"))?,
        Deployment::Excluded
    );
    for name in ["okta-corp", "AWSSSO_b739addef9c44881", "corp_DO_NOT_DELETE"] {
        assert_eq!(
            decide(kind, &provider(name))?,
            Deployment::Deployed,
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn api_gateway_welcome_log_group_is_excluded() -> Result<()> {
    let group = |name: &str| {
        map(vec![
            ("logGroupClass", text_value("STANDARD")),
            ("logGroupName", text_value(name)),
            ("storedBytes", Value::Int(542)),
        ])
    };
    let kind = "AWS::Logs::LogGroup";
    assert_eq!(
        decide(kind, &group("/aws/apigateway/welcome"))?,
        Deployment::Excluded
    );
    assert_eq!(
        decide(
            kind,
            &group("/aws/apigateway/forge-e2e-gnpfdbforge-e2e-test")
        )?,
        Deployment::Deployed
    );
    Ok(())
}

/// Quick Setup's roles, their instance profile, inline policies and
/// `SystemAssociationFor*` associations are AWS-provisioned; same-shaped
/// owner resources stay deployed.
#[test]
fn systems_manager_quick_setup_artifacts_are_excluded() -> Result<()> {
    let quick = "AmazonSSMRoleForAutomationAssumeQuickSetup";
    let quick_policy = format!("{}:{quick}|25:SsmOnboardingInlinePolicy", quick.len());
    let role = |name: &str| {
        map(vec![
            ("Path", text_value("/")),
            ("RoleName", text_value(name)),
        ])
    };
    let profile = |name: &str| {
        map(vec![
            ("InstanceProfileName", text_value(name)),
            ("Path", text_value("/")),
        ])
    };
    let association = |name: &str, document: &str| {
        map(vec![
            ("AssociationName", text_value(name)),
            ("Name", text_value(document)),
            ("ScheduleExpression", text_value("rate(1 day)")),
        ])
    };
    let (counts, deployed) = run(&[
        (
            "AWS::IAM::RolePolicy",
            &quick_policy,
            map(vec![("$", text_value("SsmOnboardingInlinePolicy"))]),
        ),
        ("AWS::IAM::Role", quick, role(quick)),
        (
            "AWS::IAM::Role",
            "AmazonSSMRoleForInstancesQuickSetup",
            role("AmazonSSMRoleForInstancesQuickSetup"),
        ),
        ("AWS::IAM::Role", "SSMROle", role("SSMROle")),
        (
            "AWS::IAM::InstanceProfile",
            "quick-profile",
            profile("AmazonSSMRoleForInstancesQuickSetup"),
        ),
        ("AWS::IAM::InstanceProfile", "SSMROle", profile("SSMROle")),
        (
            "AWS::SSM::Association",
            "282627c7",
            association(
                "SystemAssociationForScanningPatches",
                "AWS-RunPatchBaseline",
            ),
        ),
        (
            "AWS::SSM::Association",
            "owner-assoc",
            association("nightly-patching", "AWS-RunPatchBaseline"),
        ),
    ])?;
    assert_eq!(
        deployed,
        [Some("SSMROle"), Some("SSMROle"), Some("owner-assoc")]
    );
    assert_eq!((counts.excluded, counts.unclassified), (5, 0));
    Ok(())
}

#[test]
fn identity_center_account_assignments_are_deployed() -> Result<()> {
    let assignment = map(vec![
        ("AccountId", text_value("294022175841")),
        (
            "PermissionSetArn",
            text_value("arn:aws:sso:::permissionSet/ssoins-7223821d38cdac39/ps-7223fba715505979"),
        ),
        (
            "PrincipalId",
            text_value("e498b4d8-80d1-70fb-6817-5334030523fa"),
        ),
        ("PrincipalType", text_value("USER")),
    ]);
    assert_eq!(
        decide("AWS::ApiOnly::SSOAccountAssignment", &assignment)?,
        Deployment::Deployed
    );
    Ok(())
}

#[test]
fn default_event_bus_is_excluded_owner_buses_deployed() -> Result<()> {
    let bus = |name: &str| {
        map(vec![
            (
                "Arn",
                text_value(&format!(
                    "arn:aws:events:us-east-1:294022175841:event-bus/{name}"
                )),
            ),
            ("Name", text_value(name)),
        ])
    };
    let kind = "AWS::Events::EventBus";
    assert_eq!(decide(kind, &bus("default"))?, Deployment::Excluded);
    assert_eq!(
        decide(kind, &bus("lambda-go-template-dev-events"))?,
        Deployment::Deployed
    );
    Ok(())
}

#[test]
fn route53_hosted_zones_report_exact_ids_without_substituting_settings() -> Result<()> {
    let kind = "AWS::Route53::HostedZone";
    let first = "/hostedzone/ZM4EH55NP1UNL7B";
    let second = "/hostedzone/ZM4EH55NP1UNL7C";
    let zone = |id: &str| map(vec![("Id", text_value(id))]);
    let (counts, deployed) = run(&[
        (kind, first, zone(first)),
        (kind, second, zone(second)),
        ("AWS::ApiOnly::Route53ResolverConfig", "config", zone(first)),
    ])?;
    assert_eq!(deployed, [Some(first), Some(second)]);
    assert_eq!(
        (counts.deployed, counts.excluded, counts.unclassified),
        (2, 1, 0)
    );
    let (counts, deployed) = run(&[(kind, second, zone(second))])?;
    assert_eq!(deployed, [Some(second)]);
    assert_eq!(counts.deployed, 1);
    Ok(())
}

#[test]
fn transit_gateway_shared_from_another_account_is_excluded() -> Result<()> {
    let gateway = |owner: &str| {
        map(vec![
            ("OwnerId", text_value(owner)),
            ("State", text_value("available")),
            ("TransitGatewayId", text_value("tgw-0a1b2c3d4e5f60718")),
        ])
    };
    let kind = "AWS::EC2::TransitGateway";
    assert_eq!(decide(kind, &gateway(ACCOUNT))?, Deployment::Deployed);
    assert_eq!(
        decide(kind, &gateway("111122223333"))?,
        Deployment::Excluded
    );
    assert_eq!(
        decide(kind, &map(vec![("State", text_value("available"))]))?,
        Deployment::Unclassified
    );
    Ok(())
}

#[test]
fn instance_connect_endpoint_counts_only_extant_lifecycle() -> Result<()> {
    let kind = "AWS::EC2::InstanceConnectEndpoint";
    for state in [
        "create-in-progress",
        "create-complete",
        "delete-in-progress",
        "update-in-progress",
        "update-complete",
        "update-failed",
    ] {
        let observed = map(vec![("State", text_value(state))]);
        assert_eq!(decide(kind, &observed)?, Deployment::Deployed, "{state}");
    }
    for state in ["create-failed", "delete-complete"] {
        let terminal = map(vec![("State", text_value(state))]);
        assert_eq!(decide(kind, &terminal)?, Deployment::Excluded, "{state}");
    }
    for state in ["delete-failed", "unrecognized"] {
        let ambiguous = map(vec![("State", text_value(state))]);
        assert_eq!(
            decide(kind, &ambiguous)?,
            Deployment::Unclassified,
            "{state}"
        );
    }
    assert_eq!(decide(kind, &map(vec![]))?, Deployment::Unclassified);
    Ok(())
}
