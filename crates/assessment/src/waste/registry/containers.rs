use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member, protection};
use inventory_core::{
    catalog::runtime::{RuntimeCatalog, TagPlan},
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};

const LOGS: &str = "cloudwatch-logs";

pub(super) struct Inventory<'a> {
    log_group: Option<LogGroupFields<'a>>,
}

struct LogGroupFields<'a> {
    log_group_name: FieldId,
    retention_in_days: FieldId,
    stored_bytes: FieldId,
    tags: Option<&'a TagPlan>,
}

fn item_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    name: &str,
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    member(&svc, item, name).map(|m| m.id)
}

fn text_field<'a>(root: MapRef<'a>, id: FieldId) -> Option<&'a str> {
    match field(root, id) {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    }
}

impl<'a> Inventory<'a> {
    pub(super) fn build(catalog: &'a RuntimeCatalog<'a>) -> Option<Self> {
        let log_group = item_field(catalog, LOGS, "DescribeLogGroups", "logGroupName").and_then(
            |log_group_name| {
                item_field(catalog, LOGS, "DescribeLogGroups", "retentionInDays").and_then(
                    |retention_in_days| {
                        item_field(catalog, LOGS, "DescribeLogGroups", "storedBytes").and_then(
                            |stored_bytes| {
                                let plan = catalog.lookup(LOGS, "DescribeLogGroups")?;
                                let tags = plan
                                    .resource_emissions()
                                    .iter()
                                    .find_map(|emission| emission.tags());
                                Some(LogGroupFields {
                                    log_group_name,
                                    retention_in_days,
                                    stored_bytes,
                                    tags,
                                })
                            },
                        )
                    },
                )
            },
        );
        Some(Self { log_group })
    }
}

