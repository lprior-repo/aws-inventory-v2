//! The deployed estate: the stored records the shared deployment rule calls
//! deployed resources. The table, its counts and the estate map show only
//! these; AWS-provided catalog entries, settings and unrecognised records are
//! counted but never listed.

use super::projection::{graph_node_key, row_from_row};
use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Counts, Edge, Estate, Filter, Row};
use cmdb_view::DatabaseSnapshot;
use inventory_core::catalog::Catalog;
use inventory_core::inventory::ResourceKey;
use inventory_deployment::{ClassifyError, Deployment, Evidence, Stored};
use inventory_read::model::{GraphNode, MAX_PAGE_LIMIT, resource_key};
use inventory_read::pg::{RecordRef, Revision};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Account, Region, kind and id of one stored record.
type RecordId = [String; 4];

/// Decides whether one stored record is deployed, given the evidence other
/// records of the whole snapshot hold.
pub type DeploymentRule =
    fn(Stored<'_>, Catalog<'_>, &Evidence) -> Result<Deployment, ClassifyError>;

/// Records read per batch while classifying; bounds the bodies held at once.
const RECORD_BATCH: usize = 500;
/// Upper bound on distinct pairs drawn on the estate map.
const MAX_ESTATE_EDGES: usize = 20_000;
/// Label of a containment link: the child was listed within its parent.
const CONTAINED_IN: &str = "IN";
/// Provenance of containment links, which the sweep records as it lists children.
const CONTAINMENT_PROVENANCE: &str = "listed-within";

pub(super) const NO_CATALOG: &str =
    "Can't tell which resources are deployed · This database has no AWS service catalog.";
pub(super) const UNREADABLE_CATALOG: &str =
    "Can't tell which resources are deployed · This database's AWS service catalog can't be read.";

/// The result of the last classification pass.
#[derive(Default)]
pub(super) struct Deployed {
    /// Stored content the pass read; any other revision triggers a new pass.
    revision: Option<Revision>,
    keys: Vec<ResourceKey>,
    excluded: u64,
    unclassified: u64,
    /// Records whose body or evidence the rule could not read; never deployed.
    unreadable: u64,
    /// Set when the rule cannot run at all, so nothing is shown (fail closed).
    unavailable: Option<&'static str>,
    /// Deployed rows as of the last refresh, in table order.
    rows: Vec<Row>,
}

impl Deployed {
    /// Whether the stored content at `revision` needs a new pass before listing rows.
    pub(super) fn is_stale(&self, revision: &Revision) -> bool {
        self.revision.as_ref() != Some(revision)
    }

