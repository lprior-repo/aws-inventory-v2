use crate::naming::grouped;

/// Kind namespace for records the collector reads from plain APIs rather than
/// from a reviewed CloudFormation resource type.
const API_ONLY_KIND_PREFIX: &str = "AWS::ApiOnly::";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub account: String,
    pub region: String,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub key: String,
    pub record_bytes: Option<usize>,
    pub content_hash: Option<String>,
    pub first_seen_ms: Option<i64>,
    pub last_changed_ms: Option<i64>,
    pub tags: Vec<inventory_read::model::ResourceTag>,
    pub tags_truncated: bool,
    pub tag_observation: Option<inventory_read::model::StoredTagObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub provenance: String,
}

/// How many neighbours one relation, direction and kind has in the store, as
/// the loader counted them. Empty when the backend cannot count them.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupTotal {
    pub relation: String,
    pub outgoing: bool,
    pub kind: String,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Graph {
    pub nodes: Vec<Row>,
    pub edges: Vec<Edge>,
    /// Group totals for the root, when the loader counted them.
    pub group_totals: Vec<GroupTotal>,
    /// The totals are lower bounds: the store's edge window was reached before the end.
    pub group_totals_partial: bool,
    pub truncated: bool,
    pub postgres_fallback: bool,
    pub tag_root: Option<String>,
    pub tag_affiliations: Vec<cmdb_view::TagAffiliation>,
    pub tags_truncated: bool,
}

/// Every deployed resource and every recorded relationship between two
/// deployed resources, loaded once per session for the estate map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Estate {
    /// Resources the shared deployment rule classifies as deployed.
    /// Shared with the deployment cache for this immutable revision.
    pub nodes: std::sync::Arc<Vec<Row>>,
    /// Edges whose both endpoints are in `nodes` (keys match `Row::key`).
    pub edges: Vec<Edge>,
    /// Stored records the rule excluded (AWS-managed, defaults, settings…).
    pub excluded: u64,
    /// Stored records whose kind has no deployment rule yet.
    pub unclassified: u64,
    /// Stored records whose body or evidence could not be read, so the rule
    /// could not decide; never shown as deployed.
    pub unreadable: u64,
    /// Scope-aware row-level classification and links to source evidence.
    pub records: std::sync::Arc<Vec<inventory_assessment::evidence::estate::EstateRecord>>,
    /// True when the edge scan stopped at its budget before reading every edge.
    pub edges_truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub account: Option<String>,
    pub region: Option<String>,
    pub kind: Option<String>,
    pub query: String,
    pub tag: Option<inventory_read::model::TagFilter>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub accounts: u64,
    pub regions: u64,
    pub services: u64,
    pub resources: u64,
}

/// The row a search or refresh still wants selected while later pages may be loading.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Wanted {
    #[default]
    None,
    /// The exact ID or name of the current search.
    Exact,
    /// The row the operator had selected before the page was refreshed.
    Key(String),
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    rows: Vec<Row>,
    filter: Filter,
    /// Search text of the last replaced page; a change means a new search.
    page_query: String,
    selected: Option<Row>,
    /// Selection still owed to the operator's search or refresh; cleared by an explicit choice.
    wanted: Wanted,
    graph: Graph,
    /// Verified inventory-wide counts. `None` means the current read failed;
    /// it must never be rendered as a successful zero-count snapshot.
    counts: Option<Counts>,
    total_matching: u64,
    has_more: bool,
    loading: bool,
    more_pending: bool,
    error: Option<String>,
    graph_error: Option<String>,
    accounts: Vec<String>,
    regions: Vec<String>,
    kinds: Vec<String>,
    /// How many loaded rows carry each facet value.
    facet_counts: std::collections::HashMap<(Facet, String), u64>,
    estate: Estate,
    estate_error: Option<String>,
    estate_loaded: bool,
}

impl Data {
    pub fn loaded_rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn estate(&self) -> &Estate {
        &self.estate
    }

    pub fn estate_error(&self) -> Option<&str> {
        self.estate_error.as_deref()
    }

    /// True once the worker has classified the inventory (successfully or not).
    pub fn estate_loaded(&self) -> bool {
        self.estate_loaded
    }

    pub fn set_estate(&mut self, estate: Estate, error: Option<String>) {
        self.estate = estate;
        self.estate_error = error;
        self.estate_loaded = true;
    }

