use super::*;

#[test]
fn counts_present_vpc_connections_but_not_terminal_or_unknown_states() -> Result<()> {
    const ENDPOINT: &str = "AWS::EC2::VPCEndpoint";
    const PEERING: &str = "AWS::EC2::VPCPeeringConnection";
    let field = |id, value| -> Result<Value> {
        Ok(Value::Map(BTreeMap::from([(
            Key::Field(inventory_core::record::FieldId::new(id)?),
            value,
        )])))
    };
    // These numeric fields match the generated EC2 SDK record emission.
    let endpoint = |state| field(26130, text_value(state));
    let peering = |state| field(26218, field(4497, text_value(state))?);
    let (counts, rows) = run(&[
        (ENDPOINT, "vpce-available", endpoint("Available")?),
        (ENDPOINT, "vpce-pending", endpoint("pendingAcceptance")?),
        (ENDPOINT, "vpce-partial", endpoint("Partial")?),
        (ENDPOINT, "vpce-deleting", endpoint("Deleting")?),
        (ENDPOINT, "vpce-deleted", endpoint("Deleted")?),
        (ENDPOINT, "vpce-rejected", endpoint("Rejected")?),
        (ENDPOINT, "vpce-failed", endpoint("Failed")?),
        (ENDPOINT, "vpce-expired", endpoint("Expired")?),
        (ENDPOINT, "vpce-unknown", endpoint("FutureState")?),
        (ENDPOINT, "vpce-absent", map(vec![])),
        (PEERING, "pcx-active", peering("active")?),
        (PEERING, "pcx-initiating", peering("initiating-request")?),
        (PEERING, "pcx-deleting", peering("deleting")?),
        (PEERING, "pcx-deleted", peering("deleted")?),
        (PEERING, "pcx-rejected", peering("rejected")?),
        (PEERING, "pcx-failed", peering("failed")?),
        (PEERING, "pcx-expired", peering("expired")?),
        (PEERING, "pcx-unknown", peering("future-state")?),
        (PEERING, "pcx-absent", map(vec![])),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 7,
            excluded: 8,
            unclassified: 4,
            unclassified_kinds: BTreeMap::from([(ENDPOINT.to_owned(), 2), (PEERING.to_owned(), 2)]),
        }
    );
    assert_eq!(
        rows,
        [
            Some("vpce-available"),
            Some("vpce-pending"),
            Some("vpce-partial"),
            Some("vpce-deleting"),
            Some("pcx-active"),
            Some("pcx-initiating"),
            Some("pcx-deleting"),
        ]
    );
    Ok(())
}

#[test]
fn excludes_aws_created_network_defaults_but_keeps_owner_created_ones() -> Result<()> {
    let (counts, rows) = run(&[
        (
            "AWS::EC2::VPC",
            "vpc-0a1b2c3d",
            map(vec![
                ("VpcId", text_value("vpc-0a1b2c3d")),
                ("CidrBlock", text_value("172.31.0.0/16")),
                ("IsDefault", Value::Bool(true)),
            ]),
        ),
        (
            "AWS::EC2::VPC",
            "vpc-0e5f6a7b",
            map(vec![
                ("VpcId", text_value("vpc-0e5f6a7b")),
                ("CidrBlock", text_value("10.20.0.0/16")),
                ("IsDefault", Value::Bool(false)),
            ]),
        ),
        (
            "AWS::EC2::Subnet",
            "subnet-default-1a",
            map(vec![
                ("VpcId", text_value("vpc-0a1b2c3d")),
                ("DefaultForAz", Value::Bool(true)),
                ("MapPublicIpOnLaunch", Value::Bool(true)),
            ]),
        ),
        (
            "AWS::EC2::Subnet",
            "subnet-private-1a",
            map(vec![
                ("VpcId", text_value("vpc-0e5f6a7b")),
                ("DefaultForAz", Value::Bool(false)),
                ("MapPublicIpOnLaunch", Value::Bool(false)),
            ]),
        ),
        (
            "AWS::EC2::SecurityGroup",
            "sg-default",
            map(vec![
                ("GroupId", text_value("sg-default")),
                ("GroupName", text_value("default")),
                ("VpcId", text_value("vpc-0e5f6a7b")),
            ]),
        ),
        (
            "AWS::EC2::SecurityGroup",
            "sg-api",
            map(vec![
                ("GroupId", text_value("sg-api")),
                ("GroupName", text_value("orders-api")),
                ("VpcId", text_value("vpc-0e5f6a7b")),
            ]),
        ),
        (
            "AWS::EC2::NetworkAcl",
            "acl-default",
            map(vec![
                ("VpcId", text_value("vpc-0e5f6a7b")),
                ("IsDefault", Value::Bool(true)),
            ]),
        ),
        (
            "AWS::EC2::NetworkAcl",
            "acl-private",
            map(vec![
                ("VpcId", text_value("vpc-0e5f6a7b")),
                ("IsDefault", Value::Bool(false)),
            ]),
        ),
        // A record missing the deciding field is never guessed.
        (
            "AWS::EC2::VPC",
            "vpc-no-flag",
            map(vec![("VpcId", text_value("vpc-no-flag"))]),
        ),
        ("AWS::EC2::Subnet", "subnet-no-flag", map(vec![])),
        ("AWS::EC2::SecurityGroup", "sg-no-name", map(vec![])),
        ("AWS::EC2::NetworkAcl", "acl-no-flag", map(vec![])),
        (
            "AWS::ApiOnly::Ec2AccountAttribute",
            "max-instances",
            map(vec![]),
        ),
    ])?;
    assert_eq!(
        rows,
        [
            Some("vpc-0e5f6a7b"),
            Some("subnet-private-1a"),
            Some("sg-api"),
            Some("acl-private")
        ]
    );
    assert_eq!(
        counts,
        Counts {
            deployed: 4,
            excluded: 5,
            unclassified: 4,
            unclassified_kinds: BTreeMap::from([
                ("AWS::EC2::NetworkAcl".to_owned(), 1),
                ("AWS::EC2::SecurityGroup".to_owned(), 1),
                ("AWS::EC2::Subnet".to_owned(), 1),
                ("AWS::EC2::VPC".to_owned(), 1),
            ]),
        }
    );
    Ok(())
}

