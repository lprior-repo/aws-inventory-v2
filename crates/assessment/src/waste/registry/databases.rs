use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member};
use inventory_core::{
    catalog::{Target, runtime::RuntimeCatalog},
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const RDS: &str = "rds";
const DYNAMODB: &str = "dynamodb";
const ELASTICACHE: &str = "elasticache";
const REDSHIFT: &str = "redshift";
const OPENSEARCH: &str = "opensearch";

const DB_INSTANCE_KIND: &str = "AWS::RDS::DBInstance";
const DB_CLUSTER_KIND: &str = "AWS::RDS::DBCluster";
const DYNAMODB_TABLE_KIND: &str = "AWS::DynamoDB::Table";
const CACHE_CLUSTER_KIND: &str = "AWS::ElastiCache::CacheCluster";
const REDSHIFT_CLUSTER_KIND: &str = "AWS::Redshift::Cluster";
const OPENSEARCH_DOMAIN_KIND: &str = "AWS::OpenSearchService::Domain";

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

fn struct_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    name: &str,
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let _ = emission;
    let Target::Shape(output) = plan.operation().output().ok()? else {
        return None;
    };
    let svc = plan.service();
    member(&svc, Target::Shape(output), name).map(|m| m.id)
}

fn list_pair_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    list_name: &str,
    member_name: &str,
) -> Option<(FieldId, FieldId)> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let list_member = member(&svc, item, list_name)?;
    let Target::Shape(list_shape) = list_member.target else {
        return None;
    };
    let element = svc.shape(list_shape).ok()??.element().ok()??;
    member(&svc, element, member_name).map(|m| (list_member.id, m.id))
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

fn present_text<'a>(root: MapRef<'a>, id: FieldId) -> Option<Option<&'a str>> {
    match field(root, id) {
        Some(ValueRef::Text(text)) => Some(Some(text)),
        Some(_) => Some(None),
        None => None,
    }
}

fn collect_list_text_optional<'a>(
    root: MapRef<'a>,
    list_id: FieldId,
    mut visit: impl FnMut(MapRef<'a>) -> Option<Option<&'a str>>,
) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else { bad = true; return (out, bad); };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Map(map)) => match visit(map) {
                        Some(Some(text)) => { out.insert(text); }
                        Some(None) => bad = true,
                        None => {}
                    },
                    _ => bad = true,
                }
            }
        }
        Some(_) => bad = true,
        None => {}
    }
    (out, bad)
}

pub(super) struct Inventory<'a> {
    db_instance: Option<DbInstanceFields>,
    db_cluster: Option<DbClusterFields>,
    dynamodb_table: Option<DynamoDbFields>,
    cache_cluster: Option<CacheClusterFields>,
    redshift_cluster: Option<RedshiftFields>,
    opensearch_domain: Option<OpenSearchFields>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct DbInstanceFields {
    id: FieldId,
    status: FieldId,
    allocated_storage: FieldId,
    cluster_id: FieldId,
}

struct DbClusterFields {
    id: FieldId,
    status: FieldId,
    allocated_storage: FieldId,
}

struct DynamoDbFields {
    name: FieldId,
    status: FieldId,
    item_count: FieldId,
    table_size_bytes: FieldId,
}

struct CacheClusterFields {
    id: FieldId,
    status: FieldId,
    num_nodes: FieldId,
}

struct RedshiftFields {
    id: FieldId,
    status: FieldId,
    num_nodes: FieldId,
}

