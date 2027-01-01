use super::{FLOW_LOG, FUNCTION, Fields, GraphEdge, Key, ValueRef, arn, edge, regional_partition};
use std::collections::{BTreeMap, BTreeSet};

const ALARM: &str = "AWS::CloudWatch::Alarm";
const TOPIC: &str = "AWS::SNS::Topic";
const GROUP: &str = "AWS::Logs::LogGroup";
const SNAPSHOT: &str = "AWS::RDS::DBSnapshot";
const KMS_KEY: &str = "AWS::KMS::Key";
const KMS_ALIAS: &str = "AWS::KMS::Alias";

pub(super) fn relevant(kind: &str) -> bool {
    matches!(kind, ALARM | TOPIC | GROUP | SNAPSHOT | KMS_KEY | KMS_ALIAS)
}

fn resource<'a>([account, region, _, id]: Key<'a>, service: &str) -> Option<&'a str> {
    let (partition, owner, resource) = arn(id, service, region)?;
    (owner == account && regional_partition(region)? == partition).then_some(resource)
}

fn log_group<'a>(key: &Key<'a>, fields: &Fields<'a, '_>) -> Option<&'a str> {
    let [_, _, _, id] = *key;
    let group = resource(*key, "logs")?.strip_prefix("log-group:")?;
    if group.contains(':')
        || fields.text("logGroupName")? != group
        || fields.text("logGroupArn")? != id
    {
        return None;
    }
    match fields.lookup("arn")? {
        None => Some(group),
        Some(ValueRef::Text(other)) if other == id || other.strip_suffix(":*") == Some(id) => {
            Some(group)
        }
        _ => None,
    }
}

fn valid_topic(key: &Key<'_>, fields: &Fields<'_, '_>) -> Option<()> {
    let [account, _, _, id] = *key;
    let topic = resource(*key, "sns")?;
    if topic.contains([':', '/']) || fields.text("TopicArn")? != id {
        return None;
    }
    if fields.lookup("Attributes")?.is_some() {
        let attributes = fields.child("Attributes")?;
        if !attributes.matches_optional_text("Owner", account)
            || !attributes.matches_optional_text("TopicArn", id)
        {
            return None;
        }
    }
    Some(())
}

fn kms_key<'a>(key: &Key<'a>, fields: &Fields<'a, '_>) -> Option<&'a str> {
    let [_, _, _, id] = *key;
    let key_id = resource(*key, "kms")?.strip_prefix("key/")?;
    (fields.text("KeyArn")? == id
        && fields.text("KeyId")? == key_id
        && !key_id.contains([':', '/']))
    .then_some(key_id)
}

fn encrypted_by<'a>(key: &Key<'a>, fields: &Fields<'a, '_>) -> Option<(&'a str, &'static str)> {
    let [_, _, kind, id] = *key;
    match kind {
        GROUP => {
            log_group(key, fields)?;
            Some((fields.text("kmsKeyId")?, "record:kmsKeyId"))
        }
        TOPIC => {
            valid_topic(key, fields)?;
            Some((
                fields.child("Attributes")?.text("KmsMasterKeyId")?,
                "record:Attributes.KmsMasterKeyId",
            ))
        }
        SNAPSHOT => {
            let snapshot = resource(*key, "rds")?.strip_prefix("snapshot:")?;
            (fields.text("DBSnapshotArn")? == id
                && fields.text("DBSnapshotIdentifier")? == snapshot
                && matches!(fields.field("Encrypted"), Some(ValueRef::Bool(true))))
            .then_some((fields.text("KmsKeyId")?, "record:KmsKeyId"))
        }
        _ => None,
    }
}

fn actions<'a>(key: &Key<'a>, fields: &Fields<'a, '_>, name: &str) -> Option<BTreeSet<&'a str>> {
    let [_, _, _, id] = *key;
    let alarm = resource(*key, "cloudwatch")?.strip_prefix("alarm:")?;
    if fields.text("AlarmArn")? != id
        || fields.text("AlarmName")? != alarm
        || !matches!(fields.field("ActionsEnabled"), Some(ValueRef::Bool(true)))
    {
        return None;
    }
    let ValueRef::List(values) = fields.field(name)? else {
        return None;
    };
    if values.count().ok()? > 5 {
        return None;
    }
    let mut topics = BTreeSet::new();
    let Ok(value_iter) = values.try_iter() else {
        return None;
    };
    for value in value_iter {
        let ValueRef::Text(target) = value.ok()? else {
            return None;
        };
        topics.insert(target);
    }
    Some(topics)
}

