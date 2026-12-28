use super::{PortableDeployment, projection::row_from_row};
use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Counts, Edge, Estate, Filter, Row};
use cmdb_ui::portable::DeployedParts;
use cmdb_view::DatabaseSnapshot;
use inventory_assessment::evidence::estate::{
    EstateClassifier, EstateDisposition, MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS,
};
use inventory_core::catalog::Catalog;
use inventory_core::inventory::ResourceKey;
use inventory_core::record::MAX_RECORD_BYTES;
use inventory_deployment::{ClassifyError, Deployment, Evidence, Stored};
use inventory_read::model::{GraphNode, MAX_PAGE_LIMIT, resource_key};
use inventory_read::pg::{RecordRef, RecordVisitError, SnapshotGeneration};
use std::collections::{BTreeSet, HashMap, HashSet};

pub type DeploymentRule =
    fn(Stored<'_>, Catalog<'_>, &Evidence) -> Result<Deployment, ClassifyError>;

const RECORD_BATCH: usize = 500;
const MAX_ESTATE_EDGES: usize = 20_000;
const CONTAINED_IN: &str = "IN";
const CONTAINMENT_PROVENANCE: &str = "listed-within";

pub(super) const NO_CATALOG: &str =
    "Can't tell which resources are deployed · This database has no AWS service catalog.";
pub(super) const UNREADABLE_CATALOG: &str =
    "Can't tell which resources are deployed · This database's AWS service catalog can't be read.";

#[derive(Default)]
pub(super) struct Deployed {
    pub(super) class: crate::data::RecordClass,
    generation: Option<SnapshotGeneration>,
    counts: Counts,
    keys: Vec<ResourceKey>,
    excluded: u64,
    unclassified: u64,
    unreadable: u64,
    records: std::sync::Arc<Vec<inventory_assessment::evidence::estate::EstateRecord>>,
    unavailable: Option<&'static str>,
    rows: std::sync::Arc<Vec<Row>>,
}

impl Deployed {
    pub(super) fn from_portable(portable: PortableDeployment) -> Self {
        let DeployedParts {
            keys,
            rows,
            counts,
            records,
        } = portable.into_deployed_parts();
        let mut pass = Self {
            generation: None,
            keys,
            excluded: counts.excluded,
            unclassified: counts.unclassified,
            unreadable: counts.unreadable,
            records,
            ..Self::default()
        };
        pass.replace_shared_rows(rows);
        pass
    }

    pub(super) fn is_stale(&self, generation: &Option<SnapshotGeneration>) -> bool {
        generation.is_none() || &self.generation != generation
    }

    pub(super) fn invalidate_generation(&mut self) {
        self.generation = None;
    }

    pub(super) fn counts(&self) -> Counts {
        self.counts.clone()
    }

    fn compute_counts(&self) -> Counts {
        let mut accounts = BTreeSet::new();
        let mut regions = BTreeSet::new();
        let mut services = BTreeSet::new();
        for row in self.rows.iter() {
            accounts.insert(row.account.as_str());
            regions.insert(row.region.as_str());
            services.insert(row.kind.split("::").nth(1).unwrap_or_default());
        }
        Counts {
            accounts: count(accounts.len()),
            regions: count(regions.len()),
            services: count(services.len()),
            resources: count(self.rows.len()),
        }
    }