struct OpenSearchFields {
    name: FieldId,
    status_list: FieldId,
    status: FieldId,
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
        let db_instance = item_field(catalog, RDS, "DescribeDBInstances", "DBInstanceIdentifier").and_then(|id| {
            item_field(catalog, RDS, "DescribeDBInstances", "DBInstanceStatus").and_then(|status| {
                item_field(catalog, RDS, "DescribeDBInstances", "AllocatedStorage").and_then(|allocated_storage| {
                    item_field(catalog, RDS, "DescribeDBInstances", "DBClusterIdentifier").map(|cluster_id| DbInstanceFields { id, status, allocated_storage, cluster_id })
                })
            })
        });
        let db_cluster = item_field(catalog, RDS, "DescribeDBClusters", "DBClusterIdentifier").and_then(|id| {
            item_field(catalog, RDS, "DescribeDBClusters", "Status").and_then(|status| {
                item_field(catalog, RDS, "DescribeDBClusters", "AllocatedStorage").map(|allocated_storage| DbClusterFields { id, status, allocated_storage })
            })
        });
        let dynamodb_table = struct_field(catalog, DYNAMODB, "DescribeTable", "TableName").and_then(|name| {
            struct_field(catalog, DYNAMODB, "DescribeTable", "Status").and_then(|status| {
                struct_field(catalog, DYNAMODB, "DescribeTable", "ItemCount").and_then(|item_count| {
                    struct_field(catalog, DYNAMODB, "DescribeTable", "TableSizeBytes").map(|table_size_bytes| DynamoDbFields { name, status, item_count, table_size_bytes })
                })
            })
        });
        let cache_cluster = item_field(catalog, ELASTICACHE, "DescribeCacheClusters", "CacheClusterId").and_then(|id| {
            item_field(catalog, ELASTICACHE, "DescribeCacheClusters", "CacheClusterStatus").and_then(|status| {
                item_field(catalog, ELASTICACHE, "DescribeCacheClusters", "NumCacheNodes").map(|num_nodes| CacheClusterFields { id, status, num_nodes })
            })
        });
        let redshift_cluster = item_field(catalog, REDSHIFT, "DescribeClusters", "ClusterIdentifier").and_then(|id| {
            item_field(catalog, REDSHIFT, "DescribeClusters", "ClusterStatus").and_then(|status| {
                item_field(catalog, REDSHIFT, "DescribeClusters", "NumberOfNodeInstances").map(|num_nodes| RedshiftFields { id, status, num_nodes })
            })
        });
        let opensearch_domain = item_field(catalog, OPENSEARCH, "DescribeDomains", "DomainName").and_then(|name| {
            list_pair_field(catalog, OPENSEARCH, "DescribeDomains", "DomainStatusList", "DomainStatus").map(|(status_list, status)| OpenSearchFields { name, status_list, status })
        });
        let mut scoped: BTreeMap<(&'a str, &'a str), Refs<'a>> = BTreeMap::new();
        for (resource, _) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                DB_INSTANCE_KIND => Some((RDS, "DescribeDBInstances")),
                DB_CLUSTER_KIND => Some((RDS, "DescribeDBClusters")),
                DYNAMODB_TABLE_KIND => Some((DYNAMODB, "DescribeTable")),
                CACHE_CLUSTER_KIND => Some((ELASTICACHE, "DescribeCacheClusters")),
                REDSHIFT_CLUSTER_KIND => Some((REDSHIFT, "DescribeClusters")),
                OPENSEARCH_DOMAIN_KIND => Some((OPENSEARCH, "DescribeDomains")),
                _ => None,
            };
            if let Some((svc, op)) = op {
                if !complete(resource, svc, op) {
                    scoped.entry(scope(resource)).or_default().incomplete_ops.insert((svc, op));
                }
            }
        }
        for (resource, record) in records {
            let refs = scoped.entry(scope(resource)).or_default();
            if resource.kind.as_str() == DB_INSTANCE_KIND {
                if let Some(f) = &db_instance {
                    if complete(resource, RDS, "DescribeDBInstances") {
                        let root = record.root();
                        if let Some(id) = text_field(root, f.cluster_id) {
                            refs.db_instance_cluster_ids.insert(id);
                        } else if field(root, f.cluster_id).is_some() {
                            refs.db_instance_unreadable = true;
                        }
                    }
                }
            }
        }
        Some(Self {
            db_instance,
            db_cluster,
            dynamodb_table,
            cache_cluster,
            redshift_cluster,
            opensearch_domain,
            scoped,
        })
    }
}

fn scope<'a>(resource: &'a ResourceKey) -> (&'a str, &'a str) {
    (resource.account.as_str(), resource.region.as_str())
}

fn refs_complete(context: &Context<'_>, resource: &ResourceKey, service: &str, operation: &str) -> bool {
    context.scope_complete(resource, service, operation)
}

fn incomplete_scope(refs: &Refs, ops: &[(&str, &str)]) -> bool {
    ops.iter().any(|(svc, op)| refs.incomplete_ops.contains(&(*svc, *op)))
}

