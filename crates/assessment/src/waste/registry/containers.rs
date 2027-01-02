use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, member};
use inventory_core::{
    catalog::{Target, runtime::{ItemPlan, RuntimeCatalog}},
    inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
    record::{FieldId, MapRef, Record, Value, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const EKS: &str = "eks";
const ECR: &str = "ecr";
const LOGS: &str = "cloudwatch-logs";

const FARGATE_KIND: &str = "AWS::EKS::FargateProfile";
const EKS_CLUSTER_KIND: &str = "AWS::EKS::Cluster";
const ECR_REPO_KIND: &str = "AWS::ECR::Repository";
const ECR_IMAGE_KIND: &str = "AWS::ECR::Image";
const LOG_GROUP_KIND: &str = "AWS::Logs::LogGroup";

fn item_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    name: &str,
) -> Option<FieldId> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let (ItemPlan::Path(path) | ItemPlan::Select { path, .. }) = emission.items() else {
        return None;
    };
    let [items] = &**path else { return None };
    let svc = plan.service();
    let Target::Shape(output) = plan.operation().output().ok()? else {
        return None;
    };
    let list = svc.shape(output).ok()?? .members().ok()?.find_map(|entry| {
        let resolved = entry.ok()?;
        (resolved.id == *items).then_some(resolved.target)
    })?;
    let Target::Shape(shape) = list else { return None };
    let item = svc.shape(shape).ok()??.element().ok()?.unwrap_or(Target::Shape(shape));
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
        Some(ValueRef::Int(value)) => Some(value),
        _ => None,
    }
}

pub(super) struct Inventory<'a> {
    fargate: Option<FargateFields>,
    eks_cluster: Option<EksClusterFields>,
    ecr_repo: Option<EcrRepoFields>,
    ecr_image: Option<EcrImageFields>,
    log_group: Option<LogGroupFields>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct FargateFields {
    cluster_name: FieldId,
    fargate_name: FieldId,
}

struct EksClusterFields {
    name: FieldId,
}

struct EcrRepoFields {
    repository_name: FieldId,
    registry_id: FieldId,
}

struct EcrImageFields {
    repository_name: FieldId,
}

struct LogGroupFields {
    log_group_name: FieldId,
    retention_in_days: FieldId,
    stored_bytes: FieldId,
}

#[derive(Default)]
struct Refs<'a> {
    eks_cluster_names: BTreeSet<&'a str>,
    ecr_image_repo_names: BTreeSet<&'a str>,
    eks_cluster_unreadable: bool,
    ecr_image_unreadable: bool,
    log_group_unreadable: bool,
    incomplete_ops: BTreeSet<(&'static str, &'static str)>,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str, &str) -> bool,
    ) -> Option<Self> {
        let fargate = item_field(catalog, EKS, "DescribeFargateProfile", "clusterName").and_then(|cluster_name| {
            item_field(catalog, EKS, "DescribeFargateProfile", "fargateProfileName").map(|fargate_name| FargateFields { cluster_name, fargate_name })
        });
        let eks_cluster = item_field(catalog, EKS, "DescribeCluster", "name").map(|name| EksClusterFields { name });
        let ecr_repo = item_field(catalog, ECR, "DescribeRepositories", "repositoryName").and_then(|repository_name| {
            item_field(catalog, ECR, "DescribeRepositories", "registryId").map(|registry_id| EcrRepoFields { repository_name, registry_id })
        });
        let ecr_image = item_field(catalog, ECR, "DescribeImages", "repositoryName").map(|repository_name| EcrImageFields { repository_name });
        let log_group = item_field(catalog, LOGS, "DescribeLogGroups", "logGroupName").and_then(|log_group_name| {
            item_field(catalog, LOGS, "DescribeLogGroups", "retentionInDays").and_then(|retention_in_days| {
                item_field(catalog, LOGS, "DescribeLogGroups", "storedBytes").map(|stored_bytes| LogGroupFields { log_group_name, retention_in_days, stored_bytes })
            })
        });
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, _record) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                FARGATE_KIND => Some((EKS, "DescribeFargateProfile")),
                EKS_CLUSTER_KIND => Some((EKS, "DescribeCluster")),
                ECR_REPO_KIND => Some((ECR, "DescribeRepositories")),
                ECR_IMAGE_KIND => Some((ECR, "DescribeImages")),
                LOG_GROUP_KIND => Some((LOGS, "DescribeLogGroups")),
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
            match resource.kind.as_str() {
                EKS_CLUSTER_KIND if complete(resource, EKS, "DescribeCluster") => {
                    if let Some(f) = &eks_cluster {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.name) {
                            refs.eks_cluster_names.insert(name);
                        } else if field(root, f.name).is_some() {
                            refs.eks_cluster_unreadable = true;
                        }
                    }
                }
                ECR_IMAGE_KIND if complete(resource, ECR, "DescribeImages") => {
                    if let Some(f) = &ecr_image {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.repository_name) {
                            refs.ecr_image_repo_names.insert(name);
                        } else if field(root, f.repository_name).is_some() {
                            refs.ecr_image_unreadable = true;
                        }
                    }
                }
                LOG_GROUP_KIND if complete(resource, LOGS, "DescribeLogGroups") => {
                    if let Some(f) = &log_group {
                        let root = record.root();
                        if text_field(root, f.log_group_name).is_none() && field(root, f.log_group_name).is_some() {
                            refs.log_group_unreadable = true;
                        }
                    }
                }
                _ => {}
            }
        }
        Some(Self {
            fargate,
            eks_cluster,
            ecr_repo,
            ecr_image,
            log_group,
            scoped,
        })
    }
}

