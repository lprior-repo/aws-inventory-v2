use super::*;

const LOGS: &str = "AWS::Logs::LogGroup";
const KMS: &str = "AWS::KMS::Key";
const KMS_ALIAS: &str = "AWS::KMS::Alias";
const SNAPSHOT: &str = "AWS::RDS::DBSnapshot";
const ALARM: &str = "AWS::CloudWatch::Alarm";
const TOPIC: &str = "AWS::SNS::Topic";
const KMS_ID: &str = "fedcba98-7654-4321-90ab-123456789abc";
const KMS_ARN: &str = "arn:aws:kms:us-west-2:111111111111:key/fedcba98-7654-4321-90ab-123456789abc";
const LOG_ARN: &str = "arn:aws:logs:us-west-2:111111111111:log-group:/team/orders";
const TOPIC_ARN: &str = "arn:aws:sns:us-west-2:111111111111:notifications";
const ALARM_ARN: &str = "arn:aws:cloudwatch:us-west-2:111111111111:alarm:queue:delay";

fn regional<'a>(kind: &'a str, id: &'a str, record: &'a Record) -> Stored<'a> {
    Stored {
        region: REGION,
        ..row(kind, id, record)
    }
}

fn log_group(arn: &str) -> Result<Record, inventory_core::record::RecordError> {
    Record::encode(&map([
        ("logGroupName", text("/team/orders")),
        ("logGroupArn", text(arn)),
        ("arn", text(&format!("{arn}:*"))),
        ("kmsKeyId", text(KMS_ARN)),
    ]))
}

#[test]
fn function_and_flow_log_resolve_the_configured_group_and_its_exact_encryption_key() -> TestResult {
    let catalog = catalog()?;
    let logs = log_group(LOG_ARN)?;
    let key = Record::encode(&map([("KeyId", text(KMS_ID)), ("KeyArn", text(KMS_ARN))]))?;
    let flow = |target: &str| {
        Record::encode(&map([
            ("FlowLogId", text("fl-123")),
            ("LogDestinationType", text("cloud-watch-logs")),
            ("LogDestination", text(target)),
            ("LogGroupName", text("/team/orders")),
        ]))
    };
    let function = Record::encode(&map([
        ("FunctionArn", text(FUNCTION_ARN)),
        ("FunctionName", text("compute")),
        ("LoggingConfig", map([("LogGroup", text("/team/orders"))])),
    ]))?;
    let valid = flow(LOG_ARN)?;
    let inner_logs = regional(LOGS, LOG_ARN, &logs);
    let inner_key = regional(KMS, KMS_ARN, &key);
    let inner_function = regional(FUNCTION, FUNCTION_ARN, &function);
    let flow_log = regional(FLOW_LOG, "fl-123", &valid);
    let edges = iam_edges([inner_logs, inner_key, inner_function, flow_log], catalog);
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (FLOW_LOG, "LOGS_TO", LOGS),
            (FUNCTION, "LOGS_TO", LOGS),
            (LOGS, "ENCRYPTED_BY", KMS)
        ]
    );
    assert!(edges.iter().all(|e| e.provenance.starts_with("record:")));
    let foreign = flow(&LOG_ARN.replace(OWNER, ORG_OWNER))?;
    assert!(
        iam_edges(
            [regional(FLOW_LOG, "fl-123", &foreign), inner_logs],
            catalog
        )
        .is_empty()
    );
    assert!(iam_edges([inner_function, inner_logs, inner_logs], catalog).is_empty());
    let other_id = LOG_ARN.replace(REGION, "us-east-1");
    let other = log_group(&other_id)?;
    let inner_other = Stored {
        region: "us-east-1",
        ..regional(LOGS, &other_id, &other)
    };
    assert!(iam_edges([inner_function, flow_log, inner_other, inner_key], catalog).is_empty());
    let wrong = Stored {
        account: ORG_OWNER,
        ..inner_logs
    };
    assert!(iam_edges([inner_function, flow_log, wrong, inner_key], catalog).is_empty());
    Ok(())
}