    pub(super) async fn classify(
        snapshot: &mut DatabaseSnapshot,
        rule: DeploymentRule,
        generation: Option<SnapshotGeneration>,
    ) -> Result<Self, String> {
        let unavailable = |reason| Self {
            generation: generation.clone(),
            unavailable: Some(reason),
            ..Self::default()
        };
        let bytes = match snapshot.reviewed_catalog().await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(unavailable(NO_CATALOG)),
            Err(error) => return Err(error.to_string()),
        };
        let Ok(catalog) = Catalog::borrow(&bytes) else {
            return Ok(unavailable(UNREADABLE_CATALOG));
        };
        let confirmed = super::customer::confirmed()?;
        let mut policies = HashSet::new();
        let mut classifier = EstateClassifier::with_rule(rule);
        snapshot
            .visit_records_bounded(
                RECORD_BATCH,
                MAX_ESTATE_ROWS,
                MAX_ESTATE_INPUT_BYTES,
                MAX_RECORD_BYTES,
                |record| {
                    if record.kind == "AWS::IAM::ManagedPolicy" {
                        policies.insert(
                            [record.account, record.region, record.kind, record.id]
                                .map(str::to_owned),
                        );
                    }
                    classifier
                        .observe(stored(&record), catalog)
                        .map_err(|error| error.to_string())
                },
            )
            .await
            .map_err(record_visit_error)?;
        let assigned = super::extra_edges::attached_sso_roles(&policies)?;
        let mut pass = Self {
            generation,
            ..Self::default()
        };
        snapshot
            .visit_records_bounded(
                RECORD_BATCH,
                MAX_ESTATE_ROWS,
                MAX_ESTATE_INPUT_BYTES,
                MAX_RECORD_BYTES,
                |record| {
                    classifier
                        .verify_classification_input(stored(&record))
                        .map_err(|error| error.to_string())
                },
            )
            .await
            .map_err(record_visit_error)?;
        classifier
            .finish_input_verification()
            .map_err(|error| error.to_string())?;
        snapshot
            .visit_records_bounded(
                RECORD_BATCH,
                MAX_ESTATE_ROWS,
                MAX_ESTATE_INPUT_BYTES,
                MAX_RECORD_BYTES,
                |record| {
                    let parts = [record.account, record.region, record.kind, record.id];
                    let mut classified = classifier
                        .classify(stored(&record), catalog)
                        .map_err(|error| error.to_string())?;
                    if classified.disposition == EstateDisposition::Unknown
                        && record.kind == "AWS::KMS::Key"
                        && confirmed.contains(&parts.map(str::to_owned))
                    {
                        classified.disposition = EstateDisposition::Deployed;
                    }
                    if classified.disposition == EstateDisposition::Excluded
                        && record.kind == "AWS::IAM::Role"
                        && assigned.contains(&parts.map(str::to_owned))
                    {
                        classified.disposition = EstateDisposition::Deployed;
                    }
                    pass.record_classification(classified, parts)
                },
            )
            .await
            .map_err(record_visit_error)?;
        classifier
            .finish_classification()
            .map_err(|error| error.to_string())?;
        Ok(pass)
    }

    fn record_classification(
        &mut self,
        classified: inventory_assessment::evidence::estate::EstateRecord,
        parts: [&str; 4],
    ) -> Result<(), String> {
        match classified.disposition {
            EstateDisposition::Deployed => {
                self.keys
                    .push(resource_key(parts).map_err(|error| error.to_string())?);
            }
            EstateDisposition::Excluded => self.excluded = self.excluded.saturating_add(1),
            EstateDisposition::Unknown => self.unclassified = self.unclassified.saturating_add(1),
            EstateDisposition::Unreadable => self.unreadable = self.unreadable.saturating_add(1),
        }
        std::sync::Arc::make_mut(&mut self.records).push(classified);
        Ok(())
    }

    pub(super) async fn select_class(
        &mut self,
        snapshot: &mut DatabaseSnapshot,
        class: crate::data::RecordClass,
    ) -> Result<(), String> {
        if class == crate::data::RecordClass::Deployed {
            return Ok(());
        }
        self.keys = self
            .records
            .iter()
            .filter(|r| class.includes(r.disposition, &r.id))
            .map(|r| {
                resource_key([&r.account, &r.region, &r.kind, &r.id]).map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.replace_rows(self.read_rows(snapshot).await?);
        self.class = class;
        Ok(())
    }

    pub(super) async fn read_rows(
        &self,
        snapshot: &mut DatabaseSnapshot,
    ) -> Result<Vec<Row>, String> {
        let mut rows = Vec::with_capacity(self.keys.len());
        for keys in self.keys.chunks(MAX_PAGE_LIMIT) {
            let stored = snapshot
                .rows_for_keys(keys)
                .await
                .map_err(|error| error.to_string())?;
            if stored.len() != keys.len() {
                return Err("A resource is missing from the inventory snapshot".to_owned());
            }
            for row in stored {
                rows.push(row_from_row(row)?);
            }
        }
        let compare = |left: &Row, right: &Row| {
            (&left.account, &left.region, &left.kind, &left.id).cmp(&(
                &right.account,
                &right.region,
                &right.kind,
                &right.id,
            ))
        };
        if !rows.is_sorted_by(|a, b| !compare(a, b).is_gt()) {
            rows.sort_unstable_by(compare);
        }
        super::supplement::apply(&mut rows)?;
        Ok(rows)
    }

    pub(super) fn shared_rows(&self) -> std::sync::Arc<Vec<Row>> {
        std::sync::Arc::clone(&self.rows)
    }

    pub(super) fn replace_rows(&mut self, rows: Vec<Row>) {
        self.replace_shared_rows(std::sync::Arc::new(rows));
    }

    fn replace_shared_rows(&mut self, rows: std::sync::Arc<Vec<Row>>) {
        self.rows = rows;
        self.counts = self.compute_counts();
    }

    pub(super) async fn estate(&self, snapshot: &mut DatabaseSnapshot) -> (Estate, Option<String>) {
        if let Some(reason) = self.unavailable {
            return (Estate::default(), Some(reason.to_owned()));
        }
        let mut estate = Estate {
            nodes: std::sync::Arc::clone(&self.rows),
            edges: Vec::new(),
            excluded: self.excluded,
            unclassified: self.unclassified,
            unreadable: self.unreadable,
            records: std::sync::Arc::clone(&self.records),
            edges_truncated: false,
        };
        let error = self
            .collect_edges(snapshot, &mut estate)
            .await
            .and_then(|()| super::extra_edges::apply(&mut estate))
            .err();
        (estate, error)
    }

    async fn collect_edges(
        &self,
        snapshot: &mut DatabaseSnapshot,
        estate: &mut Estate,
    ) -> Result<(), String> {
        let mut connections = Connections::new(&estate.nodes, &mut estate.edges);
        snapshot
            .visit_edges(MAX_PAGE_LIMIT, |edge| {
                connections.record(&edge.from, &edge.to, &edge.relation, &edge.provenance)
            })
            .await
            .map_err(connection_read_error)?;
        if connections.error.is_none() && !connections.truncated {
            snapshot
                .visit_parent_links(MAX_PAGE_LIMIT, |link| {
                    connections.record(
                        &link.child,
                        &link.parent,
                        CONTAINED_IN,
                        CONTAINMENT_PROVENANCE,
                    )
                })
                .await
                .map_err(connection_read_error)?;
        }
        estate.edges_truncated = connections.truncated;
        connections.error.map_or(Ok(()), Err)
    }

    #[cfg(test)]
    pub(super) fn matching<'a>(&'a self, filter: &'a Filter) -> impl Iterator<Item = &'a Row> {
        let mut text = String::new();
        let mut query = filter.query.clone();
        query.make_ascii_lowercase();
        self.rows
            .iter()
            .filter(move |row| matches(row, filter, &query, &mut text))
    }

    pub(super) fn matching_indexed<'a>(
        &'a self,
        filter: &'a Filter,
        start: usize,
    ) -> impl Iterator<Item = (usize, &'a Row)> {
        let mut text = String::new();
        let mut query = filter.query.clone();
        query.make_ascii_lowercase();
        self.rows
            .iter()
            .enumerate()
            .skip(start)
            .filter(move |(_, row)| matches(row, filter, &query, &mut text))
    }
}

