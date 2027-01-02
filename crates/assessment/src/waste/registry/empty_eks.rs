use super::{
    Context, Disposition, kinds,
    snapshots::{field, item_shape, member},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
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
    compute: BTreeSet<(&'a str, &'a str, &'a str)>,
}

impl<'a> Inventory<'a> {
    fn load(catalog: &'a RuntimeCatalog<'_>) -> Option<Self> {
        let cluster = catalog.lookup("eks", "DescribeCluster")?;
        let cluster_item = item_shape(cluster, cluster.resource_emissions().primary())?;
        let cluster_name = member(&cluster.service(), cluster_item, "name")?.id;
        let nodegroup = catalog.lookup("eks", "DescribeNodegroup")?;
        let nodegroup_item = item_shape(nodegroup, nodegroup.resource_emissions().primary())?;
        let nodegroup_cluster = member(&nodegroup.service(), nodegroup_item, "clusterName")?.id;
        let fargate = catalog.lookup("eks", "DescribeFargateProfile")?;
        let fargate_item = item_shape(fargate, fargate.resource_emissions().primary())?;
        let fargate_cluster = member(&fargate.service(), fargate_item, "clusterName")?.id;
        Some(Self {
            cluster_name,
            nodegroup_cluster,
            fargate_cluster,
            compute: BTreeSet::new(),
        })
    }

    pub(super) fn build(
        catalog: &'a RuntimeCatalog<'_>,
        records: &'a [(ResourceKey, Record)],
    ) -> Option<Self> {
        let mut inventory = Self::load(catalog)?;
        for (resource, record) in records {
            let root = record.root();
            match resource.kind.as_str() {
                NODEGROUP_KIND => {
                    if let Some(ValueRef::Text(name)) = field(root, inventory.nodegroup_cluster) {
                        inventory.compute.insert((
                            resource.account.as_str(),
                            resource.region.as_str(),
                            name,
                        ));
                    }
                }
                FARGATE_KIND => {
                    if let Some(ValueRef::Text(name)) = field(root, inventory.fargate_cluster) {
                        inventory.compute.insert((
                            resource.account.as_str(),
                            resource.region.as_str(),
                            name,
                        ));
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
        return Disposition::NotAssessed(
            "reviewed EKS cluster, nodegroup and Fargate profile field mappings",
        );
    };
    let root = record.root();
    let Some(name) = inventory.cluster_name(root) else {
        return Disposition::NotAssessed("cluster name matching the inventory resource ID");
    };
    let complete = [
        "ListClusters",
        "DescribeCluster",
        "ListNodegroups",
        "ListFargateProfiles",
    ]
    .iter()
    .all(|operation| context.scope_complete(resource, "eks", operation));
    decide(
        complete,
        inventory
            .compute
            .contains(&(resource.account.as_str(), resource.region.as_str(), name)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::{
        inventory::{AccountId, Kind, Region, ResourceId},
        record::{Key, Value},
    };
    use std::collections::BTreeMap;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn stored(
        kind: &str,
        region: &str,
        field: FieldId,
        cluster: &str,
    ) -> Result<(ResourceKey, Record), Box<dyn std::error::Error>> {
        Ok((
            ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse(region)?,
                kind: Kind::parse(kind)?,
                id: ResourceId::parse(cluster)?,
            },
            Record::encode(&Value::Map(BTreeMap::from([(
                Key::Field(field),
                Value::Text(cluster.into()),
            )])))?,
        ))
    }

    #[test]
    fn same_named_cluster_in_another_region_does_not_hide_an_empty_cluster() -> TestResult {
        let catalog =
            RuntimeCatalog::from_bytes(include_bytes!("../../../../../catalog/aws-api.catalog"))?;
        let fields = Inventory::load(&catalog).ok_or("eks fields")?;
        let records = [
            stored(kinds::EKS_CLUSTER, "us-east-1", fields.cluster_name, "prod")?,
            stored(kinds::EKS_CLUSTER, "us-west-2", fields.cluster_name, "prod")?,
            stored(
                NODEGROUP_KIND,
                "us-west-2",
                fields.nodegroup_cluster,
                "prod",
            )?,
        ];
        let context = Context::new(&catalog, &records, 0, |_, _, _| true);
        let [empty, used, _] = &records;
        assert!(matches!(
            empty_cluster(&context, &empty.0, &empty.1),
            Disposition::Finding { .. }
        ));
        assert_eq!(
            empty_cluster(&context, &used.0, &used.1),
            Disposition::NoFinding
        );
        let partial = Context::new(&catalog, &records, 0, |_, _, operation| {
            operation != "ListFargateProfiles"
        });
        assert!(matches!(
            empty_cluster(&partial, &empty.0, &empty.1),
            Disposition::NotAssessed(_)
        ));
        Ok(())
    }

    #[test]
    fn finding_when_complete_and_no_compute() {
        assert!(matches!(
            decide(true, false),
            Disposition::Finding { savings: None, .. }
        ));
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