    pub fn replace_page(&mut self, rows: Vec<Row>, total_matching: u64, has_more: bool) {
        // A replaced page is a fresh read: counts restart from its rows.
        self.facet_counts.clear();
        let previous = self.selected.as_ref().map(|row| row.key.clone());
        self.observe_facets(&rows);
        self.rows = rows;
        self.total_matching = total_matching;
        self.has_more = has_more;
        self.more_pending = false;
        let new_search = self.filter.query.trim() != self.page_query;
        // A new search waits for its exact match, wherever pagination delivers it. A refresh
        // keeps the match it was still waiting for, or the row the operator picked.
        self.wanted = if new_search {
            self.selected = None;
            Wanted::Exact
        } else {
            match (&self.wanted, previous) {
                (Wanted::Exact, _) => Wanted::Exact,
                (_, Some(key)) => Wanted::Key(key),
                (_, None) => Wanted::None,
            }
        };
        self.settle_selection();
        self.page_query.clear();
        self.page_query.push_str(self.filter.query.trim());
        self.graph = Graph::default();
        self.graph_error = None;
    }

    /// Applies the pending selection to the loaded rows. While more pages may still hold the
    /// wanted row, a loaded row stands in until it arrives; the wanted state is dropped once
    /// the rows are complete.
    fn settle_selection(&mut self) {
        let found = match &self.wanted {
            Wanted::None => None,
            Wanted::Exact => self.exact_match(self.filter.query.trim()),
            Wanted::Key(key) => self.rows.iter().find(|row| row.key == *key),
        }
        .cloned();
        if let Some(row) = found {
            self.selected = Some(row);
            self.wanted = Wanted::None;
        } else {
            let selected_loaded = self
                .selected
                .as_ref()
                .is_some_and(|selected| self.rows.iter().any(|row| row.key == selected.key));
            if !selected_loaded {
                self.selected = self.rows.first().cloned();
            }
            if !self.has_more {
                self.wanted = Wanted::None;
            }
        }
    }

    /// Exact ID or name match for a search. Rows arrive in keyset order, so an
    /// `AWS::ApiOnly::` record sharing an ID with the real CloudFormation
    /// resource (e.g. a VPC's ClassicLink DNS status) sorts first; the
    /// deployed resource wins instead.
    fn exact_match(&self, query: &str) -> Option<&Row> {
        if query.is_empty() {
            return None;
        }
        self.rows
            .iter()
            .filter(|row| {
                row.id.eq_ignore_ascii_case(query) || row.name.eq_ignore_ascii_case(query)
            })
            .min_by_key(|row| row.kind.starts_with(API_ONLY_KIND_PREFIX))
    }

    /// True when the worker has a continuation cursor for the current filter.
    pub fn has_more(&self) -> bool {
        !self.loading && self.has_more
    }

    /// Marks a next-page request as in flight; returns the filter it must carry.
    pub fn begin_more(&mut self) -> Option<Filter> {
        if !self.has_more() || self.more_pending {
            return None;
        }
        self.more_pending = true;
        Some(self.filter.clone())
    }

    /// Appends a next page only when it answers the in-flight request for the current filter.
    pub fn apply_more(
        &mut self,
        filter: &Filter,
        rows: Vec<Row>,
        has_more: bool,
        error: Option<String>,
    ) -> bool {
        if !self.more_pending || self.filter != *filter {
            return false;
        }
        self.more_pending = false;
        self.has_more = has_more;
        if let Some(error) = error {
            self.set_error(Some(format!(
                "could not finish loading ({} of {} loaded) · {error} · Refresh to retry",
                self.rows.len(),
                self.total_matching,
            )));
            return true;
        }
        self.set_error(None);
        self.observe_facets(&rows);
        self.rows.extend(rows);
        self.settle_selection();
        true
    }

    fn observe_facets(&mut self, rows: &[Row]) {
        for row in rows {
            for (facet, value) in [
                (Facet::Account, &row.account),
                (Facet::Region, &row.region),
                (Facet::Kind, &row.kind),
            ] {
                add_option(self.options_mut(facet), value);
                match self.facet_counts.entry((facet, value.clone())) {
                    std::collections::hash_map::Entry::Occupied(entry) => {
                        let count = entry.into_mut();
                        *count = count.saturating_add(1);
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(1);
                    }
                }
            }
        }
    }

