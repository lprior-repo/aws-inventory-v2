#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate decode errors with `?`"
)]

use super::*;
use inventory_core::record::{Key, Record, Value};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ACCOUNT: &str = "000000000000";
const REGION: &str = "us-east-1";

/// Tally of one classified snapshot, mirroring the `deployed` export counts.
#[derive(Default, Debug, PartialEq, Eq)]
struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
    unclassified_kinds: BTreeMap<String, u64>,
}

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(name, value)| (Key::Name(name.to_owned()), value))
            .collect(),
    )
}

fn text_value(value: &str) -> Value {
    Value::Text(value.to_owned())
}

/// Classifies every `(kind, id, record)` of one account and Region after
/// observing the snapshot's evidence, as every consumer does, and returns the
/// tally plus the ids of deployed rows in input order.
fn run<'a>(rows: &[(&'a str, &'a str, Value)]) -> Result<(Counts, Vec<Option<&'a str>>)> {
    let scoped = rows
        .iter()
        .map(|(kind, id, value)| (ACCOUNT, REGION, *kind, *id, value.clone()))
        .collect::<Vec<_>>();
    run_in(&scoped)
}

/// [`run`] over `(account, region, kind, id, record)` rows.
fn run_in<'a>(
    rows: &[(&'a str, &'a str, &'a str, &'a str, Value)],
) -> Result<(Counts, Vec<Option<&'a str>>)> {
    let catalog = Catalog::open(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let records = rows
        .iter()
        .map(|(.., value)| Record::encode(value))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let stored = rows
        .iter()
        .zip(&records)
        .map(|((account, region, kind, id, _), record)| Stored {
            account,
            region,
            kind,
            id,
            record: record.as_bytes(),
        })
        .collect::<Vec<_>>();
    let mut evidence = Evidence::default();
    for row in &stored {
        evidence.observe(*row, catalog)?;
    }
    let mut counts = Counts::default();
    let mut deployed = Vec::new();
    for (row, (_, _, kind, id, _)) in stored.iter().zip(rows) {
        match classify(*row, catalog, &evidence)? {
            Deployment::Deployed => {
                counts.deployed = counts.deployed.saturating_add(1);
                deployed.push(Some(*id));
            }
            Deployment::Excluded => counts.excluded = counts.excluded.saturating_add(1),
            Deployment::Unclassified => {
                counts.unclassified = counts.unclassified.saturating_add(1);
                let tally = counts
                    .unclassified_kinds
                    .entry((*kind).to_owned())
                    .or_default();
                *tally = tally.saturating_add(1);
            }
        }
    }
    Ok((counts, deployed))
}

/// A record of `kind` in the test account and Region.
fn stored<'a>(kind: &'a str, record: &'a [u8]) -> Stored<'a> {
    Stored {
        account: ACCOUNT,
        region: REGION,
        kind,
        id: "x",
        record,
    }
}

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
    let catalog = Catalog::open(include_bytes!("../../../catalog/aws-api.catalog"))?;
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
        if let Some(owner) = owner {
            fields.push(("GroupOwnerId", text_value(owner)));
        }
        if let Some(group) = group {
            fields.push(("GroupId", text_value(group)));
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
        if let Some(owner) = owner {
            fields.push(("OwnerId", text_value(owner)));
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
            deployed: 5,
            excluded: 5,
            unclassified: 1,
            unclassified_kinds: BTreeMap::from([("AWS::Fictional::Resource".to_owned(), 1)]),
        }
    );
    assert_eq!(
        rows,
        [
            Some("orders.fifo"),
            Some("/aws/lambda/orders"),
            Some("app-lb"),
            Some("app-listener"),
            Some("app-targets"),
        ],
    );
    Ok(())
}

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

mod owned;
mod services;