fn scope<'a>(resource: &'a ResourceKey) -> (&'a str, &'a str) {
    (resource.account.as_str(), resource.region.as_str())
}

fn incomplete_scope(refs: &Refs, ops: &[(&str, &str)]) -> bool {
    ops.iter().any(|(svc, op)| refs.incomplete_ops.contains(&(*svc, *op)))
}

pub fn eks_fargate_profile_orphan(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    let Some(f) = &inv.fargate else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    if inv.eks_cluster.is_none() {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    }
    if !context.scope_complete(resource, EKS, "DescribeFargateProfile") || !context.scope_complete(resource, EKS, "DescribeCluster") {
        return Disposition::NotAssessed("complete DescribeFargateProfile and DescribeCluster scope for this cluster's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed("complete DescribeCluster scope for this cluster's account and region");
    };
    if incomplete_scope(refs, &[(EKS, "DescribeCluster")]) || refs.eks_cluster_unreadable {
        return Disposition::NotAssessed("readable name in DescribeCluster scope");
    }
    let Some(cluster_name) = text_field(record.root(), f.cluster_name) else {
        return Disposition::NotAssessed("readable clusterName in DescribeFargateProfile scope");
    };
    if text_field(record.root(), f.fargate_name).is_none() {
        return Disposition::NotAssessed("readable fargateProfileName in DescribeFargateProfile scope");
    }
    if refs.eks_cluster_names.contains(cluster_name) {
        Disposition::NoFinding
    } else {
        Disposition::Finding { reason: "Fargate profile with no matching cluster in complete DescribeCluster scope; workload and billed hours unknown", age_days: None, savings: None }
    }
}

pub fn ecr_repository_empty(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed ECR catalog schema");
    };
    let Some(f) = &inv.ecr_repo else {
        return Disposition::NotAssessed("reviewed ECR catalog schema");
    };
    if inv.ecr_image.is_none() {
        return Disposition::NotAssessed("reviewed ECR catalog schema");
    }
    if !context.scope_complete(resource, ECR, "DescribeRepositories") || !context.scope_complete(resource, ECR, "DescribeImages") {
        return Disposition::NotAssessed("complete DescribeRepositories and DescribeImages scope for this repository's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed("complete DescribeImages scope for this repository's account and region");
    };
    if incomplete_scope(refs, &[(ECR, "DescribeImages")]) || refs.ecr_image_unreadable {
        return Disposition::NotAssessed("readable repositoryName in DescribeImages scope");
    }
    let Some(name) = text_field(record.root(), f.repository_name) else {
        return Disposition::NotAssessed("readable repositoryName in DescribeRepositories scope");
    };
    if refs.ecr_image_repo_names.contains(name) {
        Disposition::NoFinding
    } else {
        Disposition::Finding { reason: "repository with no images in complete DescribeImages scope; manifest and billed storage unknown", age_days: None, savings: None }
    }
}

pub fn log_group_infinite_retention(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    let Some(f) = &inv.log_group else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    if !context.scope_complete(resource, LOGS, "DescribeLogGroups") {
        return Disposition::NotAssessed("complete DescribeLogGroups scope for this log group's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return Disposition::NotAssessed("complete DescribeLogGroups scope for this log group's account and region");
    };
    if incomplete_scope(refs, &[(LOGS, "DescribeLogGroups")]) || refs.log_group_unreadable {
        return Disposition::NotAssessed("readable logGroupName in DescribeLogGroups scope");
    }
    if text_field(record.root(), f.log_group_name).is_none() {
        return Disposition::NotAssessed("readable logGroupName in DescribeLogGroups scope");
    }
    let root = record.root();
    let retention = match field(root, f.retention_in_days) {
        None => None,
        Some(ValueRef::Int(days)) => Some(days),
        Some(_) => return Disposition::NotAssessed("readable retentionInDays in DescribeLogGroups scope"),
    };
    let bytes = match field(root, f.stored_bytes) {
        None => None,
        Some(ValueRef::Int(bytes)) => Some(bytes),
        Some(_) => return Disposition::NotAssessed("readable storedBytes in DescribeLogGroups scope"),
    };
    match (retention, bytes) {
        (None, Some(bytes)) if bytes > 0 => Disposition::Finding { reason: "log group with no retentionInDays and storedBytes above 0 in complete DescribeLogGroups scope; audit and billed storage unknown", age_days: None, savings: None },
        (Some(_), Some(_)) => Disposition::NoFinding,
        _ => Disposition::NotAssessed("readable retentionInDays and storedBytes in DescribeLogGroups scope"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Value};

    fn catalog() -> RuntimeCatalog<'static> {
        RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog")).expect("catalog")
    }

    fn key(kind: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").expect("account"),
            region: Region::parse("us-east-1").expect("region"),
            kind: Kind::parse(kind).expect("kind"),
            id: ResourceId::parse(id).expect("id"),
        }
    }

    fn record_with(id: FieldId, value: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([(Key::Field(id), value)]))).expect("record encodes")
    }

    fn record_two(a: FieldId, av: Value, b: FieldId, bv: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([(Key::Field(a), av), (Key::Field(b), bv)]))).expect("record encodes")
    }

    fn record_three(a: FieldId, av: Value, b: FieldId, bv: Value, c: FieldId, cv: Value) -> Record {
        Record::encode(&Value::Map(BTreeMap::from([(Key::Field(a), av), (Key::Field(b), bv), (Key::Field(c), cv)]))).expect("record encodes")
    }

    fn fargate_record(cat: &RuntimeCatalog<'static>, cluster: &str, fargate: &str) -> (ResourceKey, Record) {
        let cluster_name = item_field(cat, EKS, "DescribeFargateProfile", "clusterName").expect("clusterName");
        let fargate_name = item_field(cat, EKS, "DescribeFargateProfile", "fargateProfileName").expect("fargateProfileName");
        (key(FARGATE_KIND, fargate), record_two(cluster_name, Value::Text(cluster.into()), fargate_name, Value::Text(fargate.into())))
    }

    fn cluster_record(cat: &RuntimeCatalog<'static>, name: &str) -> (ResourceKey, Record) {
        let name_id = item_field(cat, EKS, "DescribeCluster", "name").expect("name");
        (key(EKS_CLUSTER_KIND, name), record_with(name_id, Value::Text(name.into())))
    }

    fn repo_record(cat: &RuntimeCatalog<'static>, name: &str) -> (ResourceKey, Record) {
        let repository_name = item_field(cat, ECR, "DescribeRepositories", "repositoryName").expect("repositoryName");
        let registry_id = item_field(cat, ECR, "DescribeRepositories", "registryId").expect("registryId");
        (key(ECR_REPO_KIND, name), record_two(repository_name, Value::Text(name.into()), registry_id, Value::Text("123456789012".into())))
    }

    fn image_record(cat: &RuntimeCatalog<'static>, name: &str) -> (ResourceKey, Record) {
        let repository_name = item_field(cat, ECR, "DescribeImages", "repositoryName").expect("repositoryName");
        (key(ECR_IMAGE_KIND, name), record_with(repository_name, Value::Text(name.into())))
    }

    fn log_group_record(cat: &RuntimeCatalog<'static>, name: &str, retention: Option<i64>, bytes: i64) -> (ResourceKey, Record) {
        let log_group_name = item_field(cat, LOGS, "DescribeLogGroups", "logGroupName").expect("logGroupName");
        let retention_in_days = item_field(cat, LOGS, "DescribeLogGroups", "retentionInDays").expect("retentionInDays");
        let stored_bytes = item_field(cat, LOGS, "DescribeLogGroups", "storedBytes").expect("storedBytes");
        let record = match retention {
            Some(days) => record_three(log_group_name, Value::Text(name.into()), retention_in_days, Value::Int(days), stored_bytes, Value::Int(bytes)),
            None => record_two(log_group_name, Value::Text(name.into()), stored_bytes, Value::Int(bytes)),
        };
        (key(LOG_GROUP_KIND, name), record)
    }

    fn eval<'a>(cat: RuntimeCatalog<'a>, records: Vec<(ResourceKey, Record)>, complete: impl Fn(&ResourceKey, &str, &str) -> bool + 'a, f: fn(&Context<'_>, &ResourceKey, &Record) -> Disposition) -> Disposition {
        let ctx = Context::new(&cat, &records, 1_700_000_000_000, complete);
        f(&ctx, &ctx.records[0].0, &ctx.records[0].1)
    }

    #[test]
    fn fargate_profile_no_finding_when_cluster_present() {
        let cat = catalog();
        let records = vec![fargate_record(&cat, "prod", "fp1"), cluster_record(&cat, "prod")];
        assert_eq!(eval(cat, records, |_, _, _| true, eks_fargate_profile_orphan), Disposition::NoFinding);
    }

    #[test]
    fn fargate_profile_finding_when_cluster_absent_complete() {
        let cat = catalog();
        let records = vec![fargate_record(&cat, "prod", "fp1")];
        assert!(matches!(eval(cat, records, |_, _, _| true, eks_fargate_profile_orphan), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn fargate_profile_not_assessed_when_cluster_scope_incomplete() {
        let cat = catalog();
        let records = vec![fargate_record(&cat, "prod", "fp1")];
        assert!(matches!(eval(cat, records, |_, svc, op| !(svc == EKS && op == "DescribeCluster"), eks_fargate_profile_orphan), Disposition::NotAssessed(_)));
    }

    #[test]
    fn log_group_finding_when_no_retention_and_bytes() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", None, 100)];
        assert!(matches!(eval(cat, records, |_, _, _| true, log_group_infinite_retention), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn log_group_no_finding_when_retention_present() {
        let cat = catalog();
        let records = vec![log_group_record(&cat, "app", Some(30), 100)];
        assert_eq!(eval(cat, records, |_, _, _| true, log_group_infinite_retention), Disposition::NoFinding);
    }

    #[test]
    fn ecr_repository_no_finding_when_image_present() {
        let cat = catalog();
        let records = vec![repo_record(&cat, "app"), image_record(&cat, "app")];
        assert_eq!(eval(cat, records, |_, _, _| true, ecr_repository_empty), Disposition::NoFinding);
    }

    #[test]
    fn ecr_repository_finding_when_no_image() {
        let cat = catalog();
        let records = vec![repo_record(&cat, "app")];
        assert!(matches!(eval(cat, records, |_, _, _| true, ecr_repository_empty), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn ecr_repository_not_assessed_when_image_scope_incomplete() {
        let cat = catalog();
        let records = vec![repo_record(&cat, "app")];
        assert!(matches!(eval(cat, records, |_, svc, op| !(svc == ECR && op == "DescribeImages"), ecr_repository_empty), Disposition::NotAssessed(_)));
    }
}
