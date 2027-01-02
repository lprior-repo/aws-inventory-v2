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

#[test]
fn kind_alone_decides_unknown_and_always_excluded_kinds_without_a_record() {
    assert_eq!(
        classify_kind("AWS::Fictional::Resource"),
        Some(Deployment::Unclassified)
    );
    assert_eq!(
        classify_kind("AWS::ApiOnly::Ec2AccountAttribute"),
        Some(Deployment::Excluded)
    );
    assert_eq!(classify_kind("AWS::S3::Bucket"), None);
    assert_eq!(classify_kind("AWS::EC2::Instance"), None);
}

#[test]
fn record_decided_kinds_reject_malformed_records() -> Result<()> {
    let catalog = Catalog::open(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/aws-api.catalog"
    )))?;
    let evidence = Evidence::default();
    assert!(classify(stored("AWS::S3::Bucket", b"\xff"), catalog, &evidence).is_err());
    assert_eq!(
        classify(
            stored("AWS::Fictional::Resource", b"\xff"),
            catalog,
            &evidence
        )?,
        Deployment::Unclassified
    );
    Ok(())
}

#[test]
fn counts_caller_owned_regional_s3_directory_buckets() -> Result<()> {
    let kind = "AWS::S3Express::DirectoryBucket";
    let name = "inventory-storage-one--use1-az1--x-s3";
    let arn =
        "arn:aws:s3express:us-east-1:000000000000:bucket/inventory-storage-one--use1-az1--x-s3";
    let name_only = "inventory-storage-two--use1-az1--x-s3";
    let (counts, rows) = run(&[
        (
            kind,
            arn,
            map(vec![
                ("Name", text_value(name)),
                ("BucketArn", text_value(arn)),
            ]),
        ),
        (kind, name_only, map(vec![("Name", text_value(name_only))])),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 2,
            ..Counts::default()
        }
    );
    assert_eq!(rows, [Some(arn), Some(name_only)]);
    Ok(())
}

#[test]
fn gateway_lifecycle_distinguishes_present_terminal_and_unknown() -> Result<()> {
    let nat = "AWS::EC2::NatGateway";
    let transit = "AWS::EC2::TransitGateway";
    let state = |value| map(vec![("State", text_value(value))]);
    let transit_state = |value, owner| {
        map(vec![
            ("State", text_value(value)),
            ("OwnerId", text_value(owner)),
        ])
    };
    let owned = |value| transit_state(value, "000000000000");
    let (counts, rows) = run(&[
        (nat, "nat-pending", state("pending")),
        (nat, "nat-available", state("available")),
        (nat, "nat-deleting", state("deleting")),
        (nat, "nat-deleted", state("deleted")),
        (nat, "nat-failed", state("failed")),
        (nat, "nat-future", state("future-state")),
        (nat, "nat-no-state", map(vec![])),
        (transit, "tgw-pending", owned("pending")),
        (transit, "tgw-available", owned("available")),
        (transit, "tgw-modifying", owned("modifying")),
        (transit, "tgw-deleting", owned("deleting")),
        (transit, "tgw-deleted", owned("deleted")),
        (transit, "tgw-future", owned("future-state")),
        (
            transit,
            "tgw-shared",
            transit_state("available", "111111111111"),
        ),
        (
            transit,
            "tgw-malformed-owner",
            transit_state("available", "invalid"),
        ),
        (transit, "tgw-no-owner", state("available")),
        (transit, "tgw-no-state", map(vec![])),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 7,
            excluded: 4,
            unclassified: 6,
            unclassified_kinds: [(nat.to_owned(), 2), (transit.to_owned(), 4)].into(),
        }
    );
    assert_eq!(
        rows,
        [
            Some("nat-pending"),
            Some("nat-available"),
            Some("nat-deleting"),
            Some("tgw-pending"),
            Some("tgw-available"),
            Some("tgw-modifying"),
            Some("tgw-deleting"),
        ]
    );
    Ok(())
}

