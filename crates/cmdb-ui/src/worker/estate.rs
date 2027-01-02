use super::{PortableDeployment, projection::row_from_row};
use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Counts, Edge, Estate, Filter, Row};
use cmdb_ui::portable::DeployedParts;
use cmdb_view::DatabaseSnapshot;
use inventory_assessment::evidence::estate::{
    EstateClassifier, EstateDisposition, EstateReason, MAX_ESTATE_INPUT_BYTES, MAX_ESTATE_ROWS,
};
use inventory_core::catalog::Catalog;
use inventory_core::inventory::ResourceKey;
use inventory_core::record::MAX_RECORD_BYTES;
use inventory_deployment::{ClassifyError, Deployment, Evidence, Stored, ecs};
use inventory_read::model::{GraphEdge, GraphNode, MAX_PAGE_LIMIT, resource_key};
use inventory_read::pg::{RecordRef, RecordVisitBounds, RecordVisitError, SnapshotGeneration};
use inventory_relationships::tags::TagQuery;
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

struct ClassificationInput {
    identity: [Box<str>; 4],
    record: Box<[u8]>,
    inactive: bool,
}

impl ClassificationInput {
    fn capture(row: Stored<'_>) -> Self {
        Self {
            identity: [row.account, row.region, row.kind, row.id].map(Box::from),
            record: Box::from(row.record),
            inactive: false,
        }
    }

    fn stored(&self) -> Stored<'_> {
        let [account, region, kind, id] = &self.identity;
        Stored {
            account,
            region,
            kind,
            id,
            record: &self.record,
        }
    }
}

async fn apply_task_definition_evidence(
    snapshot: &mut DatabaseSnapshot,
    inputs: &mut [ClassificationInput],
    catalog: &Catalog<'_>,
) -> Result<(), String> {
    if !inputs
        .iter()
        .any(|input| input.stored().kind == ecs::TASK_DEFINITION)
    {
        return Ok(());
    }
    let live = inputs
        .iter()
        .filter_map(|input| ecs::live_definition(input.stored(), *catalog))
        .map(str::to_owned)
        .collect::<HashSet<_>>();
    let mut definitions = inputs.iter_mut().filter(|input| {
        let row = input.stored();
        row.kind == ecs::TASK_DEFINITION && !live.contains(row.id)
    });
    loop {
        let mut batch = definitions.by_ref().take(RECORD_BATCH).collect::<Vec<_>>();
        if batch.is_empty() {
            return Ok(());
        }
        apply_definition_batch(snapshot, &mut batch, catalog)
            .await
            .map_err(|error| error.to_string())?;
    }
}