pub fn stopped_retained_capacity(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed RDS catalog schema");
    };
    let Some(f) = &inv.db_instance else {
        return Disposition::NotAssessed("reviewed RDS DescribeDBInstances schema");
    };
    if !refs_complete(context, resource, RDS, "DescribeDBInstances") {
        return Disposition::NotAssessed("complete DescribeDBInstances scope for this DB instance's account and region");
    }
    let Some(id) = text_field(record.root(), f.id) else {
        return Disposition::NotAssessed("DBInstanceIdentifier matching the inventory resource ID");
    };
    let Some(status) = text_field(record.root(), f.status) else {
        return Disposition::NotAssessed("DBInstanceStatus field present in text form");
    };
    let Some(allocated) = int_field(record.root(), f.allocated_storage) else {
        return Disposition::NotAssessed("AllocatedStorage field present in integer form");
    };
    if status == "stopped" && allocated > 0 {
        return Disposition::Finding {
            reason: "stopped DB instance with allocated storage in complete DescribeDBInstances scope; continuous stopped-state history and retention protection unknown",
            age_days: None,
            savings: None,
        };
    }
    let _ = id;
    Disposition::NoFinding
}

pub fn empty_db_cluster(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed RDS catalog schema");
    };
    let Some(f) = &inv.db_cluster else {
        return Disposition::NotAssessed("reviewed RDS DescribeDBClusters schema");
    };
    if !refs_complete(context, resource, RDS, "DescribeDBClusters") || !refs_complete(context, resource, RDS, "DescribeDBInstances") {
        return Disposition::NotAssessed("complete DescribeDBClusters and DescribeDBInstances scope for this DB cluster's account and region");
    }
    let Some(id) = text_field(record.root(), f.id) else {
        return Disposition::NotAssessed("DBClusterIdentifier matching the inventory resource ID");
    };
    let Some(status) = text_field(record.root(), f.status) else {
        return Disposition::NotAssessed("Status field present in text form");
    };
    let Some(allocated) = int_field(record.root(), f.allocated_storage) else {
        return Disposition::NotAssessed("AllocatedStorage field present in integer form");
    };
    if status != "available" || allocated <= 0 {
        return Disposition::NoFinding;
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed("complete DescribeDBInstances scope for this DB cluster's account and region");
    };
    if incomplete_scope(refs, &[(RDS, "DescribeDBInstances")]) {
        return Disposition::NotAssessed("complete DescribeDBInstances scope for this DB cluster's account and region");
    }
    if refs.db_instance_unreadable {
        return Disposition::NotAssessed("readable DBClusterIdentifier in DescribeDBInstances scope");
    }
    if refs.db_instance_cluster_ids.contains(id) {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "available DB cluster with allocated storage and no DBInstance members in complete DescribeDBInstances scope; cluster-hours and standby role unknown",
        age_days: None,
        savings: None,
    }
}

pub fn empty_dynamodb_table(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed DynamoDB catalog schema");
    };
    let Some(f) = &inv.dynamodb_table else {
        return Disposition::NotAssessed("reviewed DynamoDB DescribeTable schema");
    };
    if !refs_complete(context, resource, DYNAMODB, "DescribeTable") {
        return Disposition::NotAssessed("complete DescribeTable scope for this table's account and region");
    }
    let Some(name) = text_field(record.root(), f.name) else {
        return Disposition::NotAssessed("TableName matching the inventory resource ID");
    };
    let Some(status) = text_field(record.root(), f.status) else {
        return Disposition::NotAssessed("Status field present in text form");
    };
    let Some(items) = int_field(record.root(), f.item_count) else {
        return Disposition::NotAssessed("ItemCount field present in integer form");
    };
    let Some(bytes) = int_field(record.root(), f.table_size_bytes) else {
        return Disposition::NotAssessed("TableSizeBytes field present in integer form");
    };
    if status == "ACTIVE" && items == 0 && bytes == 0 {
        return Disposition::Finding {
            reason: "ACTIVE DynamoDB table with zero items and zero bytes in complete DescribeTable scope; 30-day read and write capacity metrics unknown",
            age_days: None,
            savings: None,
        };
    }
    let _ = name;
    Disposition::NoFinding
}

