#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;

fn composite(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| format!("{}:{part}", part.len()))
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn role_classification_rejects_missing_or_invalid_names() -> Result<()> {
    let catalog = Catalog::open(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    )))?;
    let records = [
        Record::encode(&map(vec![(
            "Path",
            text_value("/aws-reserved/sso.amazonaws.com/"),
        )]))?,
        Record::encode(&map(vec![
            ("RoleName", Value::Bool(true)),
            ("Path", text_value("/aws-reserved/sso.amazonaws.com/")),
        ]))?,
        Record::encode(&map(vec![
            ("RoleName", text_value("")),
            ("Path", text_value("/aws-reserved/sso.amazonaws.com/")),
        ]))?,
    ];
    for record in &records {
        let row = stored("AWS::IAM::Role", record.as_bytes());
        assert!(matches!(
            classify(row, catalog, &Evidence::default()),
            Err(ClassifyError::InvalidField { field: "RoleName" })
        ));
        assert!(matches!(
            Evidence::default().observe(row, catalog),
            Err(ClassifyError::InvalidField { field: "RoleName" })
        ));
    }
    Ok(())
}

#[test]
fn inline_role_policy_requires_complete_composite_id() -> Result<()> {
    let valid_policy = composite(&["owner-role", "inline"]);
    let malformed_ids = [
        "10:owner-role",
        "010:owner-role|6:inline",
        "10:owner-role|06:inline",
        "+10:owner-role|6:inline",
        "10:owner-role|+6:inline",
        "x:owner-role|6:inline",
        "11:owner-role|6:inline",
        "184467440737095516160:owner-role|6:inline",
        "10:owner-role/6:inline",
        "10:owner-role|x:inline",
        "10:owner-role|184467440737095516160:inline",
        "10:owner-role|7:inline",
        "10:owner-role|5:inline",
        "10:owner-role|6:inline|1:x",
        "10:owner-role|0:",
    ];
    let role = map(vec![
        ("RoleName", text_value("owner-role")),
        ("Path", text_value("/")),
    ]);
    let policy = map(vec![("$", text_value("inline"))]);
    let mut rows = vec![("AWS::IAM::Role", "owner-role", role)];
    rows.push(("AWS::IAM::RolePolicy", &valid_policy, policy.clone()));
    rows.extend(
        malformed_ids
            .iter()
            .map(|id| ("AWS::IAM::RolePolicy", *id, policy.clone())),
    );

    let (counts, deployed) = run(&rows)?;

    assert_eq!(deployed, [Some("owner-role"), Some(valid_policy.as_str())]);
    assert_eq!(counts.deployed, 2);
    assert_eq!(counts.excluded, 0);
    assert_eq!(counts.unclassified, malformed_ids.len() as u64);
    assert_eq!(
        counts.unclassified_kinds,
        BTreeMap::from([(
            "AWS::IAM::RolePolicy".to_owned(),
            malformed_ids.len() as u64
        )])
    );
    Ok(())
}

