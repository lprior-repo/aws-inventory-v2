//! The deployed estate: the stored records the shared deployment rule calls
//! deployed resources. The table, its counts and the estate map show only
//! these; AWS-provided catalog entries, settings and unrecognised records are
//! counted but never listed.

use super::projection::{graph_node_key, row_from_row};
use crate::data::{Counts, Edge, Estate, Filter, Row};
use cmdb_view::DatabaseSnapshot;
use inventory_core::catalog::Catalog;
use inventory_core::inventory::ResourceKey;
use inventory_deployment::{ClassifyError, Deployment, Evidence, Stored, needs_evidence};
use inventory_read::model::{GraphNode, MAX_PAGE_LIMIT, resource_key};
use inventory_read::pg::Revision;
use std::collections::{BTreeSet, HashSet};

/// Decides whether one stored record is deployed, given the evidence other
/// records of the whole snapshot hold.
pub type DeploymentRule =
    fn(Stored<'_>, Catalog<'_>, &Evidence) -> Result<Deployment, ClassifyError>;

/// Records read per batch while classifying; bounds the bodies held at once.
const RECORD_BATCH: usize = 500;
/// Upper bound on relationships kept for the estate map.
const MAX_ESTATE_EDGES: usize = 20_000;
/// Label of a containment link: the child was listed within its parent.
const CONTAINED_IN: &str = "IN";
/// Provenance of containment links, which the sweep records as it lists children.
const CONTAINMENT_PROVENANCE: &str = "listed-within";

pub(super) const NO_CATALOG: &str =
    "Can't tell which resources are deployed · This database has no AWS service catalog.";
const UNREADABLE_CATALOG: &str =
    "Can't tell which resources are deployed · This database's AWS service catalog can't be read.";

/// The result of the last classification pass.
#[derive(Default)]
pub(super) struct Deployed {
    /// Stored content the pass read; any other revision triggers a new pass.
    revision: Option<Revision>,
    keys: Vec<ResourceKey>,
    excluded: u64,
    unclassified: u64,
    /// Set when the rule cannot run at all, so nothing is shown (fail closed).
    unavailable: Option<&'static str>,
    /// Deployed rows as of the last refresh, in table order.
    rows: Vec<Row>,
}