pub fn empty_cache_cluster(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed ElastiCache catalog schema");
    };
    let Some(f) = &inv.cache_cluster else {
        return Disposition::NotAssessed("reviewed ElastiCache DescribeCacheClusters schema");
    };
    if !refs_complete(context, resource, ELASTICACHE, "DescribeCacheClusters") {
        return Disposition::NotAssessed("complete DescribeCacheClusters scope for this cache cluster's account and region");
    }
    let Some(id) = text_field(record.root(), f.id) else {
        return Disposition::NotAssessed("CacheClusterId matching the inventory resource ID");
    };
    let Some(status) = text_field(record.root(), f.status) else {
        return Disposition::NotAssessed("CacheClusterStatus field present in text form");
    };
    let Some(nodes) = int_field(record.root(), f.num_nodes) else {
        return Disposition::NotAssessed("NumCacheNodes field present in integer form");
    };
    if status == "available" && nodes == 0 {
        return Disposition::Finding {
            reason: "available ElastiCache cluster with zero cache nodes in complete DescribeCacheClusters scope; 30-day command history and standby role unknown",
            age_days: None,
            savings: None,
        };
    }
    let _ = id;
    Disposition::NoFinding
}

pub fn empty_redshift_cluster(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed Redshift catalog schema");
    };
    let Some(f) = &inv.redshift_cluster else {
        return Disposition::NotAssessed("reviewed Redshift DescribeClusters schema");
    };
    if !refs_complete(context, resource, REDSHIFT, "DescribeClusters") {
        return Disposition::NotAssessed("complete DescribeClusters scope for this Redshift cluster's account and region");
    }
    let Some(id) = text_field(record.root(), f.id) else {
        return Disposition::NotAssessed("ClusterIdentifier matching the inventory resource ID");
    };
    let Some(status) = text_field(record.root(), f.status) else {
        return Disposition::NotAssessed("ClusterStatus field present in text form");
    };
    let Some(nodes) = int_field(record.root(), f.num_nodes) else {
        return Disposition::NotAssessed("NumberOfNodeInstances field present in integer form");
    };
    if status == "available" && nodes == 0 {
        return Disposition::Finding {
            reason: "available Redshift cluster with zero node instances in complete DescribeClusters scope; 30-day query and connection history and recovery role unknown",
            age_days: None,
            savings: None,
        };
    }
    let _ = id;
    Disposition::NoFinding
}

