use super::{Context, Disposition};
use crate::waste::registry::snapshots::{
    PROTECTION_REQUIRED, field, item_shape, member, protection,
};
use crate::waste::wbackup01::{Observed, ProtectionState};
use inventory_core::{
    catalog::{
        Target,
        runtime::{RuntimeCatalog, TagPlan},
    },
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const RDS: &str = "rds";
const DB_INSTANCE_KIND: &str = "AWS::RDS::DBInstance";
const DB_CLUSTER_KIND: &str = "AWS::RDS::DBCluster";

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

fn int_field(root: MapRef<'_>, id: FieldId) -> Option<i64> {
    match field(root, id) {
        Some(ValueRef::Int(n)) => Some(n),
        _ => None,
    }
}

pub(super) struct Inventory<'a> {
    db_instance: Option<DbInstanceFields<'a>>,
    db_cluster: Option<DbClusterFields<'a>>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct DbInstanceFields<'a> {
    id: FieldId,
    status: FieldId,
    allocated_storage: FieldId,
    cluster_id: FieldId,
    tags: &'a TagPlan,
}

struct DbClusterFields<'a> {
    id: FieldId,
    status: FieldId,
    allocated_storage: FieldId,
    tags: &'a TagPlan,
}

#[derive(Default)]
struct Refs<'a> {
    db_instance_cluster_ids: BTreeSet<&'a str>,
    db_instance_unreadable: bool,
    incomplete_ops: BTreeSet<(&'static str, &'static str)>,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'_>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str, &str) -> bool,
    ) -> Option<Self> {
        let db_instance = {
            let plan = catalog.lookup(RDS, "DescribeDBInstances")?;
            let emission = plan.resource_emissions().primary();
            let item = item_shape(plan, emission)?;
            let svc = plan.service();
            let id = member(&svc, item, "DBInstanceIdentifier")?.id;
            let status = member(&svc, item, "DBInstanceStatus")?.id;
            let allocated_storage = member(&svc, item, "AllocatedStorage")?.id;
            let cluster_id = member(&svc, item, "DBClusterIdentifier")?.id;
            let tags = emission.tags()?;
            Some(DbInstanceFields {
                id,
                status,
                allocated_storage,
                cluster_id,
                tags,
            })
        };
        let db_cluster = {
            let plan = catalog.lookup(RDS, "DescribeDBClusters")?;
            let emission = plan.resource_emissions().primary();
            let item = item_shape(plan, emission)?;
            let svc = plan.service();
            let id = member(&svc, item, "DBClusterIdentifier")?.id;
            let status = member(&svc, item, "Status")?.id;
            let allocated_storage = member(&svc, item, "AllocatedStorage")?.id;
            let tags = emission.tags()?;
            Some(DbClusterFields {
                id,
                status,
                allocated_storage,
                tags,
            })
        };
        let mut scoped: BTreeMap<(&'a str, &'a str), Refs<'a>> = BTreeMap::new();
        for (resource, _) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                DB_INSTANCE_KIND => Some((RDS, "DescribeDBInstances")),
                DB_CLUSTER_KIND => Some((RDS, "DescribeDBClusters")),
                _ => None,
            };
            if let Some((svc, op)) = op {
                if !complete(resource, svc, op) {
                    scoped
                        .entry(scope(resource))
                        .or_default()
                        .incomplete_ops
                        .insert((svc, op));
                }
            }
        }
        for (resource, record) in records {
            let refs = scoped.entry(scope(resource)).or_default();
            if resource.kind.as_str() == DB_INSTANCE_KIND
                && complete(resource, RDS, "DescribeDBInstances")
            {
                if let Some(f) = &db_instance {
                    let root = record.root();
                    if let Some(id) = text_field(root, f.cluster_id) {
                        refs.db_instance_cluster_ids.insert(id);
                    } else if field(root, f.cluster_id).is_some() {
                        refs.db_instance_unreadable = true;
                    }
                }
            }
        }
        Some(Self {
            db_instance,
            db_cluster,
            scoped,
        })
    }
}

fn scope<'a>(resource: &'a ResourceKey) -> (&'a str, &'a str) {
    (resource.account.as_str(), resource.region.as_str())
}

fn refs_complete(
    context: &Context<'_>,
    resource: &ResourceKey,
    service: &str,
    operation: &str,
) -> bool {
    context.scope_complete(resource, service, operation)
}

fn incomplete_scope(refs: &Refs, ops: &[(&str, &str)]) -> bool {
    ops.iter()
        .any(|(svc, op)| refs.incomplete_ops.contains(&(*svc, *op)))
}