#[test]
fn role_policy_record_name_must_match_its_composite_id() -> Result<()> {
    let catalog = Catalog::open(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    )))?;
    let role = map(vec![
        ("RoleName", text_value("owner-role")),
        ("Path", text_value("/")),
    ]);
    let valid_id = composite(&["owner-role", "inline"]);
    let actual_mismatch = composite(&["owner-role", "other"]);
    let exact_counterexample = "10:owner-role|6:other";
    let rows = [
        ("AWS::IAM::Role", "owner-role", role),
        (
            "AWS::IAM::RolePolicy",
            valid_id.as_str(),
            map(vec![("$", text_value("inline"))]),
        ),
        (
            "AWS::IAM::RolePolicy",
            actual_mismatch.as_str(),
            map(vec![("$", text_value("inline"))]),
        ),
        (
            "AWS::IAM::RolePolicy",
            exact_counterexample,
            map(vec![("$", text_value("inline"))]),
        ),
    ];

    let (counts, deployed) = run(&rows)?;

    assert_eq!(deployed, [Some("owner-role"), Some(valid_id.as_str())]);
    assert_eq!(counts.deployed, 2);
    assert_eq!(counts.excluded, 0);
    assert_eq!(counts.unclassified, 2);

    let role_record = Record::encode(&map(vec![
        ("RoleName", text_value("owner-role")),
        ("Path", text_value("/")),
    ]))?;
    let mut evidence = Evidence::default();
    evidence.observe(stored("AWS::IAM::Role", role_record.as_bytes()), catalog)?;
    let invalid_values = [
        Record::encode(&map(vec![]))?,
        Record::encode(&map(vec![("$", Value::Bool(true))]))?,
        Record::encode(&map(vec![("$", text_value(""))]))?,
    ];
    for record in &invalid_values {
        let row = Stored {
            account: ACCOUNT,
            region: REGION,
            kind: "AWS::IAM::RolePolicy",
            id: &valid_id,
            record: record.as_bytes(),
        };
        assert!(matches!(
            classify(row, catalog, &evidence),
            Err(ClassifyError::InvalidField { field: "$" })
        ));
    }
    Ok(())
}

#[test]
fn inline_role_policies_and_keys_follow_their_role_and_alias() -> Result<()> {
    let reserved = "AWSReservedSSO_backstage-provisioner_ebef7dd09c8c1808";
    let reserved_policy = composite(&[reserved, "AwsSSOInlinePolicy"]);
    let owned_policy = composite(&[
        "backstage-flow-logs",
        "terraform-c2de101be430404f1cd466d8af",
    ]);
    let orphan_policy = composite(&["deleted-role", "inline"]);
    let (counts, rows) = run(&[
        (
            "AWS::IAM::RolePolicy",
            &reserved_policy,
            map(vec![("$", text_value("AwsSSOInlinePolicy"))]),
        ),
        (
            "AWS::IAM::RolePolicy",
            &owned_policy,
            map(vec![(
                "$",
                text_value("terraform-c2de101be430404f1cd466d8af"),
            )]),
        ),
        (
            "AWS::IAM::RolePolicy",
            &orphan_policy,
            map(vec![("$", text_value("inline"))]),
        ),
        (
            "AWS::KMS::Key",
            "aws-key",
            map(vec![("KeyId", text_value("348cf4ef"))]),
        ),
        (
            "AWS::KMS::Key",
            "owned-key",
            map(vec![("KeyId", text_value("8edda0e8"))]),
        ),
        (
            "AWS::KMS::Key",
            "unaliased-key",
            map(vec![("KeyId", text_value("91e35d07"))]),
        ),
        (
            "AWS::KMS::Key",
            "described-key",
            map(vec![
                ("KeyId", text_value("5d8b1312")),
                ("KeyManager", text_value("CUSTOMER")),
            ]),
        ),
        (
            "AWS::IAM::Role",
            "reserved-role",
            map(vec![
                ("RoleName", text_value(reserved)),
                ("Path", text_value("/aws-reserved/sso.amazonaws.com/")),
            ]),
        ),
        (
            "AWS::IAM::Role",
            "owned-role",
            map(vec![
                ("RoleName", text_value("backstage-flow-logs")),
                ("Path", text_value("/")),
            ]),
        ),
        (
            "AWS::KMS::Alias",
            "aws-alias",
            map(vec![
                ("AliasName", text_value("alias/aws/dynamodb")),
                ("TargetKeyId", text_value("348cf4ef")),
            ]),
        ),
        (
            "AWS::KMS::Alias",
            "owned-alias",
            map(vec![
                ("AliasName", text_value("alias/backstage-e2e-application")),
                ("TargetKeyId", text_value("8edda0e8")),
            ]),
        ),
    ])?;
    assert_eq!(
        rows,
        [
            Some(owned_policy.as_str()),
            Some("owned-key"),
            Some("described-key"),
            Some("owned-role"),
            Some("owned-alias"),
        ]
    );
    assert_eq!((counts.excluded, counts.unclassified), (4, 2));
    assert_eq!(
        counts.unclassified_kinds,
        BTreeMap::from([
            ("AWS::IAM::RolePolicy".to_owned(), 1),
            ("AWS::KMS::Key".to_owned(), 1),
        ])
    );
    Ok(())
}