    fn options_mut(&mut self, facet: Facet) -> &mut Vec<String> {
        match facet {
            Facet::Account => &mut self.accounts,
            Facet::Region => &mut self.regions,
            Facet::Kind => &mut self.kinds,
        }
    }

    /// Loaded rows that carry `value` under `facet`. `None` when the value has
    /// never been observed.
    pub fn facet_count(&self, facet: Facet, value: &str) -> Option<u64> {
        self.facet_counts
            .iter()
            .find(|((stored, probe), _)| *stored == facet && probe == value)
            .map(|(_, count)| *count)
    }

    pub fn set_counts(&mut self, counts: Counts) {
        self.counts = Some(counts);
    }

    pub fn clear_counts(&mut self) {
        self.counts = None;
    }

    pub fn counts(&self) -> Option<&Counts> {
        self.counts.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    /// The current inventory read failure, if the worker is not retrying it.
    pub fn inventory_error(&self) -> Option<&str> {
        if self.loading || self.more_pending {
            None
        } else {
            self.error.as_deref()
        }
    }

    pub fn set_graph(&mut self, graph: Graph, error: Option<String>) {
        self.graph = graph;
        self.graph_error = error;
    }

    /// Reconciles the selected row with the authoritative loaded row after an
    /// accepted graph. A placeholder (`record_bytes == None`) never replaces
    /// loaded metadata; the graph node is repaired to match instead.
    pub fn reconcile_selected_with_graph(&mut self) {
        let Some(selected) = self.selected.as_ref() else {
            return;
        };
        let key = selected.key.clone();
        let selected_loaded = selected.record_bytes.is_some();
        let Some(node) = self.graph.nodes.iter_mut().find(|node| node.key == key) else {
            return;
        };
        if node.record_bytes.is_some() {
            self.selected = Some(node.clone());
        } else if let Some(selected) = self.selected.as_ref().filter(|_| selected_loaded) {
            *node = selected.clone();
        }
    }

    pub fn set_graph_error(&mut self, error: Option<String>) {
        self.graph_error = error;
    }

    pub fn visible_row(&self, index: usize) -> Option<&Row> {
        self.rows.get(index)
    }

    pub fn visible_len(&self) -> usize {
        self.rows.len()
    }

    pub fn total_len(&self) -> Option<u64> {
        self.counts.as_ref().map(|counts| counts.resources)
    }

    pub fn selected_row(&self) -> Option<&Row> {
        self.selected.as_ref()
    }

    #[cfg(test)]
    pub fn select_visible(&mut self, index: usize) -> bool {
        let Some(row) = self.rows.get(index).cloned() else {
            return false;
        };
        self.select_row(row)
    }

    pub fn row_for_key(&self, key: &str) -> Option<&Row> {
        self.rows
            .iter()
            .chain(self.graph.nodes.iter())
            .find(|row| row.key == key)
    }

    /// The loaded row for one endpoint. A bare id is not unique: the same id can
    /// exist in several accounts or regions.
    pub fn row_for_node(&self, node: &inventory_read::model::GraphNode) -> Option<&Row> {
        self.rows
            .iter()
            .chain(self.graph.nodes.iter())
            .find(|row| {
                row.account == node.account
                    && row.region == node.region
                    && row.kind == node.kind
                    && row.id == node.id
            })
    }

    #[cfg(test)]
    pub fn select_key(&mut self, key: &str) -> bool {
        let Some(row) = self.row_for_key(key).cloned() else {
            return false;
        };
        self.select_row(row)
    }

    /// Selects `row` on the operator's choice; a pending search or refresh selection is dropped.
    pub fn select_row(&mut self, row: Row) -> bool {
        self.wanted = Wanted::None;
        self.select_automatically(row)
    }

    /// Selects `row` on the table's own choice (first shown row, or a hidden selection's
    /// replacement). A pending search or refresh selection stays pending.
    pub fn select_automatically(&mut self, row: Row) -> bool {
        if self
            .selected
            .as_ref()
            .is_some_and(|selected| selected.key == row.key)
        {
            return false;
        }
        self.selected = Some(row);
        self.graph = Graph::default();
        self.graph_error = None;
        true
    }

    /// Selects `row` but keeps the loaded graph: the explorer draws its own
    /// accumulated graph, so a plain click in it must not drop the last load.
    pub fn select_row_keeping_graph(&mut self, row: Row) -> bool {
        self.wanted = Wanted::None;
        if self
            .selected
            .as_ref()
            .is_some_and(|selected| selected.key == row.key)
        {
            return false;
        }
        self.selected = Some(row);
        true
    }

    /// Clears the selection and keeps the loaded graph.
    pub fn deselect_keeping_graph(&mut self) -> bool {
        self.wanted = Wanted::None;
        self.selected.take().is_some()
    }

    /// Clears the selection on the operator's choice; a pending search or refresh selection is dropped.
    pub fn choose_no_selection(&mut self) -> bool {
        self.wanted = Wanted::None;
        self.clear_selection()
    }

    pub fn clear_selection(&mut self) -> bool {
        let changed = self.selected.take().is_some();
        self.graph = Graph::default();
        self.graph_error = None;
        changed
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    #[cfg(test)]
    pub fn set_account(&mut self, value: Option<&str>) {
        self.filter.account = value.map(str::to_owned);
    }

    #[cfg(test)]
    pub fn set_region(&mut self, value: Option<&str>) {
        self.filter.region = value.map(str::to_owned);
    }

    #[cfg(test)]
    pub fn set_kind(&mut self, value: Option<&str>) {
        self.filter.kind = value.map(str::to_owned);
    }

    #[cfg(test)]
    pub fn set_query(&mut self, value: &str) {
        self.filter.query = value.trim().to_owned();
    }

    #[cfg(test)]
    pub fn set_tag(&mut self, value: Option<inventory_read::model::TagFilter>) {
        self.filter.tag = value;
    }

    pub fn graph_status(&self) -> String {
        let status = match &self.graph_error {
            Some(error) => format!("Graph offline · {error}"),
            None => self.graph_summary(),
        };
        let status = if self.graph.postgres_fallback {
            format!("{status} · direct relationships only")
        } else {
            status
        };
        let status = if self.graph.truncated {
            format!("{status} · neighborhood truncated by query limits")
        } else {
            status
        };
        if self.graph.tags_truncated {
            format!("{status} · tag affiliations truncated by query limits")
        } else {
            status
        }
    }

    fn graph_summary(&self) -> String {
        if self.graph.nodes.is_empty() {
            return match self.selected {
                Some(_) => "No graph data loaded for the selected resource".to_owned(),
                None => "Select a resource to expand its graph neighbors".to_owned(),
            };
        }
        let edges = &self.graph.edges;
        let nodes = self.graph.nodes.len();
        let count = edges.len();
        let node_label = if nodes == 1 { "node" } else { "nodes" };
        if edges.is_empty() {
            return format!("{nodes} {node_label} · 0 relationships");
        }
        let mut counts = std::collections::HashMap::new();
        edges.iter().for_each(|edge| {
            let entry = counts.entry(edge.provenance.clone()).or_insert(0usize);
            *entry = entry.saturating_add(1);
        });
        let mut entries: Vec<_> = counts.into_iter().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let labels = entries
            .iter()
            .map(|(name, count)| format!("{name}({count})"))
            .collect::<Vec<_>>()
            .join(" · ");
        let edge_label = if count == 1 {
            "relationship"
        } else {
            "relationships"
        };
        format!("{nodes} {node_label} · {count} {edge_label} · {labels}")
    }

    pub fn visual_graph(&self) -> Graph {
        self.visual_graph_ref().into_owned()
    }

    pub fn visual_graph_ref(&self) -> std::borrow::Cow<'_, Graph> {
        let mut graph = std::borrow::Cow::Borrowed(&self.graph);
        if let Some(selected) = self
            .selected
            .as_ref()
            .filter(|row| !graph.nodes.iter().any(|node| node.key == row.key))
        {
            graph.to_mut().nodes.push(selected.clone());
        }
        graph
    }

    pub fn visual_node_count(&self) -> usize {
        self.graph.nodes.len().saturating_add(usize::from(
            self.selected.as_ref().is_some_and(|selected| {
                !self.graph.nodes.iter().any(|node| node.key == selected.key)
            }),
        ))
    }

    pub fn summary(&self) -> String {
        let Some(counts) = self.counts.as_ref() else {
            return "Inventory counts unavailable".to_owned();
        };
        format!(
            "{} · {} · {} · {}",
            plural(counts.resources, "resource"),
            plural(counts.accounts, "account"),
            plural(counts.regions, "Region"),
            plural(counts.services, "service"),
        )
    }

    /// The table's status: what is listed and how much of it is loaded
    /// (`258 deployed`, `400 of 1,201 deployed · 100 shown`).
    pub fn status_line(&self) -> String {
        if self.loading {
            return "Loading inventory…".to_owned();
        }
        if let Some(error) = self.inventory_error() {
            if self.estate_loaded {
                if self.estate.nodes.is_empty()
                    && self.estate.excluded == 0
                    && self.estate.unclassified == 0
                    && self.estate.unreadable == 0
                    && let Some(estate_error) = &self.estate_error
                {
                    return format!("Database error · {error} · {estate_error}");
                }
                return format!(
                    "Database error · {error} · Last loaded snapshot: {} deployed · {} excluded · {} unknown · {} unreadable",
                    grouped(u64::try_from(self.estate.nodes.len()).unwrap_or(u64::MAX)),
                    grouped(self.estate.excluded),
                    grouped(self.estate.unclassified),
                    grouped(self.estate.unreadable),
                );
            }
            return format!("Database error · {error}");
        }
        if !self.more_pending
            && let Some(error) = self
                .estate_error
                .as_ref()
                .filter(|_| self.estate.nodes.is_empty())
        {
            if self.estate_loaded && (self.estate.unclassified > 0 || self.estate.unreadable > 0) {
                let mut message = format!(
                    "{error} · {} unknown · {} unreadable",
                    grouped(self.estate.unclassified),
                    grouped(self.estate.unreadable),
                );
                append_excluded(&mut message, self.estate.excluded);
                return message;
            }
            let mut message = error.clone();
            if self.estate_loaded {
                append_excluded(&mut message, self.estate.excluded);
            }
            return message;
        }
        let Some(counts) = self.counts.as_ref() else {
            return "Inventory counts unavailable".to_owned();
        };
        let unfiltered = self.filter == Filter::default();
        let mut line = if unfiltered && self.total_matching == 0 {
            "No deployed resources verified in this snapshot".to_owned()
        } else if unfiltered {
            format!("{} deployed", grouped(self.total_matching))
        } else {
            format!(
                "{} of {} deployed",
                grouped(self.total_matching),
                grouped(counts.resources)
            )
        };
        if self.estate_loaded && self.estate.excluded > 0 {
            line.push_str(&format!(" · {} excluded", grouped(self.estate.excluded)));
        }
        if self.estate_loaded && (self.estate.unclassified > 0 || self.estate.unreadable > 0) {
            line.push_str(&format!(
                " · {} unknown · {} unreadable",
                grouped(self.estate.unclassified),
                grouped(self.estate.unreadable),
            ));
        }
        let shown = u64::try_from(self.rows.len()).unwrap_or(u64::MAX);
        if shown < self.total_matching {
            line.push_str(&format!(" · {} shown", grouped(shown)));
        }
        if self.more_pending {
            line.push_str(" · Loading more…");
        }
        line
    }

    pub fn options(&self, facet: Facet) -> Vec<String> {
        self.options_ref(facet).to_vec()
    }

    fn options_ref(&self, facet: Facet) -> &[String] {
        match facet {
            Facet::Account => &self.accounts,
            Facet::Region => &self.regions,
            Facet::Kind => &self.kinds,
        }
    }
}

/// `count` and `noun`, with an `s` unless there is exactly one.
fn append_excluded(message: &mut String, excluded: u64) {
    if excluded > 0 {
        message.push_str(&format!(" · {} excluded", grouped(excluded)));
    }
}

fn plural(count: u64, noun: &str) -> String {
    let many = format!("{noun}s");
    crate::naming::counted(count, noun, &many)
}

fn add_option(values: &mut Vec<String>, value: &str) {
    if !values.iter().any(|item| item == value) {
        values.push(value.to_owned());
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Facet {
    Account,
    Region,
    Kind,
}

#[cfg(test)]
mod tests;

/// The widget consumes a selection synchronously. Only its final DAG owns
/// strings, and no borrowed resource detail survives a graph revision.
pub struct FilteredGraph<'a> {
    pub nodes: Vec<&'a Row>,
    pub edges: Vec<&'a Edge>,
}