pub fn stopped_retained_capacity(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed RDS catalog schema");
    };
    let root = record.root();
    let (id, status, allocated, tags) = if resource.kind.as_str() == DB_CLUSTER_KIND {
        let Some(f) = &inv.db_cluster else {
            return Disposition::NotAssessed("reviewed RDS DescribeDBClusters schema");
        };
        if !refs_complete(context, resource, RDS, "DescribeDBClusters") {
            return Disposition::NotAssessed(
                "complete DescribeDBClusters scope for this DB cluster's account and region",
            );
        }
        let Some(id) = text_field(root, f.id) else {
            return Disposition::NotAssessed(
                "DBClusterIdentifier matching the inventory resource ID",
            );
        };
        if id != resource.id.as_str() {
            return Disposition::NotAssessed(
                "DBClusterIdentifier matching the inventory resource ID",
            );
        }
        let Some(status) = text_field(root, f.status) else {
            return Disposition::NotAssessed("Status field present in text form");
        };
        let Some(allocated) = int_field(root, f.allocated_storage) else {
            return Disposition::NotAssessed("AllocatedStorage field present in integer form");
        };
        (id, status, allocated, f.tags)
    } else {
        let Some(f) = &inv.db_instance else {
            return Disposition::NotAssessed("reviewed RDS DescribeDBInstances schema");
        };
        if !refs_complete(context, resource, RDS, "DescribeDBInstances") {
            return Disposition::NotAssessed(
                "complete DescribeDBInstances scope for this DB instance's account and region",
            );
        }
        let Some(id) = text_field(root, f.id) else {
            return Disposition::NotAssessed(
                "DBInstanceIdentifier matching the inventory resource ID",
            );
        };
        if id != resource.id.as_str() {
            return Disposition::NotAssessed(
                "DBInstanceIdentifier matching the inventory resource ID",
            );
        }
        let Some(status) = text_field(root, f.status) else {
            return Disposition::NotAssessed("DBInstanceStatus field present in text form");
        };
        let Some(allocated) = int_field(root, f.allocated_storage) else {
            return Disposition::NotAssessed("AllocatedStorage field present in integer form");
        };
        (id, status, allocated, f.tags)
    };
    match protection(root, tags) {
        Observed::Known(ProtectionState::Unprotected) => {
            if status == "stopped" && allocated > 0 {
                Disposition::Finding {
                    reason: "stopped DB with allocated storage, explicitly marked unprotected, in complete scope; continuous stopped-state history and retention protection unknown",
                    age_days: None,
                    savings: None,
                }
            } else {
                Disposition::NoFinding
            }
        }
        Observed::Known(_) => Disposition::NoFinding,
        Observed::Missing | Observed::Partial => Disposition::NotAssessed(PROTECTION_REQUIRED),
    }
}