#[test]
fn groups_every_rds_engine_api_lists_count_once_under_their_own_engine() -> Result<()> {
    let postgres = || {
        map(vec![
            ("DBParameterGroupFamily", text_value("postgres16")),
            (
                "DBParameterGroupName",
                text_value("backstage-e2e-postgres16"),
            ),
        ])
    };
    let aurora_default = || {
        map(vec![
            ("DBParameterGroupFamily", text_value("aurora5.6")),
            (
                "DBClusterParameterGroupName",
                text_value("default.aurora5.6"),
            ),
        ])
    };
    let subnets = || {
        map(vec![(
            "DBSubnetGroupName",
            text_value("backstage-e2e-database"),
        )])
    };
    let (counts, rows) = run(&[
        ("AWS::RDS::DBParameterGroup", "rds-postgres", postgres()),
        (
            "AWS::Neptune::DBParameterGroup",
            "neptune-postgres",
            postgres(),
        ),
        (
            "AWS::Neptune::DBParameterGroup",
            "neptune-own",
            map(vec![
                ("DBParameterGroupFamily", text_value("neptune1.3")),
                ("DBParameterGroupName", text_value("graph")),
            ]),
        ),
        (
            "AWS::RDS::DBClusterParameterGroup",
            "rds-default",
            aurora_default(),
        ),
        (
            "AWS::DocDB::DBClusterParameterGroup",
            "docdb-default",
            aurora_default(),
        ),
        ("AWS::RDS::DBSubnetGroup", "rds-subnets", subnets()),
        ("AWS::Neptune::DBSubnetGroup", "neptune-subnets", subnets()),
        ("AWS::DocDB::DBSubnetGroup", "docdb-subnets", subnets()),
        (
            "AWS::RDS::DBSecurityGroup",
            "classic-default",
            map(vec![("DBSecurityGroupName", text_value("default"))]),
        ),
        (
            "AWS::RDS::OptionGroup",
            "default-options",
            map(vec![("OptionGroupName", text_value("default:mysql-5-7"))]),
        ),
        (
            "AWS::RDS::DBSnapshot",
            "final-snapshot",
            map(vec![("SnapshotType", text_value("manual"))]),
        ),
        (
            "AWS::RDS::DBSnapshot",
            "nightly",
            map(vec![("SnapshotType", text_value("automated"))]),
        ),
    ])?;
    assert_eq!(
        rows,
        [
            Some("rds-postgres"),
            Some("neptune-own"),
            Some("rds-subnets"),
            Some("final-snapshot"),
        ]
    );
    assert_eq!((counts.excluded, counts.unclassified), (8, 0));
    Ok(())
}

const FUNCTION_ARN: &str = "arn:aws:lambda:us-east-1:000000000000:function:checkout";
const ORPHAN_FUNCTION_ARN: &str =
    "arn:aws:lambda:us-east-1:000000000000:function:deleted";