    pub(super) fn counts(&self) -> Counts {
        let mut accounts = BTreeSet::new();
        let mut regions = BTreeSet::new();
        let mut services = BTreeSet::new();
        for row in &self.rows {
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

    /// Classifies every stored record of the snapshot with `rule`.
    ///
    /// A first pass reads only the VPCs, security groups, roles and key aliases
    /// the rule's evidence needs; a second pass classifies every record. Each
    /// pass holds at most one batch of record bodies. A record whose body the
    /// evidence pass or the rule cannot read is counted unreadable, never
    /// deployed.
    pub(super) async fn classify(
        snapshot: &mut DatabaseSnapshot,
        rule: DeploymentRule,
        revision: Revision,
    ) -> Result<Self, String> {
        let unavailable = |reason| Self {
            revision: Some(revision.clone()),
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
        let mut evidence = Evidence::default();
        // Records the evidence pass could not read; rare, so held by id.
        let mut unobserved: HashSet<RecordId> = HashSet::new();
        snapshot
            .visit_records_where(RECORD_BATCH, Evidence::observes, |record| {
                let stored = stored(&record);
                if evidence.observe(stored, catalog).is_err() {
                    unobserved.insert(
                        [record.account, record.region, record.kind, record.id].map(str::to_owned),
                    );
                }
            })
            .await
            .map_err(|error| error.to_string())?;
        let mut pass = Self {
            revision: Some(revision),
            ..Self::default()
        };
        let mut invalid = None;
        snapshot
            .visit_records(RECORD_BATCH, |record| {
                let parts = [record.account, record.region, record.kind, record.id];
                let result =
                    if !unobserved.is_empty() && unobserved.contains(&parts.map(str::to_owned)) {
                        None
                    } else {
                        rule(stored(&record), catalog, &evidence).ok()
                    };
                pass.tally(result, parts, &mut invalid);
            })
            .await
            .map_err(|error| error.to_string())?;
        invalid.map_or(Ok(pass), Err)
    }

    /// Counts one classified record; `parts` is its account, Region, kind and
    /// id, and `None` means the record could not be read.
    fn tally(
        &mut self,
        result: Option<Deployment>,
        parts: [&str; 4],
        invalid: &mut Option<String>,
    ) {
        match result {
            Some(Deployment::Deployed) => match resource_key(parts) {
                Ok(key) => self.keys.push(key),
                Err(error) => {
                    invalid.get_or_insert_with(|| error.to_string());
                }
            },
            Some(Deployment::Excluded) => self.excluded = self.excluded.saturating_add(1),
            Some(Deployment::Unclassified) => {
                self.unclassified = self.unclassified.saturating_add(1);
            }
            None => self.unreadable = self.unreadable.saturating_add(1),
        }
    }

    /// Reads the metadata of every deployed resource, in table order.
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
            for row in &stored {
                rows.push(row_from_row(row)?);
            }
        }
        rows.sort_unstable_by(|left, right| {
            (&left.account, &left.region, &left.kind, &left.id).cmp(&(
                &right.account,
                &right.region,
                &right.kind,
                &right.id,
            ))
        });
        Ok(rows)
    }

    pub(super) fn replace_rows(&mut self, rows: Vec<Row>) {
        self.rows = rows;
    }

    /// The deployed resources and the recorded connections between drawn dots.
    /// Relationship direction and provenance remain available in Relationships.
    pub(super) async fn estate(&self, snapshot: &mut DatabaseSnapshot) -> (Estate, Option<String>) {
        if let Some(reason) = self.unavailable {
            return (Estate::default(), Some(reason.to_owned()));
        }
        let mut estate = Estate {
            nodes: self.rows.clone(),
            edges: Vec::new(),
            excluded: self.excluded,
            unclassified: self.unclassified,
            unreadable: self.unreadable,
            edges_truncated: false,
        };
        let error = self.collect_edges(snapshot, &mut estate).await.err();
        (estate, error)
    }

    async fn collect_edges(
        &self,
        snapshot: &mut DatabaseSnapshot,
        estate: &mut Estate,
    ) -> Result<(), String> {
        let mut connections = Connections::new(&estate.nodes, &mut estate.edges);
        // Prefer AWS relationships; containment fills gaps between other pairs.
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

    /// Deployed rows matching `filter`, in table order.
    pub(super) fn matching<'a>(&'a self, filter: &'a Filter) -> impl Iterator<Item = &'a Row> {
        // One buffer holds each row's searchable text in turn.
        let mut text = String::new();
        self.rows
            .iter()
            .filter(move |row| matches(row, filter, &mut text))
    }
}

struct Connections<'a> {
    drawn: HashMap<&'a str, usize>,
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
                .map(|(index, row)| (row.key.as_str(), index))
                .collect(),
            seen: HashSet::new(),
            edges,
            truncated: false,
            error: None,
        }
    }

    fn record(&mut self, from: &GraphNode, to: &GraphNode, label: &str, provenance: &str) -> bool {
        let keys = graph_node_key(from).and_then(|from| graph_node_key(to).map(|to| (from, to)));
        let (from, to) = match keys {
            Ok(keys) => keys,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        let (Some(&a), Some(&b)) = (self.drawn.get(from.as_str()), self.drawn.get(to.as_str()))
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
        self.edges.push(Edge {
            from,
            to,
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

/// The table filter: exact account, Region and kind; ASCII case-insensitive
/// text anywhere in `name id kind`, as the stored-row search matched; exact
/// tag key with an optional exact value. `text` is scratch space.
fn matches(row: &Row, filter: &Filter, text: &mut String) -> bool {
    filter
        .account
        .as_ref()
        .is_none_or(|account| *account == row.account)
        && filter
            .region
            .as_ref()
            .is_none_or(|region| *region == row.region)
        && filter.kind.as_ref().is_none_or(|kind| *kind == row.kind)
        && (filter.query.is_empty() || {
            text.clear();
            for (index, field) in [&row.name, &row.id, &row.kind].into_iter().enumerate() {
                if index > 0 {
                    text.push(' ');
                }
                text.push_str(field);
            }
            contains_ignore_ascii_case(text, &filter.query)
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

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

#[cfg(test)]
#[path = "estate/tests.rs"]
mod tests;