pub fn log_group_infinite_retention(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    let Some(f) = &inv.log_group else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    if !context.scope_complete(resource, LOGS, "DescribeLogGroups") {
        return Disposition::NotAssessed(
            "complete DescribeLogGroups scope for this log group's account and region",
        );
    }
    let root = record.root();
    if text_field(root, f.log_group_name).is_none() {
        return Disposition::NotAssessed("readable logGroupName in DescribeLogGroups scope");
    }
    let tags_read = f.tags.is_some();
    if let Some(tags) = f.tags {
        match protection(root, tags) {
            crate::waste::wbackup01::Observed::Known(_) => return Disposition::NoFinding,
            crate::waste::wbackup01::Observed::Missing
            | crate::waste::wbackup01::Observed::Partial => {
                return Disposition::NotAssessed(
                    "readable inventory:waste-protection tag in DescribeLogGroups scope",
                );
            }
        }
    }
    let retention = match field(root, f.retention_in_days) {
        None => None,
        Some(ValueRef::Int(days)) => Some(days),
        Some(_) => {
            return Disposition::NotAssessed("readable retentionInDays in DescribeLogGroups scope");
        }
    };
    let bytes = match field(root, f.stored_bytes) {
        None => None,
        Some(ValueRef::Int(bytes)) => Some(bytes),
        Some(_) => {
            return Disposition::NotAssessed("readable storedBytes in DescribeLogGroups scope");
        }
    };
    match (retention, bytes) {
        (Some(_), _) => Disposition::NoFinding,
        (None, Some(bytes)) if bytes > 0 => Disposition::Finding {
            reason: if tags_read {
                "log group with no retentionInDays and storedBytes above 0 in complete DescribeLogGroups scope"
            } else {
                "log group with no retentionInDays and storedBytes above 0 in complete DescribeLogGroups scope; protection tags not read"
            },
            age_days: None,
            savings: None,
        },
        (None, Some(0)) => Disposition::NoFinding,
        (None, Some(_)) => Disposition::NotAssessed(
            "readable retentionInDays and storedBytes in DescribeLogGroups scope",
        ),
        (None, None) => Disposition::NotAssessed(
            "readable retentionInDays and storedBytes in DescribeLogGroups scope",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Value};

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
            .expect("catalog")
    }

    fn key(id: &str) -> ResourceKey {
        ResourceKey {
            account: inventory_core::inventory::AccountId::parse("123456789012").expect("account"),
            region: inventory_core::inventory::Region::parse("us-east-1").expect("region"),
            kind: inventory_core::inventory::Kind::parse("AWS::Logs::LogGroup").expect("kind"),
            id: inventory_core::inventory::ResourceId::parse(id).expect("id"),
        }
    }

    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([
            (Key::Field(a), av),
            (Key::Field(b), bv),
        ])))
        .expect("record encodes")
    }

    fn record_three(a: FieldId, av: Value, b: FieldId, bv: Value, c: FieldId, cv: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([
            (Key::Field(a), av),
            (Key::Field(b), bv),
            (Key::Field(c), cv),
        ])))
        .expect("record encodes")
    }

    fn log_group_record(
        cat: &RuntimeCatalog<'static>,
        name: &str,
        retention: Option<i64>,
        bytes: Option<i64>,
    ) -> (ResourceKey, Record) {
        let log_group_name =
            item_field(cat, LOGS, "DescribeLogGroups", "logGroupName").expect("logGroupName");
        let retention_in_days =
            item_field(cat, LOGS, "DescribeLogGroups", "retentionInDays").expect("retentionInDays");
        let stored_bytes =
            item_field(cat, LOGS, "DescribeLogGroups", "storedBytes").expect("storedBytes");
        let record = match (retention, bytes) {
            (Some(days), Some(b)) => record_three(
                log_group_name,
                Value::Text(name.into()),
                retention_in_days,
                Value::Int(days),
                stored_bytes,
                Value::Int(b),
            ),
            (Some(days), None) => record_two(
                log_group_name,
                Value::Text(name.into()),
                retention_in_days,
                Value::Int(days),
            ),
            (None, Some(b)) => record_two(
                log_group_name,
                Value::Text(name.into()),
                stored_bytes,
                Value::Int(b),
            ),
            (None, None) => Record::encode(&Value::Map(std::collections::BTreeMap::from([(
                Key::Field(log_group_name),
                Value::Text(name.into()),
            )])))
            .expect("record encodes"),
        };
        (key(name), record)
    }

    fn eval<'a>(
        cat: RuntimeCatalog<'a>,
        records: Vec<(ResourceKey, Record)>,
        complete: impl Fn(&ResourceKey, &str, &str) -> bool + 'a,
    ) -> Disposition {
        let ctx = Context::new(&cat, &records, 1_700_000_000_000, complete);
        log_group_infinite_retention(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    #[test]
    fn log_group_finding_when_no_retention_and_bytes_above_zero() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", None, Some(100))];
        assert!(matches!(
            eval(cat, records, |_, _, _| true),
            Disposition::Finding { savings: None, .. }
        ));
    }

    #[test]
    fn log_group_no_finding_when_retention_set() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", Some(30), Some(100))];
        assert_eq!(eval(cat, records, |_, _, _| true), Disposition::NoFinding);
    }

    #[test]
    fn log_group_no_finding_when_no_retention_and_bytes_zero() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", None, Some(0))];
        assert_eq!(eval(cat, records, |_, _, _| true), Disposition::NoFinding);
    }

    #[test]
    fn log_group_not_assessed_when_no_retention_and_bytes_missing() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", None, None)];
        assert!(matches!(
            eval(cat, records, |_, _, _| true),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn log_group_not_assessed_when_retention_wrong_type() {
        let cat = catalog();
        let log_group_name =
            item_field(&cat, LOGS, "DescribeLogGroups", "logGroupName").expect("logGroupName");
        let retention_in_days = item_field(&cat, LOGS, "DescribeLogGroups", "retentionInDays")
            .expect("retentionInDays");
        let stored_bytes =
            item_field(&cat, LOGS, "DescribeLogGroups", "storedBytes").expect("storedBytes");
        let record = record_three(
            log_group_name,
            Value::Text("app".into()),
            retention_in_days,
            Value::Text("forever".into()),
            stored_bytes,
            Value::Int(100),
        );
        let records = vec![(key("app"), record)];
        assert!(matches!(
            eval(cat, records, |_, _, _| true),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn log_group_not_assessed_when_scope_incomplete() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", None, Some(100))];
        assert!(matches!(
            eval(cat, records, |_, _, _| false),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn log_group_unreadable_neighbour_does_not_change_good_log_group() {
        let cat = catalog();
        let good = log_group_record(&cat, "good", Some(30), Some(100));
        let bad = log_group_record(&cat, "bad", None, Some(100));
        let records = vec![good, bad];
        let ctx = Context::new(&cat, &records, 1_700_000_000_000, |_, _, _| true);
        assert_eq!(
            log_group_infinite_retention(&ctx, &ctx.records[0].0, &ctx.records[0].1),
            Disposition::NoFinding
        );
    }
}