#[test]
fn records_aws_services_or_the_account_itself_own_are_excluded() -> Result<()> {
    let published = format!("{FUNCTION_ARN}:3");
    let orphan = format!("{ORPHAN_FUNCTION_ARN}:3");
    let latest = format!("{FUNCTION_ARN}:$LATEST");
    let rule = |managed: Option<&str>| {
        let mut fields = vec![("Name", text_value("sf56-root-use"))];
        fields.extend(managed.map(|by| ("ManagedBy", text_value(by))));
        map(fields)
    };
    let config_rule = |created: Option<&str>| {
        let mut fields = vec![("ConfigRuleName", text_value("rule"))];
        fields.extend(created.map(|by| ("CreatedBy", text_value(by))));
        map(fields)
    };
    let member =
        |id: &str, state: &str| map(vec![("Id", text_value(id)), ("State", text_value(state))]);
    let (counts, rows) = run(&[
        ("AWS::Events::Rule", "owned-rule", rule(None)),
        (
            "AWS::Events::Rule",
            "managed-rule",
            rule(Some("securityhub.amazonaws.com")),
        ),
        (
            "AWS::ApiOnly::EventBridgeEventRule",
            "same-owned-rule",
            rule(None),
        ),
        (
            "AWS::Config::ConfigRule",
            "owned-config-rule",
            config_rule(None),
        ),
        (
            "AWS::Config::ConfigRule",
            "hub-config-rule",
            config_rule(Some("securityhub.amazonaws.com")),
        ),
        (
            "AWS::Lambda::Version",
            &latest,
            map(vec![("Version", text_value("$LATEST"))]),
        ),
        (
            "AWS::Lambda::Function",
            FUNCTION_ARN,
            map(vec![("FunctionArn", text_value(FUNCTION_ARN))]),
        ),
        (
            "AWS::Lambda::Version",
            &published,
            map(vec![("Version", text_value("3"))]),
        ),
        (
            "AWS::Lambda::Version",
            &orphan,
            map(vec![("Version", text_value("3"))]),
        ),
        (
            "AWS::Logs::ResourcePolicy",
            "delivery-policy",
            map(vec![(
                "policyName",
                text_value("AWSLogDeliveryWrite20150319"),
            )]),
        ),
        (
            "AWS::Logs::ResourcePolicy",
            "owned-policy",
            map(vec![("policyName", text_value("route53-query-logging"))]),
        ),
        (
            "AWS::Organizations::Account",
            "self",
            member(ACCOUNT, "ACTIVE"),
        ),
        (
            "AWS::Organizations::Account",
            "member",
            member("049665378316", "ACTIVE"),
        ),
        (
            "AWS::Organizations::Account",
            "closed",
            member("380568927704", "CLOSED"),
        ),
        (
            "AWS::S3::StorageLens",
            "default-lens",
            map(vec![("Id", text_value("default-account-dashboard"))]),
        ),
        (
            "AWS::Billing::BillingView",
            "primary-view",
            map(vec![("billingViewType", text_value("PRIMARY"))]),
        ),
        (
            "AWS::ApiOnly::BCMDashboardsDashboard",
            "managed-dashboard",
            map(vec![("type", text_value("AWS_MANAGED"))]),
        ),
    ])?;
    assert_eq!(
        rows,
        [
            Some("owned-rule"),
            Some("owned-config-rule"),
            Some(FUNCTION_ARN),
            Some(published.as_str()),
            Some("owned-policy"),
            Some("member"),
        ]
    );
    assert_eq!((counts.excluded, counts.unclassified), (10, 1));
    Ok(())
}

#[test]
fn lambda_alias_requires_its_exact_regional_arn_and_a_named_qualifier() -> Result<()> {
    let kind = "AWS::Lambda::Alias";
    let parent = format!("arn:aws:lambda:{REGION}:{ACCOUNT}:function:checkout");
    let arn = format!("{parent}:stable");
    let version = format!("{parent}:7");
    let latest = format!("{parent}:$LATEST");
    let orphan_parent = format!("arn:aws:lambda:{REGION}:{ACCOUNT}:function:deleted");
    let orphan = format!("{orphan_parent}:stable");
    let orphan_version = format!("{orphan_parent}:7");
    let alias = |id: &str, name: &str| {
        map(vec![
            ("AliasArn", text_value(id)),
            ("Name", text_value(name)),
        ])
    };
    let function = |id: &str| map(vec![("FunctionArn", text_value(id))]);
    let (counts, selected) = run(&[
        ("AWS::Lambda::Function", &parent, function(&parent)),
        (kind, &arn, alias(&arn, "stable")),
        (kind, &arn, alias(&arn, "canary")),
        (kind, &version, alias(&version, "7")),
        (kind, &latest, alias(&latest, "$LATEST")),
        (kind, &parent, alias(&parent, "checkout")),
        (kind, &parent, alias(&arn, "stable")),
        (kind, &orphan, alias(&orphan, "stable")),
        (
            "AWS::Lambda::Version",
            &latest,
            map(vec![("Version", text_value("$LATEST"))]),
        ),
        (
            "AWS::Lambda::Version",
            &version,
            map(vec![("Version", text_value("7"))]),
        ),
        (
            "AWS::Lambda::Version",
            &orphan_version,
            map(vec![("Version", text_value("7"))]),
        ),
    ])?;
    assert_eq!(
        selected,
        [
            Some(parent.as_str()),
            Some(arn.as_str()),
            Some(version.as_str())
        ]
    );
    assert_eq!(
        (counts.deployed, counts.excluded, counts.unclassified),
        (3, 1, 7)
    );
    assert_eq!(
        lambda_alias_parent(&arn, "stable", ACCOUNT, REGION),
        Some(parent.as_str())
    );
    assert!(lambda_alias_parent(&arn, "stable", ACCOUNT, "us-west-2").is_none());
    assert!(lambda_alias_parent(&arn, "stable", "111111111111", REGION).is_none());
    Ok(())
}