#[test]
fn counts_ecs_clusters_and_services_but_not_settings_or_groupings() -> Result<()> {
    let cluster = "arn:aws:ecs:us-east-1:000000000000:cluster/default";
    let service = "arn:aws:ecs:us-east-1:000000000000:service/default/orders";
    let (counts, rows) = run(&[
        (
            "AWS::ECS::Cluster",
            cluster,
            map(vec![("$value", text_value(cluster))]),
        ),
        (
            "AWS::ECS::Service",
            service,
            map(vec![("$value", text_value(service))]),
        ),
        (
            "AWS::ApiOnly::EcsAccountSetting",
            "serviceLongArnFormat",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::EcsAttribute",
            "ecs.capability.task-eni",
            map(vec![]),
        ),
        (
            "AWS::ApiOnly::EcsTaskDefinitionFamily",
            "orders",
            map(vec![("$value", text_value("orders"))]),
        ),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 2,
            excluded: 3,
            ..Counts::default()
        }
    );
    assert_eq!(rows, [Some(cluster), Some(service)]);
    Ok(())
}

#[test]
fn network_and_service_defaults_follow_their_owning_evidence() -> Result<()> {
    let (counts, rows) = run(&[
        (
            "AWS::EC2::VPC",
            "vpc-default",
            map(vec![
                ("VpcId", text_value("vpc-default")),
                ("IsDefault", Value::Bool(true)),
            ]),
        ),
        (
            "AWS::EC2::VPC",
            "vpc-custom",
            map(vec![
                ("VpcId", text_value("vpc-custom")),
                ("IsDefault", Value::Bool(false)),
            ]),
        ),
        (
            "AWS::EC2::InternetGateway",
            "igw-default",
            map(vec![(
                "Attachments",
                Value::List(vec![map(vec![("VpcId", text_value("vpc-default"))])]),
            )]),
        ),
        (
            "AWS::EC2::InternetGateway",
            "igw-custom",
            map(vec![(
                "Attachments",
                Value::List(vec![map(vec![("VpcId", text_value("vpc-custom"))])]),
            )]),
        ),
        (
            "AWS::EC2::InternetGateway",
            "igw-detached",
            map(vec![("Attachments", Value::List(vec![]))]),
        ),
        // Attached to a VPC the snapshot does not hold: no evidence either way.
        (
            "AWS::EC2::InternetGateway",
            "igw-unknown-vpc",
            map(vec![(
                "Attachments",
                Value::List(vec![map(vec![("VpcId", text_value("vpc-elsewhere"))])]),
            )]),
        ),
        (
            "AWS::EC2::InternetGateway",
            "igw-no-attachments",
            map(vec![]),
        ),
        (
            "AWS::EC2::RouteTable",
            "rtb-default-vpc",
            map(vec![
                ("VpcId", text_value("vpc-default")),
                (
                    "Associations",
                    Value::List(vec![map(vec![("Main", Value::Bool(false))])]),
                ),
            ]),
        ),
        (
            "AWS::EC2::RouteTable",
            "rtb-main",
            map(vec![
                ("VpcId", text_value("vpc-custom")),
                (
                    "Associations",
                    Value::List(vec![map(vec![("Main", Value::Bool(true))])]),
                ),
            ]),
        ),
        (
            "AWS::EC2::RouteTable",
            "rtb-custom",
            map(vec![
                ("VpcId", text_value("vpc-custom")),
                (
                    "Associations",
                    Value::List(vec![map(vec![("Main", Value::Bool(false))])]),
                ),
            ]),
        ),
        (
            "AWS::EC2::RouteTable",
            "rtb-no-vpc",
            map(vec![(
                "Associations",
                Value::List(vec![map(vec![("Main", Value::Bool(false))])]),
            )]),
        ),
        (
            "AWS::EC2::DHCPOptions",
            "dopt-default",
            map(vec![(
                "DhcpConfigurations",
                Value::List(vec![
                    map(vec![
                        ("Key", text_value("domain-name")),
                        (
                            "Values",
                            Value::List(vec![map(vec![("Value", text_value("ec2.internal"))])]),
                        ),
                    ]),
                    map(vec![
                        ("Key", text_value("domain-name-servers")),
                        (
                            "Values",
                            Value::List(vec![map(vec![(
                                "Value",
                                text_value("AmazonProvidedDNS"),
                            )])]),
                        ),
                    ]),
                ]),
            )]),
        ),
        (
            "AWS::EC2::DHCPOptions",
            "dopt-custom",
            map(vec![(
                "DhcpConfigurations",
                Value::List(vec![map(vec![
                    ("Key", text_value("domain-name")),
                    (
                        "Values",
                        Value::List(vec![map(vec![("Value", text_value("corp.example.com"))])]),
                    ),
                ])]),
            )]),
        ),
        (
            "AWS::Cassandra::Table",
            "system-table",
            map(vec![("keyspaceName", text_value("system_schema"))]),
        ),
        (
            "AWS::Cassandra::Table",
            "orders-table",
            map(vec![("keyspaceName", text_value("orders"))]),
        ),
        (
            "AWS::ApiOnly::ElasticsearchPackage",
            "analysis-pkg",
            map(vec![("PackageName", text_value("analysis-nori"))]),
        ),
        (
            "AWS::ApiOnly::ElasticsearchPackage",
            "custom-pkg",
            map(vec![("PackageName", text_value("custom-dict"))]),
        ),
    ])?;
    assert_eq!(
        counts,
        Counts {
            deployed: 6,
            excluded: 8,
            unclassified: 3,
            unclassified_kinds: BTreeMap::from([
                ("AWS::EC2::InternetGateway".to_owned(), 2),
                ("AWS::EC2::RouteTable".to_owned(), 1),
            ]),
        }
    );
    assert_eq!(
        rows,
        [
            Some("vpc-custom"),
            Some("igw-custom"),
            Some("igw-detached"),
            Some("rtb-custom"),
            Some("dopt-custom"),
            Some("orders-table"),
        ]
    );
    Ok(())
}