struct Connections<'a> {
    drawn: HashMap<(&'a str, &'a str, &'a str, &'a str), usize>,
    row_keys: Vec<&'a str>,
    seen: HashSet<(usize, usize)>,
    edges: &'a mut Vec<Edge>,
    truncated: bool,
    error: Option<String>,
}

impl<'a> Connections<'a> {
    fn new(rows: &'a [Row], edges: &'a mut Vec<Edge>) -> Self {
        Self {
            drawn: rows
                .iter()
                .take(MAX_ESTATE_NODES)
                .enumerate()
                .map(|(index, row)| {
                    (
                        (
                            row.account.as_str(),
                            row.region.as_str(),
                            row.kind.as_str(),
                            row.id.as_str(),
                        ),
                        index,
                    )
                })
                .collect(),
            row_keys: rows
                .iter()
                .take(MAX_ESTATE_NODES)
                .map(|row| row.key.as_str())
                .collect(),
            seen: HashSet::new(),
            edges,
            truncated: false,
            error: None,
        }
    }

    fn record(&mut self, from: &GraphNode, to: &GraphNode, label: &str, provenance: &str) -> bool {
        if let Err(error) = from.resource_key().map_err(|error| error.to_string()) {
            self.error = Some(error);
            return false;
        }
        if let Err(error) = to.resource_key().map_err(|error| error.to_string()) {
            self.error = Some(error);
            return false;
        }
        let from_identity = (
            from.account.as_str(),
            from.region.as_str(),
            from.kind.as_str(),
            from.id.as_str(),
        );
        let to_identity = (
            to.account.as_str(),
            to.region.as_str(),
            to.kind.as_str(),
            to.id.as_str(),
        );
        let (Some(&a), Some(&b)) = (self.drawn.get(&from_identity), self.drawn.get(&to_identity))
        else {
            return true;
        };
        if a == b || !self.seen.insert((a.min(b), a.max(b))) {
            return true;
        }
        if self.edges.len() >= MAX_ESTATE_EDGES {
            self.truncated = true;
            return false;
        }
        let (Some(&from), Some(&to)) = (self.row_keys.get(a), self.row_keys.get(b)) else {
            self.error = Some("Missing visible resource key".to_owned());
            return false;
        };
        self.edges.push(Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: label.to_owned(),
            provenance: provenance.to_owned(),
        });
        true
    }
}