#[test]
fn lambda_children_stop_being_deployed_when_the_parent_function_is_deleted() -> Result<()> {
    let parent = format!("arn:aws:lambda:{REGION}:{ACCOUNT}:function:checkout");
    let version = format!("{parent}:7");
    let alias = format!("{parent}:stable");
    let function = map(vec![("FunctionArn", text_value(&parent))]);
    let version_value = map(vec![("Version", text_value("7"))]);
    let alias_value = map(vec![
        ("AliasArn", text_value(&alias)),
        ("Name", text_value("stable")),
    ]);
    let catalog = Catalog::open(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    )))?;
    let function_record = Record::encode(&function)?;
    let version_record = Record::encode(&version_value)?;
    let alias_record = Record::encode(&alias_value)?;
    let function_row = Stored {
        account: ACCOUNT,
        region: REGION,
        kind: "AWS::Lambda::Function",
        id: &parent,
        record: function_record.as_bytes(),
    };
    let version_row = Stored {
        account: ACCOUNT,
        region: REGION,
        kind: "AWS::Lambda::Version",
        id: &version,
        record: version_record.as_bytes(),
    };
    let alias_row = Stored {
        account: ACCOUNT,
        region: REGION,
        kind: "AWS::Lambda::Alias",
        id: &alias,
        record: alias_record.as_bytes(),
    };
    let mut evidence = Evidence::default();
    for row in [function_row, version_row, alias_row] {
        evidence.observe(row, catalog)?;
    }
    assert_eq!(
        classify(version_row, catalog, &evidence)?,
        Deployment::Deployed
    );
    assert_eq!(
        classify(alias_row, catalog, &evidence)?,
        Deployment::Deployed
    );
    let mut after_delete = Evidence::default();
    for row in [version_row, alias_row] {
        after_delete.observe(row, catalog)?;
    }
    assert_eq!(
        classify(version_row, catalog, &after_delete)?,
        Deployment::Unclassified
    );
    assert_eq!(
        classify(alias_row, catalog, &after_delete)?,
        Deployment::Unclassified
    );
    Ok(())
}

#[test]
fn service_linked_role_paths_are_distinct_from_owner_created_service_roles() -> Result<()> {
    let role = |name: &str, path: &str| {
        map(vec![
            ("RoleName", text_value(name)),
            ("Path", text_value(path)),
        ])
    };
    let (counts, selected) = run(&[
        (
            "AWS::IAM::Role",
            "linked",
            role(
                "AWSServiceRoleForExample",
                "/aws-service-role/example.amazonaws.com/",
            ),
        ),
        (
            "AWS::IAM::Role",
            "custom",
            role("task-execution", "/service-role/"),
        ),
        (
            "AWS::IAM::Role",
            "reserved",
            role("reserved", "/aws-reserved/sso.amazonaws.com/"),
        ),
    ])?;
    assert_eq!(selected, [Some("custom")]);
    assert_eq!((counts.deployed, counts.excluded), (1, 2));
    Ok(())
}