#[test]
fn conflicting_and_incomplete_vpc_evidence_cannot_decide_network_resources() -> Result<()> {
    let table = || {
        map(vec![
            ("VpcId", text_value("vpc-shared")),
            (
                "Associations",
                Value::List(vec![map(vec![("Main", Value::Bool(false))])]),
            ),
        ])
    };
    let gateway = || {
        map(vec![(
            "Attachments",
            Value::List(vec![map(vec![("VpcId", text_value("vpc-shared"))])]),
        )])
    };
    for default in [true, false] {
        let vpc = map(vec![
            ("VpcId", text_value("vpc-shared")),
            ("IsDefault", Value::Bool(default)),
        ]);
        let opposite = map(vec![
            ("VpcId", text_value("vpc-shared")),
            ("IsDefault", Value::Bool(!default)),
        ]);
        let rows = [
            ("AWS::EC2::VPC", "observed", vpc),
            ("AWS::EC2::VPC", "conflict", opposite),
            ("AWS::EC2::RouteTable", "route-table", table()),
            ("AWS::EC2::InternetGateway", "gateway", gateway()),
        ];
        let (counts, deployed) = run(&rows)?;
        assert_eq!(
            (counts.deployed, counts.excluded, counts.unclassified),
            (0, 0, 4)
        );
        assert!(deployed.is_empty());
    }
    let missing_flag = map(vec![("VpcId", text_value("vpc-shared"))]);
    let owner = map(vec![
        ("VpcId", text_value("vpc-shared")),
        ("IsDefault", Value::Bool(false)),
    ]);
    let rows = [
        ("AWS::EC2::VPC", "incomplete", missing_flag),
        ("AWS::EC2::VPC", "owner", owner),
        ("AWS::EC2::RouteTable", "route-table", table()),
        ("AWS::EC2::InternetGateway", "gateway", gateway()),
    ];
    let (counts, deployed) = run(&rows)?;
    assert_eq!(
        (counts.deployed, counts.excluded, counts.unclassified),
        (0, 0, 4)
    );
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn defaults_of_one_account_and_region_never_decide_records_elsewhere() -> Result<()> {
    const OTHER_ACCOUNT: &str = "111111111111";
    let vpc = |default: bool| {
        map(vec![
            ("VpcId", text_value("vpc-0a1b2c3d")),
            ("IsDefault", Value::Bool(default)),
        ])
    };
    let gateway = || {
        map(vec![(
            "Attachments",
            Value::List(vec![map(vec![("VpcId", text_value("vpc-0a1b2c3d"))])]),
        )])
    };
    let default_group = map(vec![
        ("GroupId", text_value("sg-0f00")),
        ("GroupName", text_value("default")),
    ]);
    let rule = |account: &str| {
        map(vec![
            ("GroupId", text_value("sg-0f00")),
            ("GroupOwnerId", text_value(account)),
        ])
    };
    let (counts, rows) = run_in(&[
        // us-east-1 holds the Region's default VPC and default security group.
        (
            ACCOUNT,
            "us-east-1",
            "AWS::EC2::VPC",
            "default-vpc",
            vpc(true),
        ),
        (
            ACCOUNT,
            "us-east-1",
            "AWS::EC2::SecurityGroup",
            "default-sg",
            default_group,
        ),
        (
            ACCOUNT,
            "us-east-1",
            "AWS::EC2::InternetGateway",
            "igw-default",
            gateway(),
        ),
        // The same ids in another Region or account belong to owned resources.
        (
            ACCOUNT,
            "eu-west-1",
            "AWS::EC2::VPC",
            "owned-vpc",
            vpc(false),
        ),
        (
            ACCOUNT,
            "eu-west-1",
            "AWS::EC2::InternetGateway",
            "igw-owned",
            gateway(),
        ),
        (
            OTHER_ACCOUNT,
            "us-east-1",
            "AWS::EC2::SecurityGroup",
            "owned-sg",
            map(vec![
                ("GroupId", text_value("sg-0f00")),
                ("GroupName", text_value("application")),
            ]),
        ),
        (
            ACCOUNT,
            "us-east-1",
            "AWS::ApiOnly::Ec2SecurityGroupRule",
            "sgr-default",
            rule(ACCOUNT),
        ),
        (
            ACCOUNT,
            "eu-west-1",
            "AWS::EC2::SecurityGroup",
            "unknown-sg",
            map(vec![("GroupId", text_value("sg-0f00"))]),
        ),
        (
            ACCOUNT,
            "eu-west-1",
            "AWS::ApiOnly::Ec2SecurityGroupRule",
            "sgr-incomplete-group",
            rule(ACCOUNT),
        ),
        (
            ACCOUNT,
            "eu-west-2",
            "AWS::ApiOnly::Ec2SecurityGroupRule",
            "sgr-missing-group",
            rule(ACCOUNT),
        ),
        (
            OTHER_ACCOUNT,
            "us-east-1",
            "AWS::ApiOnly::Ec2SecurityGroupRule",
            "sgr-owned",
            rule(OTHER_ACCOUNT),
        ),
        // No VPC evidence in this account and Region: never borrowed from us-east-1.
        (
            OTHER_ACCOUNT,
            "us-east-1",
            "AWS::EC2::InternetGateway",
            "igw-unknown",
            gateway(),
        ),
    ])?;
    assert_eq!(
        rows,
        [
            Some("owned-vpc"),
            Some("igw-owned"),
            Some("owned-sg"),
            Some("sgr-owned"),
        ]
    );
    assert_eq!((counts.excluded, counts.unclassified), (4, 4));
    assert_eq!(
        counts
            .unclassified_kinds
            .get("AWS::ApiOnly::Ec2SecurityGroupRule"),
        Some(&2)
    );
    Ok(())
}