async fn apply_definition_batch(
    snapshot: &mut DatabaseSnapshot,
    batch: &mut [&mut ClassificationInput],
    catalog: &Catalog<'_>,
) -> Result<(), DefinitionError> {
    let keys = batch
        .iter()
        .map(|input| resource_key(input.identity.each_ref().map(AsRef::as_ref)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| DefinitionError(error.to_string()))?;
    let candidates = snapshot
        .inactive_task_definitions(&keys)
        .await
        .map_err(|error| DefinitionError(error.to_string()))?;
    for candidate in candidates {
        if let Some(input) = batch.get_mut(candidate.index) {
            input.inactive = ecs::inactive_definition(
                input.stored(),
                *catalog,
                &candidate.request,
                &candidate.record,
            );
        }
    }
    Ok(())
}

struct DefinitionError(String);

impl std::fmt::Display for DefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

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
    observed_links: Vec<GraphEdge>,
    rows: std::sync::Arc<Vec<Row>>,
    tag_kinds: Option<Vec<String>>,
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

    pub(super) fn can_filter(&self, class: crate::data::RecordClass) -> bool {
        self.generation.is_some() && self.unavailable.is_none() && self.class == class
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
            services.insert(crate::dag::estate::model::service_of(&row.kind));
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
        supplemental: &super::extra_edges::Snapshot,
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
        let stored_kinds = snapshot
            .stored_kinds()
            .await
            .map_err(|error| error.to_string())?;
        let tag_kinds =
            super::tag_sources::unsourced_kinds(&bytes, stored_kinds.iter().map(String::as_str));
        let confirmed = super::customer::confirmed()?;
        let mut policies = HashSet::new();
        let mut classifier = EstateClassifier::with_rule(rule);
        let mut inputs = Vec::new();
        snapshot
            .visit_records_bounded(
                RECORD_BATCH,
                &RecordVisitBounds {
                    max_rows: MAX_ESTATE_ROWS,
                    max_bytes: MAX_ESTATE_INPUT_BYTES,
                    max_record_bytes: MAX_RECORD_BYTES,
                },
                |record| {
                    if record.kind == "AWS::IAM::ManagedPolicy" {
                        policies.insert(
                            [record.account, record.region, record.kind, record.id]
                                .map(str::to_owned),
                        );
                    }
                    let input = stored(&record);
                    classifier
                        .observe(input, catalog)
                        .map_err(|error| error.to_string())?;
                    inputs.try_reserve(1).map_err(|error| error.to_string())?;
                    inputs.push(ClassificationInput::capture(input));
                    Ok(())
                },
            )
            .await
            .map_err(record_visit_error)?;
        apply_task_definition_evidence(snapshot, &mut inputs, &catalog).await?;
        let assigned = supplemental.attached_sso_roles(&policies);
        let mut pass = Self {
            generation,
            tag_kinds,
            ..Self::default()
        };
        pass.classify_observed(classifier, catalog, inputs, &confirmed, &assigned)
            .await?;
        Ok(pass)
    }

    async fn classify_observed(
        &mut self,
        mut classifier: EstateClassifier,
        catalog: Catalog<'_>,
        inputs: Vec<ClassificationInput>,
        confirmed: &HashSet<[String; 4]>,
        assigned: &HashSet<[String; 4]>,
    ) -> Result<(), String> {
        for batch in inputs.chunks(RECORD_BATCH) {
            tokio::task::yield_now().await;
            for input in batch {
                classifier
                    .verify_classification_input(input.stored())
                    .map_err(|error| error.to_string())?;
            }
        }
        classifier
            .finish_input_verification()
            .map_err(|error| error.to_string())?;
        self.observed_links = inventory_assessment::evidence::estate::iam_edges(
            inputs.iter().map(ClassificationInput::stored),
            catalog,
        );
        for (index, input) in inputs.into_iter().enumerate() {
            if index.is_multiple_of(RECORD_BATCH) {
                tokio::task::yield_now().await;
            }
            let record = input.stored();
            let parts = [record.account, record.region, record.kind, record.id];
            let mut classified = classifier
                .classify(record, catalog)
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
                classified.reason = EstateReason::OwnerCreated;
                classified.exclusion = None;
            }
            if input.inactive && classified.disposition == EstateDisposition::Deployed {
                classified.disposition = EstateDisposition::Excluded;
                classified.reason = EstateReason::RuleExcluded;
                classified.exclusion = Some("recorded task definition revision is inactive");
            }
            self.record_classification(&classified, &parts)?;
            std::sync::Arc::make_mut(&mut self.records).push(classified);
        }
        classifier
            .finish_classification()
            .map_err(|error| error.to_string())
    }

    fn record_classification(
        &mut self,
        classified: &inventory_assessment::evidence::estate::EstateRecord,
        parts: &[&str; 4],
    ) -> Result<(), String> {
        match classified.disposition {
            EstateDisposition::Deployed => {
                self.keys
                    .push(resource_key(*parts).map_err(|error| error.to_string())?);
            }
            EstateDisposition::Excluded => self.excluded = self.excluded.saturating_add(1),
            EstateDisposition::Unknown => self.unclassified = self.unclassified.saturating_add(1),
            EstateDisposition::Unreadable => self.unreadable = self.unreadable.saturating_add(1),
        }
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
        super::supplement::apply(&mut rows).map_err(|error| error.to_string())?;
        Ok(rows)
    }

    pub(super) fn shared_rows(&self) -> std::sync::Arc<Vec<Row>> {
        std::sync::Arc::clone(&self.rows)
    }

    pub(super) fn set_tag_kinds(&mut self, kinds: Option<Vec<String>>) {
        self.tag_kinds = kinds;
    }

    pub(super) fn replace_rows(&mut self, rows: Vec<Row>) {
        self.replace_shared_rows(std::sync::Arc::new(rows));
    }

    fn replace_shared_rows(&mut self, rows: std::sync::Arc<Vec<Row>>) {
        self.rows = rows;
        self.counts = self.compute_counts();
    }

    pub(super) async fn estate(
        &self,
        snapshot: &mut DatabaseSnapshot,
        supplemental: super::extra_edges::Snapshot,
    ) -> (Estate, Option<String>) {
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
            unresolved_references: 0,
            unsourced_tag_kinds: self.tag_kinds.clone(),
        };
        let error = self
            .collect_edges(snapshot, &mut estate)
            .await
            .map(|()| supplemental.apply(&mut estate))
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
        for edge in &self.observed_links {
            if connections.error.is_some() || connections.truncated {
                break;
            }
            if edge.relation != "SCOPES"
                && !connections.record(&edge.from, &edge.to, &edge.relation, &edge.provenance)
            {
                break;
            }
        }
        if connections.error.is_none() && !connections.truncated {
            snapshot
                .visit_parent_links(MAX_PAGE_LIMIT, |link| {
                    connections.record(
                        &link.child,
                        &link.parent,
                        parent_relation(&link.child.kind, &link.parent.kind),
                        CONTAINMENT_PROVENANCE,
                    )
                })
                .await
                .map_err(connection_read_error)?;
        }
        let truncated = connections.truncated;
        connections.error.map_or(Ok(()), Err)?;
        estate.edges_truncated = truncated;
        estate.unresolved_references = snapshot
            .unresolved_reference_count()
            .await
            .map_err(connection_read_error)?;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn matching<'a>(&'a self, filter: &'a Filter) -> impl Iterator<Item = &'a Row> {
        let mut text = String::new();
        let query = Search::parse(&filter.query);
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
        let query = Search::parse(&filter.query);
        self.rows
            .iter()
            .enumerate()
            .skip(start)
            .filter(move |(_, row)| matches(row, filter, &query, &mut text))
    }
}

