use super::{Context, Disposition};
use crate::waste::registry::snapshots::{field, item_shape, member};
use inventory_core::{
    catalog::{Target, runtime::RuntimeCatalog},
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::{BTreeMap, BTreeSet};

const EKS: &str = "eks";
const ECR: &str = "ecr";
const LOGS: &str = "cloudwatch-logs";
const CLOUDWATCH: &str = "cloudwatch";

#[cfg(test)]
const NODEGROUP_KIND: &str = "AWS::EKS::Nodegroup";
#[cfg(test)]
const FARGATE_KIND: &str = "AWS::EKS::FargateProfile";
const EKS_CLUSTER_KIND: &str = "AWS::EKS::Cluster";
const ECR_REPO_KIND: &str = "AWS::ECR::Repository";
const ECR_IMAGE_KIND: &str = "AWS::ECR::Image";
const LOG_GROUP_KIND: &str = "AWS::Logs::LogGroup";
const ALARM_KIND: &str = "AWS::CloudWatch::Alarm";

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

fn nested_field(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    outer: &str,
    inner: &str,
) -> Option<(FieldId, FieldId)> {
    let plan = catalog.lookup(service, operation)?;
    let emission = plan.resource_emissions().primary();
    let item = item_shape(plan, emission)?;
    let svc = plan.service();
    let outer_member = member(&svc, item, outer)?;
    let Target::Shape(shape) = outer_member.target else { return None };
    let inner_member = member(&svc, Target::Shape(shape), inner)?;
    Some((outer_member.id, inner_member.id))
}

fn list_item_field(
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
    let Target::Shape(list_shape) = list_member.target else { return None };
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
        Some(ValueRef::Int(value)) => Some(value),
        _ => None,
    }
}