pub fn empty_db_cluster(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed RDS catalog schema");
    };
    let Some(f) = &inv.db_cluster else {
        return Disposition::NotAssessed("reviewed RDS DescribeDBClusters schema");
    };
    if !refs_complete(context, resource, RDS, "DescribeDBClusters")
        || !refs_complete(context, resource, RDS, "DescribeDBInstances")
    {
        return Disposition::NotAssessed(
            "complete DescribeDBClusters and DescribeDBInstances scope for this DB cluster's account and region",
        );
    }
    let root = record.root();
    let Some(id) = text_field(root, f.id) else {
        return Disposition::NotAssessed("DBClusterIdentifier matching the inventory resource ID");
    };
    if id != resource.id.as_str() {
        return Disposition::NotAssessed("DBClusterIdentifier matching the inventory resource ID");
    }
    let Some(status) = text_field(root, f.status) else {
        return Disposition::NotAssessed("Status field present in text form");
    };
    let Some(allocated) = int_field(root, f.allocated_storage) else {
        return Disposition::NotAssessed("AllocatedStorage field present in integer form");
    };
    if status != "available" || allocated <= 0 {
        return Disposition::NoFinding;
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed(
            "complete DescribeDBInstances scope for this DB cluster's account and region",
        );
    };
    if incomplete_scope(refs, &[(RDS, "DescribeDBInstances")]) {
        return Disposition::NotAssessed(
            "complete DescribeDBInstances scope for this DB cluster's account and region",
        );
    }
    if refs.db_instance_unreadable {
        return Disposition::NotAssessed(
            "readable DBClusterIdentifier in DescribeDBInstances scope",
        );
    }
    if refs.db_instance_cluster_ids.contains(id) {
        return Disposition::NotAssessed("30-day queries and connections");
    }
    match protection(root, f.tags) {
        Observed::Known(ProtectionState::Unprotected) => Disposition::Finding {
            reason: "available DB cluster with allocated storage, explicitly marked unprotected, and no DBInstance members in complete DescribeDBInstances scope; cluster-hours and standby role unknown",
            age_days: None,
            savings: None,
        },
        Observed::Known(_) => Disposition::NoFinding,
        Observed::Missing | Observed::Partial => Disposition::NotAssessed(PROTECTION_REQUIRED),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use inventory_core::record::Value;

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
            .expect("catalog bytes")
    }

    fn tags_plan(cat: &RuntimeCatalog<'static>, op: &str) -> (FieldId, FieldId, FieldId) {
        let plan = cat.lookup(RDS, op).expect("plan");
        let emission = plan.resource_emissions().primary();
        let TagPlan::List { path, key, value } = emission.tags().expect("tags") else {
            panic!("tags")
        };
        let [tags] = &**path else { panic!("tags path") };
        (*tags, *key, *value)
    }

    fn tagged_record(
        id: FieldId,
        status: FieldId,
        alloc: FieldId,
        tags: FieldId,
        key: FieldId,
        value: FieldId,
        name: &str,
        status_text: &str,
        allocated: i64,
        protection: &str,
    ) -> Record {
        let mut map = std::collections::BTreeMap::new();
        map.insert(
            inventory_core::record::Key::Field(id),
            Value::Text(name.into()),
        );
        map.insert(
            inventory_core::record::Key::Field(status),
            Value::Text(status_text.into()),
        );
        map.insert(
            inventory_core::record::Key::Field(alloc),
            Value::Int(allocated),
        );
        map.insert(
            inventory_core::record::Key::Field(tags),
            Value::List(vec![Value::Map(std::collections::BTreeMap::from([
                (
                    inventory_core::record::Key::Field(key),
                    Value::Text("inventory:waste-protection".into()),
                ),
                (
                    inventory_core::record::Key::Field(value),
                    Value::Text(protection.into()),
                ),
            ]))]),
        );
        Record::encode(&Value::Map(map)).expect("record encodes")
    }

    fn key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("account"),
            region: Region::parse("us-east-1").expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn run<'a>(
        catalog: RuntimeCatalog<'a>,
        records: Vec<(ResourceKey, Record)>,
        complete: bool,
        f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition,
    ) -> Disposition {
        let ctx = Context::new(&catalog, &records, 0, |_, _, _| complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    #[test]
    fn stopped_instance_finding_no_finding_missing_protection_and_id_mismatch() {
        let cat = catalog();
        let id = item_field(&cat, RDS, "DescribeDBInstances", "DBInstanceIdentifier").expect("id");
        let status =
            item_field(&cat, RDS, "DescribeDBInstances", "DBInstanceStatus").expect("status");
        let alloc =
            item_field(&cat, RDS, "DescribeDBInstances", "AllocatedStorage").expect("alloc");
        let (tags, key_f, value_f) = tags_plan(&cat, "DescribeDBInstances");
        let stopped = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "db-1",
            "stopped",
            100,
            "unprotected",
        );
        assert!(matches!(
            run(
                cat.clone(),
                vec![(key(DB_INSTANCE_KIND, "db-1"), stopped.clone())],
                true,
                stopped_retained_capacity
            ),
            Disposition::Finding { .. }
        ));
        let available = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "db-1",
            "available",
            100,
            "unprotected",
        );
        assert_eq!(
            run(
                cat.clone(),
                vec![(key(DB_INSTANCE_KIND, "db-1"), available)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NoFinding
        );
        let retained = tagged_record(
            id, status, alloc, tags, key_f, value_f, "db-1", "stopped", 100, "retained",
        );
        assert_eq!(
            run(
                cat.clone(),
                vec![(key(DB_INSTANCE_KIND, "db-1"), retained)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NoFinding
        );
        let mismatch = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "db-2",
            "stopped",
            100,
            "unprotected",
        );
        assert!(matches!(
            run(
                cat.clone(),
                vec![(key(DB_INSTANCE_KIND, "db-1"), mismatch)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NotAssessed(_)
        ));
        let untagged = {
            let mut map = std::collections::BTreeMap::new();
            map.insert(
                inventory_core::record::Key::Field(id),
                Value::Text("db-1".into()),
            );
            map.insert(
                inventory_core::record::Key::Field(status),
                Value::Text("stopped".into()),
            );
            map.insert(inventory_core::record::Key::Field(alloc), Value::Int(100));
            Record::encode(&Value::Map(map)).expect("record encodes")
        };
        assert!(matches!(
            run(
                cat,
                vec![(key(DB_INSTANCE_KIND, "db-1"), untagged)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn stopped_cluster_finding_no_finding_missing_protection_and_id_mismatch() {
        let cat = catalog();
        let id = item_field(&cat, RDS, "DescribeDBClusters", "DBClusterIdentifier").expect("id");
        let status = item_field(&cat, RDS, "DescribeDBClusters", "Status").expect("status");
        let alloc = item_field(&cat, RDS, "DescribeDBClusters", "AllocatedStorage").expect("alloc");
        let (tags, key_f, value_f) = tags_plan(&cat, "DescribeDBClusters");
        let stopped = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "cluster-1",
            "stopped",
            100,
            "unprotected",
        );
        assert!(matches!(
            run(
                cat.clone(),
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), stopped.clone())],
                true,
                stopped_retained_capacity
            ),
            Disposition::Finding { .. }
        ));
        let available = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "cluster-1",
            "available",
            100,
            "unprotected",
        );
        assert_eq!(
            run(
                cat.clone(),
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), available)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NoFinding
        );
        let mismatch = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "cluster-2",
            "stopped",
            100,
            "unprotected",
        );
        assert!(matches!(
            run(
                cat.clone(),
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), mismatch)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NotAssessed(_)
        ));
        let untagged = {
            let mut map = std::collections::BTreeMap::new();
            map.insert(
                inventory_core::record::Key::Field(id),
                Value::Text("cluster-1".into()),
            );
            map.insert(
                inventory_core::record::Key::Field(status),
                Value::Text("stopped".into()),
            );
            map.insert(inventory_core::record::Key::Field(alloc), Value::Int(100));
            Record::encode(&Value::Map(map)).expect("record encodes")
        };
        assert!(matches!(
            run(
                cat,
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), untagged)],
                true,
                stopped_retained_capacity
            ),
            Disposition::NotAssessed(_)
        ));
    }

    #[test]
    fn empty_db_cluster_zero_members_finding_member_not_assessed_and_missing_protection() {
        let cat = catalog();
        let id = item_field(&cat, RDS, "DescribeDBClusters", "DBClusterIdentifier").expect("id");
        let status = item_field(&cat, RDS, "DescribeDBClusters", "Status").expect("status");
        let alloc = item_field(&cat, RDS, "DescribeDBClusters", "AllocatedStorage").expect("alloc");
        let inst_cluster = item_field(&cat, RDS, "DescribeDBInstances", "DBClusterIdentifier")
            .expect("inst cluster");
        let (tags, key_f, value_f) = tags_plan(&cat, "DescribeDBClusters");
        let cluster = tagged_record(
            id,
            status,
            alloc,
            tags,
            key_f,
            value_f,
            "cluster-1",
            "available",
            100,
            "unprotected",
        );
        assert!(matches!(
            run(
                cat.clone(),
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), cluster.clone())],
                true,
                empty_db_cluster
            ),
            Disposition::Finding { .. }
        ));
        let member = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
            inventory_core::record::Key::Field(inst_cluster),
            Value::Text("cluster-1".into()),
        )])))
        .expect("member encodes");
        assert!(matches!(
            run(
                cat.clone(),
                vec![
                    (key(DB_CLUSTER_KIND, "cluster-1"), cluster.clone()),
                    (key(DB_INSTANCE_KIND, "db-1"), member)
                ],
                true,
                empty_db_cluster
            ),
            Disposition::NotAssessed(_)
        ));
        let untagged = {
            let mut map = std::collections::BTreeMap::new();
            map.insert(
                inventory_core::record::Key::Field(id),
                Value::Text("cluster-1".into()),
            );
            map.insert(
                inventory_core::record::Key::Field(status),
                Value::Text("available".into()),
            );
            map.insert(inventory_core::record::Key::Field(alloc), Value::Int(100));
            Record::encode(&Value::Map(map)).expect("record encodes")
        };
        assert!(matches!(
            run(
                cat,
                vec![(key(DB_CLUSTER_KIND, "cluster-1"), untagged)],
                true,
                empty_db_cluster
            ),
            Disposition::NotAssessed(_)
        ));
    }
}
#[cfg(test)]
mod catalog_resolves {
    use super::*;
    #[test]
    fn every_field_lookup_resolves_against_real_catalog() {
        let cat =
            RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))
                .expect("catalog bytes");
        for (op, names) in [
            (
                "DescribeDBInstances",
                vec![
                    "DBInstanceIdentifier",
                    "DBInstanceStatus",
                    "AllocatedStorage",
                    "DBClusterIdentifier",
                ],
            ),
            (
                "DescribeDBClusters",
                vec!["DBClusterIdentifier", "Status", "AllocatedStorage"],
            ),
        ] {
            let plan = cat.lookup(RDS, op).expect("plan");
            let emission = plan.resource_emissions().primary();
            let item = item_shape(plan, emission).expect("item shape");
            let svc = plan.service();
            for name in names {
                assert!(member(&svc, item, name).is_some(), "{op} {name}");
            }
            assert!(emission.tags().is_some(), "{op} tags");
        }
    }
}