fn parent_relation(child: &str, parent: &str) -> &'static str {
    match (child, parent) {
        ("AWS::IAM::InstanceProfile", "AWS::IAM::Role") => "HAS_ROLE",
        ("AWS::IAM::RolePolicy", "AWS::IAM::Role") => "POLICY_OF",
        _ => CONTAINED_IN,
    }
}

struct Connections<'a> {
    drawn: HashMap<(&'a str, &'a str, &'a str, &'a str), usize>,
    row_keys: Vec<&'a str>,
    relations: HashMap<Box<str>, usize>,
    seen: HashSet<(usize, usize, usize)>,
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
            relations: HashMap::new(),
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
        if a == b {
            return true;
        }
        let relation = self.relation_id(label);
        if !self.seen.insert((a, b, relation)) {
            return true;
        }
        if self.edges.len() >= MAX_ESTATE_EDGES {
            self.truncated = true;
            return false;
        }
        let (Some(&present_from), Some(&present_to)) = (self.row_keys.get(a), self.row_keys.get(b))
        else {
            self.error = Some("Missing visible resource key".to_owned());
            return false;
        };
        self.edges.push(Edge {
            from: present_from.to_owned(),
            to: present_to.to_owned(),
            label: label.to_owned(),
            provenance: provenance.to_owned(),
        });
        true
    }

    fn relation_id(&mut self, label: &str) -> usize {
        if let Some(id) = self.relations.get(label) {
            return *id;
        }
        let id = self.relations.len();
        self.relations.insert(label.into(), id);
        id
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

pub(super) fn record_visit_error(error: RecordVisitError<String>) -> String {
    match error {
        RecordVisitError::Store(store_error) => store_error.to_string(),
        RecordVisitError::Limit(limit_error) => limit_error.to_string(),
        RecordVisitError::Callback(callback_error) => callback_error,
    }
}

enum Search<'a> {
    All,
    ExactId(&'a str),
    Tag(TagQuery),
    Text(String),
}

impl<'a> Search<'a> {
    fn parse(query: &'a str) -> Self {
        if query.is_empty() {
            return Self::All;
        }
        if let Some(id) = query.strip_prefix("id=") {
            return Self::ExactId(id);
        }
        if let Some(search) = query.strip_prefix("tag:") {
            return Self::Tag(TagQuery::new(search));
        }
        Self::Text(query.to_ascii_lowercase())
    }

    fn includes(&self, row: &Row, text: &mut String) -> bool {
        match self {
            Self::All => true,
            Self::ExactId(id) => row.id == *id,
            Self::Tag(query) => query.includes(row),
            Self::Text(query) => {
                text.clear();
                text.push_str(&row.name);
                text.push(' ');
                text.push_str(&row.id);
                text.push(' ');
                text.push_str(&row.kind);
                text.make_ascii_lowercase();
                text.contains(query)
            }
        }
    }
}

fn matches(row: &Row, filter: &Filter, query: &Search<'_>, text: &mut String) -> bool {
    filter
        .account
        .as_ref()
        .is_none_or(|account| *account == row.account)
        && filter
            .region
            .as_ref()
            .is_none_or(|region| *region == row.region)
        && filter.kind.as_ref().is_none_or(|kind| *kind == row.kind)
        && query.includes(row, text)
        && filter.tags().all(|tag| {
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
            matches(
                &row,
                &filter,
                &Search::parse(&filter.query),
                &mut String::new()
            ),
            want
        );
    }
}