pub(super) fn append<'a>(
    records: &BTreeMap<Key<'a>, Option<Fields<'a, '_>>>,
    edges: &mut Vec<GraphEdge>,
) {
    let mut groups = BTreeMap::new();
    let mut keys = BTreeMap::new();
    for (key, value) in records {
        let Some(fields) = value else {
            continue;
        };
        let [account, region, kind, _] = *key;
        let (index, name) = match kind {
            GROUP => (&mut groups, log_group(key, fields)),
            KMS_KEY => (&mut keys, kms_key(key, fields)),
            _ => continue,
        };
        if let Some(present_name) = name {
            index
                .entry((account, region, present_name))
                .and_modify(|k| *k = None)
                .or_insert(Some(*key));
        }
    }
    for (key, value) in records {
        let Some(fields) = value else {
            continue;
        };
        let [account, region, kind, id] = *key;
        match kind {
            ALARM => {
                for (field, label, source) in [
                    ("AlarmActions", "ALARM_ACTION", "record:AlarmActions[]"),
                    ("OKActions", "OK_ACTION", "record:OKActions[]"),
                    (
                        "InsufficientDataActions",
                        "INSUFFICIENT_DATA_ACTION",
                        "record:InsufficientDataActions[]",
                    ),
                ] {
                    let Some(targets) = actions(key, fields, field) else {
                        continue;
                    };
                    for target in targets {
                        let topic = [account, region, TOPIC, target];
                        if let Some(Some(row)) = records.get(&topic)
                            && valid_topic(&topic, row).is_some()
                        {
                            edges.push(edge(key, &topic, label, source));
                        }
                    }
                }
            }
            FUNCTION => {
                if let Some(group) = fields
                    .child("LoggingConfig")
                    .and_then(|f| f.text("LogGroup"))
                    && let Some(&Some(target)) = groups.get(&(account, region, group))
                    && fields.text("FunctionArn") == Some(id)
                    && let Some(name) =
                        resource(*key, "lambda").and_then(|r| r.strip_prefix("function:"))
                    && !name.is_empty()
                    && !name.contains(':')
                    && fields.matches_optional_text("FunctionName", name)
                {
                    edges.push(edge(
                        key,
                        &target,
                        "LOGS_TO",
                        "record:LoggingConfig.LogGroup",
                    ));
                }
            }
            FLOW_LOG => {
                if fields.text("FlowLogId") == Some(id)
                    && fields.text("LogDestinationType") == Some("cloud-watch-logs")
                    && let Some(destination) = fields.text("LogDestination")
                    && let Some(group) = fields.text("LogGroupName")
                    && let Some(&Some(target)) = groups.get(&(account, region, group))
                    && target[3] == destination
                {
                    edges.push(edge(key, &target, "LOGS_TO", "record:LogDestination"));
                }
            }
            KMS_ALIAS => {
                if let Some(alias) = resource(*key, "kms")
                    && alias.starts_with("alias/")
                    && fields.text("AliasArn") == Some(id)
                    && fields.text("AliasName") == Some(alias)
                    && let Some(target_id) = fields.text("TargetKeyId")
                    && let Some(&Some(target)) = keys.get(&(account, region, target_id))
                {
                    edges.push(edge(key, &target, "ALIAS_OF", "record:TargetKeyId"));
                }
            }
            GROUP | TOPIC | SNAPSHOT => {
                if let Some((target_id, source)) = encrypted_by(key, fields)
                    && let Some(Some(row)) = records.get(&[account, region, KMS_KEY, target_id])
                {
                    let target = [account, region, KMS_KEY, target_id];
                    if kms_key(&target, row).is_some() {
                        edges.push(edge(key, &target, "ENCRYPTED_BY", source));
                    }
                }
            }
            _ => {}
        }
    }
}