pub fn active_opensearch_domain(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.databases else {
        return Disposition::NotAssessed("reviewed OpenSearch catalog schema");
    };
    let Some(f) = &inv.opensearch_domain else {
        return Disposition::NotAssessed("reviewed OpenSearch DescribeDomains schema");
    };
    if !refs_complete(context, resource, OPENSEARCH, "DescribeDomains") {
        return Disposition::NotAssessed("complete DescribeDomains scope for this domain's account and region");
    }
    let Some(name) = text_field(record.root(), f.name) else {
        return Disposition::NotAssessed("DomainName matching the inventory resource ID");
    };
    let (statuses, bad) = collect_list_text_optional(record.root(), f.status_list, |entry| present_text(entry, f.status));
    if bad {
        return Disposition::NotAssessed("readable DomainStatus in DescribeDomains scope");
    }
    if statuses.contains("Active") {
        return Disposition::Finding {
            reason: "Active OpenSearch domain in complete DescribeDomains scope; 30-day request history, domain-hours and index retention unknown",
            age_days: None,
            savings: None,
        };
    }
    let _ = name;
    Disposition::NoFinding
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use inventory_core::record::Value;

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog")).expect("catalog bytes")
    }

    fn record_with(id: FieldId, value: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(id), value)]))).expect("record encodes")
    }

    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(a), av), (inventory_core::record::Key::Field(b), bv)]))).expect("record encodes")
    }

    fn record_three(a: FieldId, av: Value, b: FieldId, bv: Value, c: FieldId, cv: Value) -> Record {
        Record::encode(&Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(a), av), (inventory_core::record::Key::Field(b), bv), (inventory_core::record::Key::Field(c), cv)]))).expect("record encodes")
    }

    fn key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("account"),
            region: Region::parse("us-east-1").expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn run<'a>(catalog: RuntimeCatalog<'a>, records: Vec<(ResourceKey, Record)>, complete: bool, f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition) -> Disposition {
        let ctx = Context::new(&catalog, &records, 0, |_, _, _| complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    #[test]
    fn stopped_db_instance_finding_no_finding_missing_and_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, RDS, "DescribeDBInstances", "DBInstanceIdentifier").expect("db instance id");
        let status = item_field(&cat, RDS, "DescribeDBInstances", "DBInstanceStatus").expect("db instance status");
        let alloc = item_field(&cat, RDS, "DescribeDBInstances", "AllocatedStorage").expect("db instance allocated storage");
        let stopped = record_three(id, Value::Text("db-1".into()), status, Value::Text("stopped".into()), alloc, Value::Int(100));
        assert!(matches!(run(cat.clone(), vec![(key(DB_INSTANCE_KIND, "db-1"), stopped.clone())], true, stopped_retained_capacity), Disposition::Finding { .. }));
        let available = record_three(id, Value::Text("db-1".into()), status, Value::Text("available".into()), alloc, Value::Int(100));
        assert_eq!(run(cat.clone(), vec![(key(DB_INSTANCE_KIND, "db-1"), available)], true, stopped_retained_capacity), Disposition::NoFinding);
        let missing = record_two(id, Value::Text("db-1".into()), status, Value::Text("stopped".into()));
        assert!(matches!(run(cat.clone(), vec![(key(DB_INSTANCE_KIND, "db-1"), missing)], true, stopped_retained_capacity), Disposition::NotAssessed(_)));
        assert!(matches!(run(cat, vec![(key(DB_INSTANCE_KIND, "db-1"), stopped)], false, stopped_retained_capacity), Disposition::NotAssessed(_)));
    }

    #[test]
    fn empty_db_cluster_finding_no_finding_missing_and_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, RDS, "DescribeDBClusters", "DBClusterIdentifier").expect("db cluster id");
        let status = item_field(&cat, RDS, "DescribeDBClusters", "Status").expect("db cluster status");
        let alloc = item_field(&cat, RDS, "DescribeDBClusters", "AllocatedStorage").expect("db cluster allocated storage");
        let inst_cluster = item_field(&cat, RDS, "DescribeDBInstances", "DBClusterIdentifier").expect("db instance cluster id");
        let cluster = record_three(id, Value::Text("cluster-1".into()), status, Value::Text("available".into()), alloc, Value::Int(100));
        assert!(matches!(run(cat.clone(), vec![(key(DB_CLUSTER_KIND, "cluster-1"), cluster.clone())], true, empty_db_cluster), Disposition::Finding { .. }));
        let member = record_with(inst_cluster, Value::Text("cluster-1".into()));
        assert_eq!(run(cat.clone(), vec![(key(DB_CLUSTER_KIND, "cluster-1"), cluster.clone()), (key(DB_INSTANCE_KIND, "db-1"), member)], true, empty_db_cluster), Disposition::NoFinding);
        let missing = record_two(id, Value::Text("cluster-1".into()), status, Value::Text("available".into()));
        assert!(matches!(run(cat.clone(), vec![(key(DB_CLUSTER_KIND, "cluster-1"), missing)], true, empty_db_cluster), Disposition::NotAssessed(_)));
        assert!(matches!(run(cat, vec![(key(DB_CLUSTER_KIND, "cluster-1"), cluster)], false, empty_db_cluster), Disposition::NotAssessed(_)));
    }

    #[test]
    fn empty_cache_cluster_finding_no_finding_missing_and_unreadable() {
        let cat = catalog();
        let id = item_field(&cat, ELASTICACHE, "DescribeCacheClusters", "CacheClusterId").expect("cache cluster id");
        let status = item_field(&cat, ELASTICACHE, "DescribeCacheClusters", "CacheClusterStatus").expect("cache cluster status");
        let nodes = item_field(&cat, ELASTICACHE, "DescribeCacheClusters", "NumCacheNodes").expect("cache cluster nodes");
        let empty = record_three(id, Value::Text("cache-1".into()), status, Value::Text("available".into()), nodes, Value::Int(0));
        assert!(matches!(run(cat.clone(), vec![(key(CACHE_CLUSTER_KIND, "cache-1"), empty.clone())], true, empty_cache_cluster), Disposition::Finding { .. }));
        let filled = record_three(id, Value::Text("cache-1".into()), status, Value::Text("available".into()), nodes, Value::Int(2));
        assert_eq!(run(cat.clone(), vec![(key(CACHE_CLUSTER_KIND, "cache-1"), filled)], true, empty_cache_cluster), Disposition::NoFinding);
        let missing = record_two(id, Value::Text("cache-1".into()), status, Value::Text("available".into()));
        assert!(matches!(run(cat.clone(), vec![(key(CACHE_CLUSTER_KIND, "cache-1"), missing)], true, empty_cache_cluster), Disposition::NotAssessed(_)));
        assert!(matches!(run(cat, vec![(key(CACHE_CLUSTER_KIND, "cache-1"), empty)], false, empty_cache_cluster), Disposition::NotAssessed(_)));
    }
}