#[test]
fn security_group_rules_follow_their_group_and_owner() -> Result<()> {
    let kind = "AWS::ApiOnly::Ec2SecurityGroupRule";
    let rule = |id, owner: Option<&str>, group: Option<&str>| {
        let mut fields = vec![("SecurityGroupRuleId", text_value(id))];
        if let Some(present_owner) = owner {
            fields.push(("GroupOwnerId", text_value(present_owner)));
        }
        if let Some(present_group) = group {
            fields.push(("GroupId", text_value(present_group)));
        }
        map(fields)
    };
    let (counts, rows) = run(&[
        (
            "AWS::EC2::SecurityGroup",
            "sg-0d1e7a2c",
            map(vec![
                ("GroupId", text_value("sg-0d1e7a2c")),
                ("GroupName", text_value("default")),
                ("VpcId", text_value("vpc-0a1b2c3d")),
            ]),
        ),
        (
            "AWS::EC2::SecurityGroup",
            "sg-05f3c9e1",
            map(vec![
                ("GroupId", text_value("sg-05f3c9e1")),
                ("GroupName", text_value("web-alb")),
                ("VpcId", text_value("vpc-0a1b2c3d")),
            ]),
        ),
        (
            kind,
            "sgr-default-ingress",
            rule("sgr-default-ingress", Some(ACCOUNT), Some("sg-0d1e7a2c")),
        ),
        (
            kind,
            "sgr-web-https",
            rule("sgr-web-https", Some(ACCOUNT), Some("sg-05f3c9e1")),
        ),
        (
            kind,
            "sgr-foreign",
            rule("sgr-foreign", Some("123456789012"), Some("sg-05f3c9e1")),
        ),
        (
            kind,
            "sgr-no-owner",
            rule("sgr-no-owner", None, Some("sg-05f3c9e1")),
        ),
        (
            kind,
            "sgr-no-group",
            rule("sgr-no-group", Some(ACCOUNT), None),
        ),
    ])?;
    assert_eq!(rows, vec![Some("sg-05f3c9e1"), Some("sgr-web-https")]);
    assert_eq!(
        (counts.deployed, counts.excluded, counts.unclassified),
        (2, 2, 3)
    );
    Ok(())
}

#[test]
fn instance_lifecycle_distinguishes_present_terminal_and_unknown() -> Result<()> {
    let kind = "AWS::EC2::Instance";
    let state = |value| map(vec![("State", map(vec![("Name", text_value(value))]))]);
    let (counts, rows) = run(&[
        (kind, "i-pending", state("pending")),
        (kind, "i-running", state("running")),
        (kind, "i-stopping", state("stopping")),
        (kind, "i-stopped", state("stopped")),
        (kind, "i-shutting-down", state("shutting-down")),
        (kind, "i-terminated", state("terminated")),
        (kind, "i-future", state("future-state")),
        (kind, "i-missing", map(vec![])),
    ])?;
    assert_eq!(
        (counts.deployed, counts.excluded, counts.unclassified),
        (5, 1, 2)
    );
    assert_eq!(counts.unclassified_kinds.get(kind), Some(&2));
    assert_eq!(
        rows,
        [
            Some("i-pending"),
            Some("i-running"),
            Some("i-stopping"),
            Some("i-stopped"),
            Some("i-shutting-down"),
        ]
    );
    Ok(())
}