impl Deployed {
    /// Whether a classification pass has completed.
    pub(super) fn is_classified(&self) -> bool {
        self.revision.is_some()
    }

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
    /// One pass reads every record; records whose rule needs the snapshot's
    /// VPCs, default security groups, roles or key aliases are kept aside and
    /// classified once the pass has observed all of them.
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
        let mut pass = Self {
            revision: Some(revision),
            ..Self::default()
        };
        let mut invalid = None;
        let mut evidence = Evidence::default();
        let mut deferred = Vec::new();
        snapshot
            .visit_records(RECORD_BATCH, |record| {
                let stored = Stored {
                    account: record.account,
                    region: record.region,
                    kind: record.kind,
                    id: record.id,
                    record: record.record,
                };
                // A record observe cannot read fails the rule below too, so it is counted unclassified.
                let _unreadable = evidence.observe(stored, catalog).is_err();
                let parts = [record.account, record.region, record.kind, record.id];
                if needs_evidence(record.kind) {
                    deferred.push((parts.map(str::to_owned), record.record.to_vec()));
                } else {
                    pass.tally(rule(stored, catalog, &evidence), parts, &mut invalid);
                }
            })
            .await
            .map_err(|error| error.to_string())?;
        for (parts, record) in &deferred {
            let [account, region, kind, id] = parts;
            let stored = Stored {
                account,
                region,
                kind,
                id,
                record,
            };
            let result = rule(stored, catalog, &evidence);
            pass.tally(result, parts.each_ref().map(String::as_str), &mut invalid);
        }
        invalid.map_or(Ok(pass), Err)
    }

    /// Counts one classified record; `parts` is its account, Region, kind and id.
    fn tally(
        &mut self,
        result: Result<Deployment, ClassifyError>,
        parts: [&str; 4],
        invalid: &mut Option<String>,
    ) {
        match result {
            Ok(Deployment::Deployed) => match resource_key(parts) {
                Ok(key) => self.keys.push(key),
                Err(error) => {
                    invalid.get_or_insert_with(|| error.to_string());
                }
            },
            Ok(Deployment::Excluded) => self.excluded = self.excluded.saturating_add(1),
            // A record the rule cannot read is never shown as deployed.
            Ok(Deployment::Unclassified) | Err(_) => {
                self.unclassified = self.unclassified.saturating_add(1);
            }
        }
    }

    /// Re-reads the metadata of every deployed resource, in table order.
    pub(super) async fn load_rows(
        &mut self,
        snapshot: &mut DatabaseSnapshot,
    ) -> Result<(), String> {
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
        self.rows = rows;
        Ok(())
    }

    /// The estate map: every deployed resource, every recorded relationship
    /// and every containment link whose two endpoints are both deployed.
    pub(super) async fn estate(&self, snapshot: &mut DatabaseSnapshot) -> (Estate, Option<String>) {
        if let Some(reason) = self.unavailable {
            return (Estate::default(), Some(reason.to_owned()));
        }
        let mut estate = Estate {
            nodes: self.rows.clone(),
            edges: Vec::new(),
            excluded: self.excluded,
            unclassified: self.unclassified,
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
        let deployed: HashSet<&str> = self.rows.iter().map(|row| row.key.as_str()).collect();
        // Several sources may record one relationship; the map draws it once.
        let mut seen = HashSet::new();
        // Resources a recorded relationship already connects, in either direction.
        let mut connected = HashSet::new();
        for row in &self.rows {
            let budget = MAX_ESTATE_EDGES.saturating_sub(estate.edges.len());
            if budget == 0 {
                estate.edges_truncated = true;
                break;
            }
            let node = GraphNode {
                account: row.account.clone(),
                region: row.region.clone(),
                kind: row.kind.clone(),
                id: row.id.clone(),
            };
            let (edges, more) = snapshot
                .outgoing_edges(&node, budget.min(MAX_PAGE_LIMIT))
                .await
                .map_err(|error| format!("Couldn't read connections · {error}"))?;
            estate.edges_truncated |= more;
            for edge in edges {
                let to = graph_node_key(&edge.to)?;
                if deployed.contains(to.as_str())
                    && seen.insert((row.key.clone(), to.clone(), edge.relation.clone()))
                {
                    connected.insert((row.key.clone(), to.clone()));
                    connected.insert((to.clone(), row.key.clone()));
                    estate.edges.push(Edge {
                        from: row.key.clone(),
                        to,
                        label: edge.relation,
                        provenance: edge.provenance,
                    });
                }
            }
        }
        // A containment link adds a connection only between deployed resources
        // no recorded relationship already joins.
        let mut invalid = None;
        snapshot
            .visit_parent_links(MAX_PAGE_LIMIT, |link| {
                let (from, to) = match (graph_node_key(&link.child), graph_node_key(&link.parent)) {
                    (Ok(from), Ok(to)) => (from, to),
                    (Err(error), _) | (_, Err(error)) => {
                        invalid = Some(error);
                        return false;
                    }
                };
                if !deployed.contains(from.as_str())
                    || !deployed.contains(to.as_str())
                    || !connected.insert((from.clone(), to.clone()))
                {
                    return true;
                }
                connected.insert((to.clone(), from.clone()));
                if estate.edges.len() >= MAX_ESTATE_EDGES {
                    estate.edges_truncated = true;
                    return false;
                }
                estate.edges.push(Edge {
                    from,
                    to,
                    label: CONTAINED_IN.to_owned(),
                    provenance: CONTAINMENT_PROVENANCE.to_owned(),
                });
                true
            })
            .await
            .map_err(|error| format!("Couldn't read connections · {error}"))?;
        invalid.map_or(Ok(()), Err)
    }

    /// Deployed rows matching `filter`, in table order.
    pub(super) fn matching<'a>(&'a self, filter: &'a Filter) -> impl Iterator<Item = &'a Row> {
        self.rows.iter().filter(move |row| matches(row, filter))
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// The table filter: exact account, Region and kind; ASCII case-insensitive
/// text over name, id and kind; exact tag key with an optional exact value.
fn matches(row: &Row, filter: &Filter) -> bool {
    filter
        .account
        .as_ref()
        .is_none_or(|account| *account == row.account)
        && filter
            .region
            .as_ref()
            .is_none_or(|region| *region == row.region)
        && filter.kind.as_ref().is_none_or(|kind| *kind == row.kind)
        && (filter.query.is_empty()
            || [&row.name, &row.id, &row.kind]
                .iter()
                .any(|field| contains_ignore_ascii_case(field, &filter.query)))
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