fn connection_read_error(error: cmdb_view::ViewError) -> String {
    format!("Couldn't read connections · {error}")
}

fn stored<'a>(record: &RecordRef<'a>) -> Stored<'a> {
    Stored {
        account: record.account,
        region: record.region,
        kind: record.kind,
        id: record.id,
        record: record.record,
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn record_visit_error(error: RecordVisitError<String>) -> String {
    match error {
        RecordVisitError::Store(error) => error.to_string(),
        RecordVisitError::Limit(error) => error.to_string(),
        RecordVisitError::Callback(error) => error,
    }
}

fn matches(row: &Row, filter: &Filter, query: &str, text: &mut String) -> bool {
    filter
        .account
        .as_ref()
        .is_none_or(|account| *account == row.account)
        && filter
            .region
            .as_ref()
            .is_none_or(|region| *region == row.region)
        && filter.kind.as_ref().is_none_or(|kind| *kind == row.kind)
        && (query.is_empty()
            || if let Some(id) = filter.query.strip_prefix("id=") {
                row.id == id
            } else if let Some(search) = filter.query.strip_prefix("tag:") {
                let needle = search.trim().to_lowercase();
                row.tags.iter().any(|t| {
                    format!("{}={}", t.key, t.value)
                        .to_lowercase()
                        .contains(&needle)
                })
            } else {
                text.clear();
                for (index, field) in [&row.name, &row.id, &row.kind].into_iter().enumerate() {
                    if index > 0 {
                        text.push(' ');
                    }
                    text.push_str(field);
                }
                text.make_ascii_lowercase();
                text.contains(query)
            })
        && filter.tag.as_ref().is_none_or(|tag| {
            row.tags.iter().any(|stored| {
                stored.key == tag.key
                    && tag
                        .value
                        .as_ref()
                        .is_none_or(|value| *value == stored.value)
            })
        })
}

#[cfg(test)]
#[path = "estate/tests.rs"]
mod tests;

#[test]
fn drill_ids_require_case_sensitive_equality() {
    let filter = Filter {
        query: "id=foo".into(),
        ..Default::default()
    };
    for (id, want) in [("foo", true), ("foo2", false), ("FOO", false)] {
        let row = Row {
            id: id.into(),
            ..Default::default()
        };
        assert_eq!(
            matches(&row, &filter, &filter.query, &mut String::new()),
            want
        );
    }
}