#[test]
fn counts_allocated_elastic_ips_once_regardless_of_association() -> Result<()> {
    let (counts, rows) = run(&[
        (
            "AWS::EC2::EIP",
            "192.0.2.1",
            map(vec![
                ("PublicIp", text_value("192.0.2.1")),
                ("AllocationId", text_value("eipalloc-1")),
                ("AssociationId", text_value("eipassoc-1")),
            ]),
        ),
        (
            "AWS::EC2::EIP",
            "192.0.2.2",
            map(vec![
                ("PublicIp", text_value("192.0.2.2")),
                ("AllocationId", text_value("eipalloc-2")),
            ]),
        ),
        (
            "AWS::ApiOnly::Ec2AddressAttribute",
            "eipalloc-1",
            map(vec![
                ("AllocationId", text_value("eipalloc-1")),
                ("PtrRecord", text_value("fixture.example")),
            ]),
        ),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(counts.excluded, 1);
    assert_eq!(counts.unclassified, 0);
    assert_eq!(rows, [Some("192.0.2.1"), Some("192.0.2.2")]);
    Ok(())
}

#[test]
fn counts_requester_managed_endpoint_eni_only_in_its_proven_owner_account() -> Result<()> {
    let kind = "AWS::EC2::NetworkInterface";
    let managed = |interface_type, owner| {
        let mut fields = vec![
            ("RequesterManaged", Value::Bool(true)),
            ("InterfaceType", text_value(interface_type)),
        ];
        if let Some(present_owner) = owner {
            fields.push(("OwnerId", text_value(present_owner)));
        }
        map(fields)
    };
    let (counts, rows) = run(&[
        (
            kind,
            "eni-ordinary",
            map(vec![("RequesterManaged", Value::Bool(false))]),
        ),
        (
            kind,
            "eni-owned-endpoint",
            managed("vpc_endpoint", Some("000000000000")),
        ),
        (
            kind,
            "eni-foreign-endpoint",
            managed("vpc_endpoint", Some("111111111111")),
        ),
        (kind, "eni-owner-unknown", managed("vpc_endpoint", None)),
        (
            kind,
            "eni-unsupported-type",
            managed("nat_gateway", Some("000000000000")),
        ),
        (
            kind,
            "eni-management-unknown",
            map(vec![
                ("InterfaceType", text_value("vpc_endpoint")),
                ("OwnerId", text_value("000000000000")),
            ]),
        ),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(counts.excluded, 0);
    assert_eq!(counts.unclassified, 4);
    assert_eq!(counts.unclassified_kinds.get(kind), Some(&4));
    assert_eq!(rows, [Some("eni-ordinary"), Some("eni-owned-endpoint")]);
    Ok(())
}

#[test]
fn deploys_only_identified_resources_from_a_mixed_snapshot() -> Result<()> {
    let (counts, rows) = run(&[
        (
            "AWS::EC2::VPC",
            "vpc-default",
            map(vec![("IsDefault", Value::Bool(true))]),
        ),
        (
            "AWS::EC2::VPC",
            "vpc-created",
            map(vec![("IsDefault", Value::Bool(false))]),
        ),
        ("AWS::EC2::VPC", "vpc-unknown", map(vec![])),
        (
            "AWS::ApiOnly::Ec2AccountAttribute",
            "account-limit",
            map(vec![]),
        ),
        ("AWS::S3::Bucket", "bucket-created", map(vec![])),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 2,
            excluded: 2,
            unclassified: 1,
            unclassified_kinds: BTreeMap::from([("AWS::EC2::VPC".to_owned(), 1)]),
        }
    );
    assert_eq!(rows, [Some("vpc-created"), Some("bucket-created")]);
    Ok(())
}

#[test]
fn counts_real_child_resources_but_not_settings_quotas_or_log_streams() -> Result<()> {
    let (counts, rows) = run(&[
        ("AWS::SQS::Queue", "orders.fifo", map(vec![])),
        (
            "AWS::Logs::LogGroup",
            "/aws/lambda/orders",
            map(vec![("logGroupName", text_value("/aws/lambda/orders"))]),
        ),
        (
            "AWS::Logs::LogStream",
            "/aws/lambda/orders:2026/12/07/[$LATEST]9f1c",
            map(vec![(
                "logStreamName",
                text_value("2026/12/07/[$LATEST]9f1c"),
            )]),
        ),
        (
            "AWS::ElasticLoadBalancingV2::LoadBalancer",
            "app-lb",
            map(vec![]),
        ),
        (
            "AWS::ElasticLoadBalancingV2::Listener",
            "app-listener",
            map(vec![]),
        ),
        (
            "AWS::ElasticLoadBalancingV2::TargetGroup",
            "app-targets",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::EcsAccountSetting",
            "serviceLongArnFormat",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::ElasticLoadBalancingV2AccountLimit",
            "target-groups",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::DynamoDBGlobalTableSettings",
            "orders-settings",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::IAMAccountAlias",
            "account-alias",
            map(vec![]),
        ),
        ("AWS::Fictional::Resource", "unknown-kind", map(vec![])),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 6,
            excluded: 4,
            unclassified: 1,
            unclassified_kinds: BTreeMap::from([("AWS::Fictional::Resource".to_owned(), 1)]),
        }
    );
    assert_eq!(
        rows,
        [
            Some("orders.fifo"),
            Some("/aws/lambda/orders"),
            Some("/aws/lambda/orders:2026/12/07/[$LATEST]9f1c"),
            Some("app-lb"),
            Some("app-listener"),
            Some("app-targets"),
        ],
    );
    Ok(())
}

const AWS_MANAGED_POLICY_ARNS: [&str; 3] = [
    "arn:aws:iam::aws:policy/ReadOnlyAccess",
    "arn:aws-cn:iam::aws:policy/ReadOnlyAccess",
    "arn:aws-us-gov:iam::aws:policy/ReadOnlyAccess",
];

#[test]
fn aws_managed_policies_are_excluded_in_every_partition() -> Result<()> {
    let rows = AWS_MANAGED_POLICY_ARNS
        .iter()
        .map(|arn| {
            (
                "AWS::IAM::ManagedPolicy",
                *arn,
                map(vec![("Arn", text_value(arn))]),
            )
        })
        .collect::<Vec<_>>();
    let (counts, _) = run(&rows)?;
    assert_eq!(counts.excluded, 3);
    assert_eq!(counts.deployed, 0);
    Ok(())
}

#[test]
fn managed_policy_rule_matches_aws_owned_arns_in_every_partition() -> Result<()> {
    let Some(Rule::Text { test, .. }) = rule("AWS::IAM::ManagedPolicy") else {
        return Err("managed policies use a text rule".into());
    };
    for arn in AWS_MANAGED_POLICY_ARNS.into_iter().chain([
        "arn:aws-iso:iam::aws:policy/ReadOnlyAccess",
        "arn:aws-iso-b:iam::aws:policy/ReadOnlyAccess",
        "arn:aws-eusc:iam::aws:policy/ReadOnlyAccess",
    ]) {
        assert!(test.matches(arn, ACCOUNT), "{arn}");
    }
    assert!(!test.matches("arn:aws-us-gov:iam::000000000000:policy/Mine", ACCOUNT));
    assert!(!test.matches("arn:aws:iam::000000000000:policy/aws:x", ACCOUNT));
    Ok(())
}

#[test]
fn vpc_records_need_evidence_so_the_shared_rule_reads_scoped_state() {
    for kind in [
        "AWS::EC2::VPC",
        "AWS::EC2::InternetGateway",
        "AWS::EC2::RouteTable",
        "AWS::ApiOnly::Ec2SecurityGroupRule",
        "AWS::IAM::RolePolicy",
        "AWS::KMS::Key",
    ] {
        assert!(
            needs_evidence(kind),
            "{kind} must be classified after the evidence pass"
        );
    }
    assert!(!needs_evidence("AWS::S3::Bucket"));
}

#[test]
fn conflicting_same_id_vpc_evidence_is_unclassified_in_either_order() -> Result<()> {
    let vpc = |default: bool| {
        map(vec![
            ("VpcId", text_value("vpc-shared")),
            ("IsDefault", Value::Bool(default)),
        ])
    };
    for first in [true, false] {
        let rows = [
            ("AWS::EC2::VPC", "first", vpc(first)),
            ("AWS::EC2::VPC", "second", vpc(!first)),
        ];
        let (counts, deployed) = run(&rows)?;
        assert_eq!(counts.unclassified, 2, "{first:?}");
        assert_eq!(counts.excluded, 0, "{first:?}");
        assert_eq!(counts.deployed, 0, "{first:?}");
        assert!(deployed.is_empty(), "{first:?}");
    }
    Ok(())
}