fn collect_list_text<'a>(
    root: MapRef<'a>,
    list_id: FieldId,
    mut visit: impl FnMut(MapRef<'a>) -> Option<&'a str>,
) -> (BTreeSet<&'a str>, bool) {
    let mut out = BTreeSet::new();
    let mut bad = false;
    match field(root, list_id) {
        Some(ValueRef::List(list)) => {
            let Ok(entries) = list.try_iter() else { bad = true; return (out, bad); };
            for entry in entries {
                match entry {
                    Ok(ValueRef::Map(map)) => match visit(map) {
                        Some(text) => { out.insert(text); }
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
    nodegroup: Option<NodegroupFields>,
    fargate: Option<FargateFields>,
    eks_cluster: Option<EksClusterFields>,
    ecr_repo: Option<EcrRepoFields>,
    ecr_image: Option<EcrImageFields>,
    log_group: Option<LogGroupFields>,
    alarm: Option<AlarmFields>,
    scoped: BTreeMap<(&'a str, &'a str), Refs<'a>>,
}

struct NodegroupFields {
    cluster_name: FieldId,
    nodegroup_name: FieldId,
    scaling_config: FieldId,
    desired_size: FieldId,
}

struct FargateFields {
    cluster_name: FieldId,
    fargate_name: FieldId,
}

struct EksClusterFields {
    cluster_name: FieldId,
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

struct AlarmFields {
    alarm_name: FieldId,
    alarm_actions: FieldId,
    state_value: FieldId,
}

#[derive(Default)]
struct Refs<'a> {
    nodegroup_cluster_names: BTreeSet<&'a str>,
    fargate_cluster_names: BTreeSet<&'a str>,
    eks_cluster_names: BTreeSet<&'a str>,
    ecr_repo_names: BTreeSet<&'a str>,
    ecr_image_repo_names: BTreeSet<&'a str>,
    log_group_names: BTreeSet<&'a str>,
    alarm_names: BTreeSet<&'a str>,
    nodegroup_unreadable: bool,
    fargate_unreadable: bool,
    eks_cluster_unreadable: bool,
    ecr_repo_unreadable: bool,
    ecr_image_unreadable: bool,
    log_group_unreadable: bool,
    alarm_unreadable: bool,
    incomplete_ops: BTreeSet<(&'static str, &'static str)>,
}

impl<'a> Inventory<'a> {
    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str, &str) -> bool,
    ) -> Option<Self> {
        let nodegroup = item_field(catalog, EKS, "DescribeNodegroup", "clusterName").and_then(|cluster_name| {
            item_field(catalog, EKS, "DescribeNodegroup", "nodegroupName").and_then(|nodegroup_name| {
                nested_field(catalog, EKS, "DescribeNodegroup", "scalingConfig", "desiredSize").map(|(scaling_config, desired_size)| NodegroupFields { cluster_name, nodegroup_name, scaling_config, desired_size })
            })
        });
        let fargate = item_field(catalog, EKS, "DescribeFargateProfile", "clusterName").and_then(|cluster_name| {
            item_field(catalog, EKS, "DescribeFargateProfile", "fargateProfileName").map(|fargate_name| FargateFields { cluster_name, fargate_name })
        });
        let eks_cluster = item_field(catalog, EKS, "DescribeCluster", "clusterName").map(|cluster_name| EksClusterFields { cluster_name });
        let ecr_repo = item_field(catalog, ECR, "DescribeRepositories", "repositoryName").and_then(|repository_name| {
            item_field(catalog, ECR, "DescribeRepositories", "registryId").map(|registry_id| EcrRepoFields { repository_name, registry_id })
        });
        let ecr_image = item_field(catalog, ECR, "DescribeImages", "repositoryName").map(|repository_name| EcrImageFields { repository_name });
        let log_group = item_field(catalog, LOGS, "DescribeLogGroups", "logGroupName").and_then(|log_group_name| {
            item_field(catalog, LOGS, "DescribeLogGroups", "retentionInDays").and_then(|retention_in_days| {
                item_field(catalog, LOGS, "DescribeLogGroups", "storedBytes").map(|stored_bytes| LogGroupFields { log_group_name, retention_in_days, stored_bytes })
            })
        });
        let alarm = item_field(catalog, CLOUDWATCH, "DescribeAlarms", "AlarmName").and_then(|alarm_name| {
            item_field(catalog, CLOUDWATCH, "DescribeAlarms", "AlarmActions").and_then(|alarm_actions| {
                item_field(catalog, CLOUDWATCH, "DescribeAlarms", "StateValue").map(|state_value| AlarmFields { alarm_name, alarm_actions, state_value })
            })
        });
        let mut scoped: BTreeMap<(&str, &str), Refs> = BTreeMap::new();
        for (resource, _record) in records {
            let op: Option<(&'static str, &'static str)> = match resource.kind.as_str() {
                NODEGROUP_KIND => Some((EKS, "DescribeNodegroup")),
                FARGATE_KIND => Some((EKS, "DescribeFargateProfile")),
                EKS_CLUSTER_KIND => Some((EKS, "DescribeCluster")),
                ECR_REPO_KIND => Some((ECR, "DescribeRepositories")),
                ECR_IMAGE_KIND => Some((ECR, "DescribeImages")),
                LOG_GROUP_KIND => Some((LOGS, "DescribeLogGroups")),
                ALARM_KIND => Some((CLOUDWATCH, "DescribeAlarms")),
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
                NODEGROUP_KIND if complete(resource, EKS, "DescribeNodegroup") => {
                    if let Some(f) = &nodegroup {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.cluster_name) {
                            refs.nodegroup_cluster_names.insert(name);
                        } else if field(root, f.cluster_name).is_some() {
                            refs.nodegroup_unreadable = true;
                        }
                    }
                }
                FARGATE_KIND if complete(resource, EKS, "DescribeFargateProfile") => {
                    if let Some(f) = &fargate {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.cluster_name) {
                            refs.fargate_cluster_names.insert(name);
                        } else if field(root, f.cluster_name).is_some() {
                            refs.fargate_unreadable = true;
                        }
                    }
                }
                EKS_CLUSTER_KIND if complete(resource, EKS, "DescribeCluster") => {
                    if let Some(f) = &eks_cluster {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.cluster_name) {
                            refs.eks_cluster_names.insert(name);
                        } else if field(root, f.cluster_name).is_some() {
                            refs.eks_cluster_unreadable = true;
                        }
                    }
                }
                ECR_REPO_KIND if complete(resource, ECR, "DescribeRepositories") => {
                    if let Some(f) = &ecr_repo {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.repository_name) {
                            refs.ecr_repo_names.insert(name);
                        } else if field(root, f.repository_name).is_some() {
                            refs.ecr_repo_unreadable = true;
                        }
                    }
                }
                ECR_IMAGE_KIND if complete(resource, ECR, "DescribeImages") => {
                    if let Some(f) = &ecr_image {
                        let root = record.root();
                        let (names, bad) = collect_list_text(root, f.repository_name, |entry| text_field(entry, f.repository_name));
                        refs.ecr_image_repo_names.extend(names);
                        refs.ecr_image_unreadable |= bad;
                    }
                }
                LOG_GROUP_KIND if complete(resource, LOGS, "DescribeLogGroups") => {
                    if let Some(f) = &log_group {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.log_group_name) {
                            refs.log_group_names.insert(name);
                        } else if field(root, f.log_group_name).is_some() {
                            refs.log_group_unreadable = true;
                        }
                    }
                }
                ALARM_KIND if complete(resource, CLOUDWATCH, "DescribeAlarms") => {
                    if let Some(f) = &alarm {
                        let root = record.root();
                        if let Some(name) = text_field(root, f.alarm_name) {
                            refs.alarm_names.insert(name);
                        } else if field(root, f.alarm_name).is_some() {
                            refs.alarm_unreadable = true;
                        }
                    }
                }
                _ => {}
            }
        }
        Some(Self {
            nodegroup,
            fargate,
            eks_cluster,
            ecr_repo,
            ecr_image,
            log_group,
            alarm,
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

fn decide_nodegroup_idle(complete: bool, unreadable: bool, desired: Option<i64>) -> Disposition {
    if !complete || unreadable || desired.is_none() {
        return Disposition::NotAssessed("complete DescribeNodegroup scope for this cluster's account and region");
    }
    if desired.unwrap() == 0 {
        Disposition::Finding { reason: "node group with desiredSize 0 in complete DescribeNodegroup scope; pod placement and billed hours unknown", age_days: None, savings: None }
    } else {
        Disposition::NoFinding
    }
}

fn decide_fargate_orphan(complete: bool, unreadable: bool, cluster_present: bool) -> Disposition {
    if !complete || unreadable {
        return Disposition::NotAssessed("complete DescribeFargateProfile and DescribeCluster scope for this cluster's account and region");
    }
    if cluster_present {
        Disposition::NoFinding
    } else {
        Disposition::Finding { reason: "Fargate profile with no matching cluster in complete DescribeCluster scope; workload and billed hours unknown", age_days: None, savings: None }
    }
}

fn decide_ecr_repo_empty(complete: bool, unreadable: bool, image_present: bool) -> Disposition {
    if !complete || unreadable {
        return Disposition::NotAssessed("complete DescribeRepositories and DescribeImages scope for this repository's account and region");
    }
    if image_present {
        Disposition::NoFinding
    } else {
        Disposition::Finding { reason: "repository with no images in complete DescribeImages scope; manifest and billed storage unknown", age_days: None, savings: None }
    }
}

fn decide_log_group_infinite(complete: bool, unreadable: bool, retention: Option<i64>, bytes: Option<i64>) -> Disposition {
    if !complete || unreadable || retention.is_none() || bytes.is_none() {
        return Disposition::NotAssessed("complete DescribeLogGroups scope for this log group's account and region");
    }
    if retention.unwrap() == -1 && bytes.unwrap() > 0 {
        Disposition::Finding { reason: "log group with retentionInDays -1 and storedBytes above 0 in complete DescribeLogGroups scope; audit and billed storage unknown", age_days: None, savings: None }
    } else {
        Disposition::NoFinding
    }
}

fn decide_alarm_orphan(complete: bool, unreadable: bool, actions_empty: bool) -> Disposition {
    if !complete || unreadable {
        return Disposition::NotAssessed("complete DescribeAlarms scope for this alarm's account and region");
    }
    if actions_empty {
        Disposition::Finding { reason: "alarm with empty AlarmActions in complete DescribeAlarms scope; target and billed hours unknown", age_days: None, savings: None }
    } else {
        Disposition::NoFinding
    }
}

pub fn eks_nodegroup_idle(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    let Some(f) = &inv.nodegroup else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    if !refs_complete(context, resource, EKS, "DescribeNodegroup") {
        return Disposition::NotAssessed("complete DescribeNodegroup scope for this cluster's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return decide_nodegroup_idle(false, false, None);
    };
    let root = record.root();
    let Some(cluster) = text_field(root, f.cluster_name) else {
        return decide_nodegroup_idle(true, true, None);
    };
    let Some(nodegroup) = text_field(root, f.nodegroup_name) else {
        return decide_nodegroup_idle(true, true, None);
    };
    let Some(ValueRef::Map(scaling)) = field(root, f.scaling_config) else {
        return decide_nodegroup_idle(true, true, None);
    };
    let desired = int_field(scaling, f.desired_size);
    let _ = (cluster, nodegroup);
    decide_nodegroup_idle(true, incomplete_scope(refs, &[(EKS, "DescribeNodegroup")]) || refs.nodegroup_unreadable, desired)
}

pub fn eks_fargate_profile_orphan(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    let Some(f) = &inv.fargate else {
        return Disposition::NotAssessed("reviewed EKS catalog schema");
    };
    if !refs_complete(context, resource, EKS, "DescribeFargateProfile") || !refs_complete(context, resource, EKS, "DescribeCluster") {
        return Disposition::NotAssessed("complete DescribeFargateProfile and DescribeCluster scope for this cluster's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return decide_fargate_orphan(false, false, false);
    };
    let Some(cluster) = text_field(record.root(), f.cluster_name) else {
        return decide_fargate_orphan(true, true, false);
    };
    let _ = text_field(record.root(), f.fargate_name);
    decide_fargate_orphan(true, incomplete_scope(refs, &[(EKS, "DescribeCluster")]) || refs.eks_cluster_unreadable, refs.eks_cluster_names.contains(cluster))
}

pub fn ecr_repository_empty(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed ECR catalog schema");
    };
    let Some(f) = &inv.ecr_repo else {
        return Disposition::NotAssessed("reviewed ECR catalog schema");
    };
    if !refs_complete(context, resource, ECR, "DescribeRepositories") || !refs_complete(context, resource, ECR, "DescribeImages") {
        return Disposition::NotAssessed("complete DescribeRepositories and DescribeImages scope for this repository's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return decide_ecr_repo_empty(false, false, false);
    };
    let Some(name) = text_field(record.root(), f.repository_name) else {
        return decide_ecr_repo_empty(true, true, false);
    };
    decide_ecr_repo_empty(true, incomplete_scope(refs, &[(ECR, "DescribeImages")]) || refs.ecr_image_unreadable, refs.ecr_image_repo_names.contains(name))
}

pub fn log_group_infinite_retention(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    let Some(f) = &inv.log_group else {
        return Disposition::NotAssessed("reviewed CloudWatch Logs catalog schema");
    };
    if !refs_complete(context, resource, LOGS, "DescribeLogGroups") {
        return Disposition::NotAssessed("complete DescribeLogGroups scope for this log group's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return decide_log_group_infinite(false, false, None, None);
    };
    let Some(name) = text_field(record.root(), f.log_group_name) else {
        return decide_log_group_infinite(true, true, None, None);
    };
    let _ = name;
    decide_log_group_infinite(true, incomplete_scope(refs, &[(LOGS, "DescribeLogGroups")]) || refs.log_group_unreadable, int_field(record.root(), f.retention_in_days), int_field(record.root(), f.stored_bytes))
}

pub fn cloudwatch_alarm_orphan(context: &Context<'_>, resource: &ResourceKey, record: &Record) -> Disposition {
    let Some(inv) = &context.containers else {
        return Disposition::NotAssessed("reviewed CloudWatch catalog schema");
    };
    let Some(f) = &inv.alarm else {
        return Disposition::NotAssessed("reviewed CloudWatch catalog schema");
    };
    if !refs_complete(context, resource, CLOUDWATCH, "DescribeAlarms") {
        return Disposition::NotAssessed("complete DescribeAlarms scope for this alarm's account and region");
    }
    let Some(refs) = inv.scoped.get(&scope(resource)) else {
        return decide_alarm_orphan(false, false, true);
    };
    let Some(name) = text_field(record.root(), f.alarm_name) else {
        return decide_alarm_orphan(true, true, true);
    };
    let Some(ValueRef::List(actions)) = field(record.root(), f.alarm_actions) else {
        return decide_alarm_orphan(true, true, true);
    };
    let Ok(mut entries) = actions.try_iter() else {
        return decide_alarm_orphan(true, true, true);
    };
    let _ = name;
    decide_alarm_orphan(true, incomplete_scope(refs, &[(CLOUDWATCH, "DescribeAlarms")]) || refs.alarm_unreadable, entries.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodegroup_idle_finding_when_desired_zero() {
        assert!(matches!(decide_nodegroup_idle(true, false, Some(0)), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn nodegroup_idle_no_finding_when_desired_positive() {
        assert_eq!(decide_nodegroup_idle(true, false, Some(3)), Disposition::NoFinding);
    }

    #[test]
    fn nodegroup_idle_not_assessed_when_missing_scope() {
        assert!(matches!(decide_nodegroup_idle(false, false, Some(0)), Disposition::NotAssessed(_)));
    }

    #[test]
    fn nodegroup_idle_not_assessed_when_unreadable() {
        assert!(matches!(decide_nodegroup_idle(true, true, Some(0)), Disposition::NotAssessed(_)));
        assert!(matches!(decide_nodegroup_idle(true, false, None), Disposition::NotAssessed(_)));
    }

    #[test]
    fn fargate_orphan_finding_when_cluster_missing() {
        assert!(matches!(decide_fargate_orphan(true, false, false), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn fargate_orphan_no_finding_when_cluster_present() {
        assert_eq!(decide_fargate_orphan(true, false, true), Disposition::NoFinding);
    }

    #[test]
    fn fargate_orphan_not_assessed_when_missing_scope() {
        assert!(matches!(decide_fargate_orphan(false, false, false), Disposition::NotAssessed(_)));
    }

    #[test]
    fn fargate_orphan_not_assessed_when_unreadable() {
        assert!(matches!(decide_fargate_orphan(true, true, false), Disposition::NotAssessed(_)));
    }

    #[test]
    fn ecr_repo_empty_finding_when_no_images() {
        assert!(matches!(decide_ecr_repo_empty(true, false, false), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn ecr_repo_empty_no_finding_when_image_present() {
        assert_eq!(decide_ecr_repo_empty(true, false, true), Disposition::NoFinding);
    }

    #[test]
    fn ecr_repo_empty_not_assessed_when_missing_scope() {
        assert!(matches!(decide_ecr_repo_empty(false, false, false), Disposition::NotAssessed(_)));
    }

    #[test]
    fn ecr_repo_empty_not_assessed_when_unreadable() {
        assert!(matches!(decide_ecr_repo_empty(true, true, false), Disposition::NotAssessed(_)));
    }

    #[test]
    fn log_group_infinite_finding_when_retention_minus_one_and_bytes() {
        assert!(matches!(decide_log_group_infinite(true, false, Some(-1), Some(100)), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn log_group_infinite_no_finding_when_retention_finite() {
        assert_eq!(decide_log_group_infinite(true, false, Some(30), Some(100)), Disposition::NoFinding);
    }

    #[test]
    fn log_group_infinite_not_assessed_when_missing_scope() {
        assert!(matches!(decide_log_group_infinite(false, false, Some(-1), Some(100)), Disposition::NotAssessed(_)));
    }

    #[test]
    fn log_group_infinite_not_assessed_when_unreadable() {
        assert!(matches!(decide_log_group_infinite(true, true, Some(-1), Some(100)), Disposition::NotAssessed(_)));
        assert!(matches!(decide_log_group_infinite(true, false, None, Some(100)), Disposition::NotAssessed(_)));
    }

    #[test]
    fn alarm_orphan_finding_when_actions_empty() {
        assert!(matches!(decide_alarm_orphan(true, false, true), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn alarm_orphan_no_finding_when_actions_present() {
        assert_eq!(decide_alarm_orphan(true, false, false), Disposition::NoFinding);
    }

    #[test]
    fn alarm_orphan_not_assessed_when_missing_scope() {
        assert!(matches!(decide_alarm_orphan(false, false, true), Disposition::NotAssessed(_)));
    }

    #[test]
    fn alarm_orphan_not_assessed_when_unreadable() {
        assert!(matches!(decide_alarm_orphan(true, true, true), Disposition::NotAssessed(_)));
    }
}
