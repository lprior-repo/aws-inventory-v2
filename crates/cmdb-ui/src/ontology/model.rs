use crate::data::RecordClass;
use inventory_assessment::evidence::estate::{EstateDisposition, EstateRecord};
use std::collections::BTreeMap;
use std::time::Duration;

pub(crate) use inventory_relationships::schema::{
    KindNode, KindRelation, OntologyModel, SchemaFold, fold_ontology,
};

pub(crate) const MAX_EDGES_SCANNED: usize = 200_000;
pub(crate) const SCAN_BUDGET: Duration = Duration::from_secs(20);

pub(crate) type RelationSample =
    inventory_relationships::topology::RelationSample<inventory_read::model::GraphNode>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KindDetails {
    pub metadata: usize,
    pub unclassified: usize,
    pub unreadable: usize,
    pub hidden: usize,
}

impl KindDetails {
    pub fn inventory_class(self, resources: usize) -> Option<RecordClass> {
        if resources > 0 {
            Some(RecordClass::Deployed)
        } else if self.metadata > 0 {
            Some(RecordClass::Excluded)
        } else if self.unclassified > 0 {
            Some(RecordClass::Unknown)
        } else {
            None
        }
    }
}

pub(crate) type InventoryDetails = BTreeMap<String, KindDetails>;

// Seed the graph with deployed types. Other types enter through actual links;
// neither the number of edges nor the sample of endpoints is a record count.
fn is_hidden(class: RecordClass, r: &EstateRecord) -> bool {
    class == RecordClass::WithoutBenchmarks && !class.includes(r.disposition, &r.id)
}
pub(crate) fn inventory_by_kind(
    records: &[EstateRecord],
    class: RecordClass,
) -> (Vec<(String, usize)>, InventoryDetails) {
    let mut kinds = BTreeMap::<&str, (usize, KindDetails)>::new();
    for record in records {
        let hidden = is_hidden(class, record);
        let (resources, details) = kinds.entry(&record.kind).or_default();
        let count = match (record.disposition, hidden) {
            (EstateDisposition::Deployed, true) => &mut details.hidden,
            (EstateDisposition::Deployed, false) => resources,
            (EstateDisposition::Excluded, _) => &mut details.metadata,
            (EstateDisposition::Unknown, _) => &mut details.unclassified,
            (EstateDisposition::Unreadable, _) => &mut details.unreadable,
        };
        *count = count.saturating_add(1);
    }

    let mut deployed = Vec::new();
    let mut other = InventoryDetails::new();
    for (kind, (resources, details)) in kinds {
        if resources > 0 {
            deployed.push((kind.to_owned(), resources));
        }
        if details != KindDetails::default() {
            other.insert(kind.to_owned(), details);
        }
    }
    (deployed, other)
}
