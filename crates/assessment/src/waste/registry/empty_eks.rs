use super::{Context, Disposition, kinds, snapshots::field};
use inventory_core::{
    catalog::{
        Target,
        runtime::{RuntimeCatalog},
    },
    inventory::ResourceKey,
    record::{FieldId, MapRef, Record, ValueRef},
};
use std::collections::BTreeSet;

const NODEGROUP_KIND: &str = "AWS::EKS::Nodegroup";
const FARGATE_KIND: &str = "AWS::EKS::FargateProfile";

pub(super) struct Inventory<'a> {
    cluster_name: FieldId,
    nodegroup_cluster: FieldId,
    fargate_cluster: FieldId,
    compute: BTreeSet<(&'a str, &'a str)>,
    complete: BTreeSet<(&'a str, &'a str)>,
}

impl<'a> Inventory<'a> {
    fn load(catalog: &'a RuntimeCatalog<'_>) -> Option<Self> {
        let cluster = catalog.lookup("eks", "DescribeCluster")?;
        let cluster_item = snapshots::item_shape(cluster, cluster.resource_emissions().primary())?;
        let cluster_name = snapshots::member(&cluster.service(), cluster_item, "name")?.id;
        let nodegroup = catalog.lookup("eks", "DescribeNodegroup")?;
        let nodegroup_item = snapshots::item_shape(
            nodegroup,
            nodegroup.resource_emissions().primary(),
        )?;
        let nodegroup_cluster = snapshots::member(&nodegroup.service(), nodegroup_item, "clusterName")?.id;
        let fargate = catalog.lookup("eks", "DescribeFargateProfile")?;
        let fargate_item = snapshots::item_shape(fargate, fargate.resource_emissions().primary())?;
        let fargate_cluster = snapshots::member(&fargate.service(), fargate_item, "clusterName")?.id;
        Some(Self {
            cluster_name,
            nodegroup_cluster,
            fargate_cluster,
            compute: BTreeSet::new(),
            complete: BTreeSet::new(),
        })
    }

    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'_>,
        records: &'a [(ResourceKey, Record)],
        complete: impl Fn(&ResourceKey, &str) -> bool,
    ) -> Option<Self> {
        let mut inventory = Self::load(catalog)?;
        for (resource, record) in records {
            let root = record.root();
            match resource.kind.as_str() {
                kinds::EKS_CLUSTER => {
                    let name = match field(root, inventory.cluster_name) {
                        Some(ValueRef::Text(name)) => name,
                        _ => continue,
                    };
                    if complete(resource, "DescribeCluster")
                        && complete(resource, "ListNodegroups")
                        && complete(resource, "ListFargateProfiles")
                        && complete(resource, "ListClusters")
                    {
                        inventory.complete.insert((resource.account.as_str(), resource.region.as_str()));
                    }
                    let _ = name;
                }
                NODEGROUP_KIND => {
                    if let Some(ValueRef::Text(name)) = field(root, inventory.nodegroup_cluster) {
                        inventory.compute.insert((resource.account.as_str(), name));
                    }
                }
                FARGATE_KIND => {
                    if let Some(ValueRef::Text(name)) = field(root, inventory.fargate_cluster) {
                        inventory.compute.insert((resource.account.as_str(), name));
                    }
                }
                _ => (),
            }
        }
        Some(inventory)
    }

    fn cluster_name<'r>(&self, root: MapRef<'r>) -> Option<&'r str> {
        match field(root, self.cluster_name) {
            Some(ValueRef::Text(name)) => Some(name),
            _ => None,
        }
    }
}

fn decide(complete: bool, compute_present: bool) -> Disposition {
    if !complete {
        return Disposition::NotAssessed(
            "complete same-account and same-region DescribeCluster, ListNodegroups and ListFargateProfiles evidence",
        );
    }
    if compute_present {
        return Disposition::NoFinding;
    }
    Disposition::Finding {
        reason: "Empty EKS cluster with complete nodegroup and Fargate profile inventory; review cluster-hours with the owner",
        age_days: None,
        savings: None,
    }
}

pub(super) fn empty_cluster(
    context: &Context<'_>,
    resource: &ResourceKey,
    record: &Record,
) -> Disposition {
    let Some(inventory) = &context.empty_eks else {
        return Disposition::NotAssessed("reviewed EKS cluster, nodegroup and Fargate profile field mappings");
    };
    let root = record.root();
    let Some(name) = inventory.cluster_name(root) else {
        return Disposition::NotAssessed("cluster name matching the inventory resource ID");
    };
    let complete = inventory.complete.contains(&(resource.account.as_str(), resource.region.as_str()));
    decide(
        complete,
        inventory.compute.contains(&(resource.account.as_str(), name)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finding_when_complete_and_no_compute() {
        assert!(matches!(decide(true, false), Disposition::Finding { savings: None, .. }));
    }

    #[test]
    fn no_finding_when_compute_present() {
        assert_eq!(decide(true, true), Disposition::NoFinding);
    }

    #[test]
    fn not_assessed_when_evidence_missing() {
        assert!(matches!(decide(false, false), Disposition::NotAssessed(_)));
        assert!(matches!(decide(false, true), Disposition::NotAssessed(_)));
    }
}
