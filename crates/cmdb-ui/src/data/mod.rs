use crate::naming::grouped;
use inventory_relationships::tags::{Coverage, TagPair, TaggedResource};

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

impl Row {
    #[must_use]
    pub fn matches_node(&self, node: &inventory_read::model::GraphNode) -> bool {
        self.account == node.account
            && self.region == node.region
            && self.kind == node.kind
            && self.id == node.id
    }
}

impl inventory_relationships::topology::Resource for Row {
    fn kind(&self) -> &str {
        &self.kind
    }
}

impl TaggedResource for Row {
    fn resource_key(&self) -> &str {
        &self.key
    }

    fn coverage(&self) -> Coverage {
        if self.tags_truncated {
            Coverage::Partial
        } else {
            Coverage::Complete
        }
    }

    fn tags(&self) -> impl Iterator<Item = TagPair<'_>> {
        self.tags.iter().map(|tag| TagPair {
            key: &tag.key,
            value: &tag.value,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub provenance: String,
}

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
    pub group_totals: Vec<GroupTotal>,
    pub group_totals_partial: bool,
    pub truncated: bool,
    pub postgres_fallback: bool,
    pub tag_root: Option<String>,
    pub tag_affiliations: Vec<cmdb_view::TagAffiliation>,
    pub tags_truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Estate {
    pub nodes: std::sync::Arc<Vec<Row>>,
    pub edges: Vec<Edge>,
    pub excluded: u64,
    pub unclassified: u64,
    pub unreadable: u64,
    pub records: std::sync::Arc<Vec<inventory_assessment::evidence::estate::EstateRecord>>,
    pub edges_truncated: bool,
    pub unresolved_references: u64,
    pub unsourced_tag_kinds: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecordClass {
    All,
    WithoutBenchmarks,
    #[default]
    Deployed,
    Excluded,
    Unknown,
}

mod startup;
pub use startup::{StartView, configure_native_workspace, deployed_only, start_view};

impl RecordClass {
    fn resource_noun(self) -> &'static str {
        match self {
            Self::All => "inventory record",
            Self::Deployed | Self::WithoutBenchmarks => "resource",
            Self::Excluded => "metadata record",
            Self::Unknown => "unclassified record",
        }
    }

    #[must_use]
    pub fn is_deployment_scope(self) -> bool {
        matches!(self, Self::Deployed | Self::WithoutBenchmarks)
    }

    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::WithoutBenchmarks => "Hide awsi-bench-",
            Self::Deployed => "Resources",
            Self::Excluded => "Metadata",
            Self::Unknown => "Unclassified",
        }
    }