#[test]
fn kms_alias_and_snapshot_require_consistent_arn_id_and_encryption_evidence() -> TestResult {
    let catalog = catalog()?;
    let alias_id = "arn:aws:kms:us-west-2:111111111111:alias/orders";
    let snap_id = "arn:aws:rds:us-west-2:111111111111:snapshot:backup";
    let alias = Record::encode(&map([
        ("AliasArn", text(alias_id)),
        ("AliasName", text("alias/orders")),
        ("TargetKeyId", text(KMS_ID)),
    ]))?;
    let key = |key_id: &str, arn: &str| {
        Record::encode(&map([("KeyId", text(key_id)), ("KeyArn", text(arn))]))
    };
    let snapshot = |enabled| {
        Record::encode(&map([
            ("DBSnapshotArn", text(snap_id)),
            ("DBSnapshotIdentifier", text("backup")),
            ("KmsKeyId", text(KMS_ARN)),
            ("Encrypted", Value::Bool(enabled)),
        ]))
    };
    let target = key(KMS_ID, KMS_ARN)?;
    let inner_target = regional(KMS, KMS_ARN, &target);
    let inner_alias = regional(KMS_ALIAS, alias_id, &alias);
    let protected = snapshot(true)?;
    let unencrypted = snapshot(false)?;
    let snap = regional(SNAPSHOT, snap_id, &protected);
    let edges = iam_edges([inner_alias, inner_target, snap], catalog);
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (KMS_ALIAS, "ALIAS_OF", KMS),
            (SNAPSHOT, "ENCRYPTED_BY", KMS)
        ]
    );
    let conflict = key("different", KMS_ARN)?;
    let different = KMS_ARN.replace(REGION, "us-east-1");
    let replica = key(KMS_ID, &different)?;
    for invalid in [
        regional(KMS, KMS_ARN, &conflict),
        Stored {
            region: "us-east-1",
            ..regional(KMS, &different, &replica)
        },
        Stored {
            account: ORG_OWNER,
            ..inner_target
        },
    ] {
        assert!(iam_edges([inner_alias, snap, invalid], catalog).is_empty());
    }
    assert!(
        iam_edges(
            [inner_target, regional(SNAPSHOT, snap_id, &unencrypted)],
            catalog
        )
        .is_empty()
    );
    Ok(())
}

#[test]
fn enabled_alarm_actions_preserve_transition_labels_and_reject_unobserved_or_mismatched_topics()
-> TestResult {
    let catalog = catalog()?;
    let alarm = |enabled| {
        Record::encode(&map([
            ("AlarmArn", text(ALARM_ARN)),
            ("AlarmName", text("queue:delay")),
            ("ActionsEnabled", Value::Bool(enabled)),
            (
                "AlarmActions",
                Value::List(vec![
                    text(TOPIC_ARN),
                    text(TOPIC_ARN),
                    text(&TOPIC_ARN.replace(OWNER, ORG_OWNER)),
                ]),
            ),
            ("OKActions", Value::List(vec![text(TOPIC_ARN)])),
            (
                "InsufficientDataActions",
                Value::List(vec![text(TOPIC_ARN)]),
            ),
        ]))
    };
    let topic = |owner: &str| {
        Record::encode(&map([
            ("TopicArn", text(TOPIC_ARN)),
            (
                "Attributes",
                map([
                    ("Owner", text(owner)),
                    ("TopicArn", text(TOPIC_ARN)),
                    ("KmsMasterKeyId", text(KMS_ARN)),
                ]),
            ),
        ]))
    };
    let enabled = alarm(true)?;
    let disabled = alarm(false)?;
    let observed = topic(OWNER)?;
    let other = topic(ORG_OWNER)?;
    let key = Record::encode(&map([("KeyId", text(KMS_ID)), ("KeyArn", text(KMS_ARN))]))?;
    let source = regional(ALARM, ALARM_ARN, &enabled);
    let target = regional(TOPIC, TOPIC_ARN, &observed);
    let inner_key = regional(KMS, KMS_ARN, &key);
    let edges = iam_edges([inner_key, target, source], catalog);
    assert_eq!(
        edges.iter().map(relation).collect::<Vec<_>>(),
        [
            (ALARM, "ALARM_ACTION", TOPIC),
            (ALARM, "OK_ACTION", TOPIC),
            (ALARM, "INSUFFICIENT_DATA_ACTION", TOPIC),
            (TOPIC, "ENCRYPTED_BY", KMS),
        ]
    );
    assert!(iam_edges([regional(ALARM, ALARM_ARN, &disabled), target], catalog).is_empty());
    assert!(
        iam_edges(
            [source, inner_key, regional(TOPIC, TOPIC_ARN, &other)],
            catalog
        )
        .is_empty()
    );
    assert!(iam_edges([source, inner_key], catalog).is_empty());
    assert!(iam_edges([source, target, target, inner_key], catalog).is_empty());
    Ok(())
}