    #[must_use]
    pub fn includes(
        self,
        disposition: inventory_assessment::evidence::estate::EstateDisposition,
        id: &str,
    ) -> bool {
        use inventory_assessment::evidence::estate::EstateDisposition;
        match self {
            Self::All => disposition != EstateDisposition::Unreadable,
            Self::WithoutBenchmarks => {
                disposition == EstateDisposition::Deployed
                    && !id
                        .split([':', '/'])
                        .any(|part| part.starts_with("awsi-bench-"))
            }
            Self::Deployed => disposition == EstateDisposition::Deployed,
            Self::Excluded => disposition == EstateDisposition::Excluded,
            Self::Unknown => disposition == EstateDisposition::Unknown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub class: RecordClass,
    pub account: Option<String>,
    pub region: Option<String>,
    pub kind: Option<String>,
    pub query: String,
    pub tag: Option<inventory_read::model::TagFilter>,
    pub required_tags: Vec<inventory_read::model::TagFilter>,
}

impl Filter {
    pub fn tags(&self) -> impl Iterator<Item = &inventory_read::model::TagFilter> {
        self.required_tags.iter().chain(&self.tag)
    }

    pub fn refine_tag(&mut self, tag: inventory_read::model::TagFilter) {
        if self.tags().any(|existing| existing == &tag) {
            return;
        }
        if let Some(previous) = self.tag.take() {
            self.required_tags.push(previous);
        }
        self.required_tags
            .retain(|existing| existing.key != tag.key || existing.value.is_some());
        self.tag = Some(tag);
    }

    pub fn remove_last_tag(&mut self) {
        if self.tag.is_none() {
            self.required_tags.pop();
        }
        self.tag = self.required_tags.pop();
    }

    #[must_use]
    pub fn initial() -> Self {
        Self {
            class: startup::initial_class(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub accounts: u64,
    pub regions: u64,
    pub services: u64,
    pub resources: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Wanted {
    #[default]
    None,
    Exact,
    Key(String),
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    rows: Vec<Row>,
    filter: Filter,
    page_query: String,
    selected: Option<Row>,
    wanted: Wanted,
    graph: Graph,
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
    facet_counts: std::collections::HashMap<(Facet, String), u64>,
    estate: Estate,
    estate_error: Option<String>,
    estate_loaded: bool,
}

#[derive(Clone, Copy)]
pub enum GraphContext {
    Passive { has_selection: bool },
    Explored,
}

#[must_use]
pub fn graph_display_status(graph: &Graph, error: Option<&str>, context: GraphContext) -> String {
    let mut status = match (context, error) {
        (GraphContext::Passive { .. }, Some(present_error)) => {
            format!("Graph offline · {present_error}")
        }
        (GraphContext::Explored, Some(present_error)) => {
            format!(
                "Expansion failed · {present_error} · {}",
                graph_summary(graph, context)
            )
        }
        (_, None) => graph_summary(graph, context),
    };
    if graph.postgres_fallback {
        status.push_str(" · direct relationships only");
    }
    if graph.truncated {
        status.push_str(" · neighborhood truncated by query limits");
    }
    if graph.tags_truncated {
        status.push_str(" · tag affiliations truncated by query limits");
    }
    status
}

fn append_unknown_records(line: &mut String, estate: &Estate) {
    if estate.unclassified == 0 && estate.unreadable == 0 {
        return;
    }
    line.push_str(&format!(
        " · {} unknown · {} unreadable",
        grouped(estate.unclassified),
        grouped(estate.unreadable),
    ));
}

fn graph_summary(graph: &Graph, context: GraphContext) -> String {
    use std::fmt::Write as _;

    if graph.nodes.is_empty() {
        return match context {
            GraphContext::Explored => "All nodes hidden · Show a resource kind in Legend",
            GraphContext::Passive {
                has_selection: true,
            } => "No graph data loaded for the selected resource",
            GraphContext::Passive {
                has_selection: false,
            } => "Select a resource to expand its graph neighbors",
        }
        .to_owned();
    }
    let mut counts = std::collections::BTreeMap::new();
    let mut count = 0usize;
    for edge in &graph.edges {
        if !crate::explore::canvas::is_relationship(edge) {
            continue;
        }
        count = count.saturating_add(1);
        let entry = counts.entry(edge.provenance.as_str()).or_insert(0usize);
        *entry = entry.saturating_add(1);
    }
    let nodes = graph.nodes.len();
    let node_label = if nodes == 1 { "node" } else { "nodes" };
    let edge_label = if count == 1 {
        "relationship"
    } else {
        "relationships"
    };
    let mut status = format!("{nodes} {node_label}");
    if matches!(context, GraphContext::Explored) {
        status.push_str(&explored_group_suffix(graph));
    }
    write!(status, " · {count} {edge_label}").unwrap_or_default();
    for (name, current_count) in counts {
        write!(status, " · {name}({current_count})").unwrap_or_default();
    }
    status
}

fn explored_group_suffix(graph: &Graph) -> String {
    let groups = graph
        .nodes
        .iter()
        .filter(|row| crate::explore::canvas::is_stack(&row.key))
        .count();
    if groups == 0 {
        return String::new();
    }
    let noun = if groups == 1 { "group" } else { "groups" };
    format!(" ({groups} {noun})")
}

impl Data {
    #[must_use]
    pub fn loaded_rows(&self) -> &[Row] {
        &self.rows
    }

    #[must_use]
    pub fn estate(&self) -> &Estate {
        &self.estate
    }

    #[must_use]
    pub fn estate_error(&self) -> Option<&str> {
        self.estate_error.as_deref()
    }

    #[must_use]
    pub fn estate_loaded(&self) -> bool {
        self.estate_loaded
    }

    pub fn set_estate(&mut self, estate: Estate, error: Option<String>) {
        self.estate = estate;
        self.estate_error = error;
        self.estate_loaded = true;
    }

    pub fn replace_page(&mut self, rows: Vec<Row>, total_matching: u64, has_more: bool) {
        self.facet_counts.clear();
        self.accounts.clear();
        self.regions.clear();
        self.kinds.clear();
        let previous = self.selected.take();
        self.observe_facets(&rows);
        self.rows = rows;
        self.total_matching = total_matching;
        self.has_more = has_more;
        self.more_pending = false;
        let new_search = self.filter.query.trim() != self.page_query;
        self.wanted = if new_search {
            Wanted::Exact
        } else {
            match std::mem::take(&mut self.wanted) {
                Wanted::None => previous.map_or(Wanted::None, |row| Wanted::Key(row.key)),
                pending @ (Wanted::Exact | Wanted::Key(_)) => pending,
            }
        };
        self.settle_selection();
        self.page_query.clear();
        self.page_query.push_str(self.filter.query.trim());
        self.graph = Graph::default();
        self.graph_error = None;
    }

    fn settle_selection(&mut self) {
        let found = match &self.wanted {
            Wanted::None => None,
            Wanted::Exact => self.exact_match(self.filter.query.trim()),
            Wanted::Key(key) => self.rows.iter().find(|row| row.key == *key),
        }
        .cloned();
        if let Some(row) = found {
            if self
                .selected
                .as_ref()
                .is_some_and(|prior| prior.key != row.key)
            {
                self.set_graph(Graph::default(), None);
            }
            if !self.has_more
                || !matches!(self.wanted, Wanted::Exact)
                || !row.kind.starts_with(API_ONLY_KIND_PREFIX)
            {
                self.wanted = Wanted::None;
            }
            self.selected = Some(row);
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

    #[must_use]
    pub fn has_more(&self) -> bool {
        !self.loading && self.has_more
    }

    pub fn cancel_paging(&mut self) {
        self.has_more = false;
        self.more_pending = false;
    }

    pub fn begin_more(&mut self) -> Option<Filter> {
        if !self.has_more() || self.more_pending {
            return None;
        }
        self.more_pending = true;
        Some(self.filter.clone())
    }

    pub fn apply_more(
        &mut self,
        filter: &Filter,
        rows: Vec<Row>,
        has_more: bool,
        error: Option<String>,
    ) -> bool {
        if self.loading || !self.more_pending || self.filter != *filter {
            return false;
        }
        self.more_pending = false;
        self.has_more = has_more;
        if let Some(present_error) = error {
            self.set_error(Some(format!(
                "could not finish loading ({} of {} loaded) · {present_error} · Refresh to retry",
                self.rows.len(),
                self.total_matching,
            )));
            return true;
        }
        self.set_error(None);
        self.observe_facets(&rows);
        let settle = self.rows.is_empty() || !matches!(self.wanted, Wanted::None);
        self.rows.extend(rows);
        if settle {
            self.settle_selection();
        }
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
                let count = self.facet_counts.entry((facet, value.clone())).or_default();
                *count = count.saturating_add(1);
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

    #[must_use]
    pub fn facet_count(&self, facet: Facet, value: &str) -> Option<u64> {
        self.facet_counts.get(&(facet, value.to_owned())).copied()
    }

    pub fn set_counts(&mut self, counts: Counts) {
        self.counts = Some(counts);
    }

    pub fn clear_counts(&mut self) {
        self.counts = None;
    }

    #[must_use]
    pub fn counts(&self) -> Option<&Counts> {
        self.counts.as_ref()
    }

    #[must_use]
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    #[must_use]
    pub fn inventory_error(&self) -> Option<&str> {
        if self.loading || self.more_pending {
            None
        } else {
            self.error.as_deref()
        }
    }

    #[must_use]
    pub fn unavailable_reason(&self) -> Option<&str> {
        self.inventory_error().or_else(|| {
            self.estate_error().filter(|_| {
                !self.loading
                    && !self.more_pending
                    && self.rows.is_empty()
                    && self.estate.nodes.is_empty()
            })
        })
    }

    #[must_use]
    pub fn empty_inventory_unavailable(&self) -> bool {
        self.counts.is_none() || self.unavailable_reason().is_some()
    }

    pub fn set_graph(&mut self, graph: Graph, error: Option<String>) {
        self.graph = graph;
        self.graph_error = error;
    }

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
        } else if let Some(present_selected) = self.selected.as_ref().filter(|_| selected_loaded) {
            *node = present_selected.clone();
        }
    }

    pub fn set_graph_error(&mut self, error: Option<String>) {
        self.graph_error = error;
    }

    #[must_use]
    pub fn visible_row(&self, index: usize) -> Option<&Row> {
        self.rows.get(index)
    }

    #[must_use]
    pub fn visible_len(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn total_len(&self) -> Option<u64> {
        self.counts.as_ref().map(|counts| counts.resources)
    }

    #[must_use]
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

    #[must_use]
    pub fn row_for_key(&self, key: &str) -> Option<&Row> {
        self.rows
            .iter()
            .chain(self.graph.nodes.iter())
            .find(|row| row.key == key)
    }

    #[must_use]
    pub fn row_for_node(&self, node: &inventory_read::model::GraphNode) -> Option<&Row> {
        self.rows
            .iter()
            .chain(self.graph.nodes.iter())
            .chain(self.estate.nodes.iter())
            .find(|row| row.matches_node(node))
    }

    #[cfg(test)]
    pub fn select_key(&mut self, key: &str) -> bool {
        let Some(row) = self.row_for_key(key).cloned() else {
            return false;
        };
        self.select_row(row)
    }

    pub fn select_row(&mut self, row: Row) -> bool {
        self.wanted = Wanted::None;
        self.select_automatically(row)
    }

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

    pub fn deselect_keeping_graph(&mut self) -> bool {
        self.wanted = Wanted::None;
        self.selected.take().is_some()
    }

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

    #[must_use]
    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn set_filter(&mut self, filter: Filter) {
        if self.filter.class != filter.class {
            self.accounts.clear();
            self.regions.clear();
            self.kinds.clear();
        }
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

    #[must_use]
    pub fn graph_status(&self) -> String {
        graph_display_status(
            &self.graph,
            self.graph_error.as_deref(),
            GraphContext::Passive {
                has_selection: self.selected.is_some(),
            },
        )
    }

    #[must_use]
    pub fn visual_graph(&self) -> Graph {
        self.visual_graph_ref().into_owned()
    }

    #[must_use]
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

    #[must_use]
    pub fn visual_node_count(&self) -> usize {
        self.graph.nodes.len().saturating_add(usize::from(
            self.selected.as_ref().is_some_and(|selected| {
                !self.graph.nodes.iter().any(|node| node.key == selected.key)
            }),
        ))
    }

    #[must_use]
    pub fn summary(&self) -> String {
        if self.loading {
            return "Inventory counts loading…".to_owned();
        }
        if self.inventory_error().is_some() {
            return "Current inventory counts unavailable".to_owned();
        }
        let Some(counts) = self.counts.as_ref() else {
            return "Inventory counts unavailable".to_owned();
        };
        format!(
            "{} · {} · {} · {}",
            plural(counts.resources, self.filter.class.resource_noun()),
            plural(counts.accounts, "account"),
            plural(counts.regions, "Region"),
            plural(counts.services, "service"),
        )
    }

    #[must_use]
    pub fn status_line(&self) -> String {
        if self.loading {
            return "Loading inventory…".to_owned();
        }
        if let Some(error) = self.inventory_error() {
            return self.database_error_status(error);
        }
        if let Some(error) = self.unavailable_reason() {
            return self.unavailable_status(error);
        }
        let Some(counts) = self.counts.as_ref() else {
            return "Inventory counts unavailable".to_owned();
        };
        let unfiltered = self.filter == Filter::default();
        let alternate = self.filter.class != RecordClass::Deployed;
        let mut line = self.status_head(counts.resources, unfiltered, alternate);
        if !alternate && self.estate_loaded {
            append_additional_records(&mut line, self.estate.excluded);
        }
        if !alternate && self.estate_loaded {
            append_unknown_records(&mut line, &self.estate);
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

    fn status_head(&self, resources: u64, unfiltered: bool, alternate: bool) -> String {
        if self.filter.class == RecordClass::WithoutBenchmarks {
            return format!(
                "{} of {} deployed · awsi-bench- hidden",
                grouped(self.total_matching),
                grouped(resources)
            );
        }
        if alternate {
            return format!(
                "{} of {}",
                grouped(self.total_matching),
                plural(resources, self.filter.class.resource_noun())
            );
        }
        if unfiltered && self.total_matching == 0 {
            return "No deployed resources verified in this snapshot".to_owned();
        }
        if unfiltered {
            return format!("{} deployed", grouped(self.total_matching));
        }
        format!(
            "{} of {} deployed",
            grouped(self.total_matching),
            grouped(resources)
        )
    }

    fn database_error_status(&self, error: &str) -> String {
        if !self.estate_loaded {
            return format!("Database error · {error}");
        }
        if self.estate.nodes.is_empty()
            && self.estate.excluded == 0
            && self.estate.unclassified == 0
            && self.estate.unreadable == 0
            && let Some(estate_error) = &self.estate_error
        {
            if error == estate_error {
                return format!("Database error · {error}");
            }
            return format!("Database error · {error} · {estate_error}");
        }
        format!(
            "Database error · {error} · Last loaded snapshot: {} map entries · {} · {} unknown · {} unreadable",
            grouped(u64::try_from(self.estate.nodes.len()).unwrap_or(u64::MAX)),
            additional_records(self.estate.excluded),
            grouped(self.estate.unclassified),
            grouped(self.estate.unreadable),
        )
    }

    fn unavailable_status(&self, error: &str) -> String {
        if self.estate_loaded && (self.estate.unclassified > 0 || self.estate.unreadable > 0) {
            let mut message = format!(
                "{error} · {} unknown · {} unreadable",
                grouped(self.estate.unclassified),
                grouped(self.estate.unreadable),
            );
            append_additional_records(&mut message, self.estate.excluded);
            return message;
        }
        let mut message = error.to_owned();
        if self.estate_loaded {
            append_additional_records(&mut message, self.estate.excluded);
        }
        message
    }

    #[must_use]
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

#[must_use]
pub fn additional_records(count: u64) -> String {
    crate::naming::counted(count, "metadata record", "metadata records")
}

pub fn append_additional_records(message: &mut String, count: u64) {
    if count > 0 {
        message.push_str(" · ");
        message.push_str(&additional_records(count));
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

pub struct FilteredGraph<'a> {
    pub nodes: Vec<&'a Row>,
    pub edges: Vec<&'a Edge>,
}