#[test]
fn active_route_must_reach_an_observed_gateway_in_the_same_vpc() -> TestResult {
    let catalog = catalog()?;
    let vpc = "vpc-abcdef01";
    let gateway_id = "igw-abcdef02";
    let table_id = "rtb-abcdef03";
    let subnet_id = "subnet-abcdef04";
    let gateway = Record::encode(&map([
        ("OwnerId", text(OWNER)),
        ("InternetGatewayId", text(gateway_id)),
        (
            "Attachments",
            Value::List(vec![map([
                ("VpcId", text(vpc)),
                ("State", text("available")),
            ])]),
        ),
    ]))?;
    let subnet = Record::encode(&map([
        ("OwnerId", text(OWNER)),
        ("SubnetId", text(subnet_id)),
        ("VpcId", text(vpc)),
        ("State", text("available")),
    ]))?;
    let table = |scope: &str, state: &str| {
        Record::encode(&map([
            ("OwnerId", text(OWNER)),
            ("RouteTableId", text(table_id)),
            ("VpcId", text(scope)),
            (
                "Routes",
                Value::List(vec![map([
                    ("State", text(state)),
                    ("GatewayId", text(gateway_id)),
                ])]),
            ),
            (
                "Associations",
                Value::List(vec![map([
                    ("RouteTableId", text(table_id)),
                    ("SubnetId", text(subnet_id)),
                    ("Main", Value::Bool(false)),
                    ("AssociationState", map([("State", text("associated"))])),
                ])]),
            ),
        ]))
    };
    let inner_gateway = regional("AWS::EC2::InternetGateway", gateway_id, &gateway);
    let inner_subnet = regional("AWS::EC2::Subnet", subnet_id, &subnet);
    let active = table(vpc, "active")?;
    let valid = regional("AWS::EC2::RouteTable", table_id, &active);
    let edges = iam_edges([inner_gateway, inner_subnet, valid], catalog);
    assert_eq!(
        edges
            .iter()
            .map(|e| (e.from.id.as_str(), e.relation.as_str(), e.to.id.as_str()))
            .collect::<Vec<_>>(),
        [
            (table_id, "ROUTES_VIA", gateway_id),
            (subnet_id, "USES_ROUTE_TABLE", table_id)
        ]
    );
    let wrong = table("vpc-abcdef05", "active")?;
    let inactive = table(vpc, "blackhole")?;
    assert!(
        iam_edges(
            [
                inner_gateway,
                inner_subnet,
                Stored {
                    record: wrong.as_bytes(),
                    ..valid
                }
            ],
            catalog
        )
        .is_empty()
    );
    assert!(
        iam_edges(
            [
                inner_gateway,
                Stored {
                    record: inactive.as_bytes(),
                    ..valid
                }
            ],
            catalog
        )
        .is_empty()
    );
    assert!(
        iam_edges(
            [
                inner_gateway,
                inner_subnet,
                Stored {
                    region: "us-east-1",
                    ..valid
                }
            ],
            catalog
        )
        .is_empty()
    );
    Ok(())
}
