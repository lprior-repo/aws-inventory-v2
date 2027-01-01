use crate::schema::{KindRelation, OntologyModel, SchemaFold};
use crate::tags::{self, Coverage, Limits, Node, TaggedResource};
use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::num::NonZeroUsize;

pub const HAS_TAG: &str = "has tag";
pub const TAG_SOURCE: &str = "resource tags";

pub trait Resource: TaggedResource {
    fn kind(&self) -> &str;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dependency<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub relation: &'a str,
    pub source: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationSample<N> {
    pub from_kind: String,
    pub relation: String,
    pub to_kind: String,
    pub pairs: Vec<(N, N)>,
}

#[derive(Debug)]
pub struct Topology<N> {
    pub model: OntologyModel,
    pub samples: Vec<RelationSample<N>>,
    members: BTreeMap<String, Vec<N>>,
}

impl<N> Topology<N> {
    pub fn map_nodes<T>(self, mut convert: impl FnMut(N) -> T) -> Topology<T> {
        let samples = self
            .samples
            .into_iter()
            .map(|group| {
                let pairs = group
                    .pairs
                    .into_iter()
                    .map(|(from, to)| (convert(from), convert(to)))
                    .collect();
                RelationSample {
                    from_kind: group.from_kind,
                    relation: group.relation,
                    to_kind: group.to_kind,
                    pairs,
                }
            })
            .collect();
        let members = self
            .members
            .into_iter()
            .map(|(kind, rows)| (kind, rows.into_iter().map(&mut convert).collect()))
            .collect();
        Topology {
            model: self.model,
            samples,
            members,
        }
    }
}

type Relation<'a> = (&'a str, &'a str, &'a str);

struct Aggregate<'a, N> {
    fold: SchemaFold,
    examples: BTreeMap<Relation<'a>, RelationSample<N>>,
    per_relation: usize,
    members: BTreeMap<&'a str, Vec<N>>,
}

impl<'a, N> Aggregate<'a, N> {
    fn new(per_relation: usize) -> Self {
        Self {
            fold: SchemaFold::default(),
            examples: BTreeMap::new(),
            members: BTreeMap::new(),
            per_relation,
        }
    }

    fn include(&mut self, kind: &'a str, node: N) {
        self.fold.include_resource(kind);
        self.members.entry(kind).or_default().push(node);
    }

    fn observe(&mut self, relation: &Relation<'a>, source: &str, pair: (N, N)) {
        let &(from, name, to) = relation;
        self.fold.add(from, name, to, source);
        if self.per_relation == 0 {
            return;
        }
        let group = self
            .examples
            .entry(*relation)
            .or_insert_with(|| RelationSample {
                from_kind: from.into(),
                relation: name.into(),
                to_kind: to.into(),
                pairs: Vec::new(),
            });
        if group.pairs.len() < self.per_relation {
            group.pairs.push(pair);
        }
    }

    fn finish(self, coverage: Coverage) -> Topology<N> {
        Topology {
            model: self.fold.finish(coverage == Coverage::Partial, None),
            samples: self.examples.into_values().collect(),
            members: self
                .members
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
        }
    }
}

pub fn dependencies<'a, 'e, R: Resource>(
    resources: &'a [R],
    edges: impl IntoIterator<Item = Dependency<'e>>,
    coverage: Coverage,
    per_relation: usize,
) -> Topology<Node<'a, R>> {
    let mut nodes = BTreeMap::new();
    let mut aggregate = Aggregate::new(per_relation);
    for resource in resources {
        let key = resource.resource_key();
        if !key.is_empty() {
            match nodes.entry(key) {
                alloc::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(resource);
                }
                alloc::collections::btree_map::Entry::Occupied(_) => continue,
            }
        }
        aggregate.include(resource.kind(), Node::Resource(resource));
    }
    for edge in edges {
        let Some((&from, &to)) = nodes.get(edge.from).zip(nodes.get(edge.to)) else {
            continue;
        };
        aggregate.observe(
            &(from.kind(), edge.relation, to.kind()),
            edge.source,
            (Node::Resource(from), Node::Resource(to)),
        );
    }
    aggregate.finish(coverage)
}

pub fn memberships<'a, R: Resource>(
    resources: &'a [R],
    query: &str,
    limits: Limits,
    per_relation: usize,
) -> Topology<Node<'a, R>> {
    let projection = tags::project(resources, query, limits);
    let mut hubs = BTreeMap::new();
    let mut aggregate = Aggregate::new(per_relation);
    for node in projection.nodes {
        match node {
            Node::Resource(resource) => {
                aggregate.include(resource.kind(), Node::Resource(resource));
            }
            Node::Hub(tag) => {
                hubs.insert(tag, tag.kind());
            }
        }
    }
    for membership in projection.memberships {
        let tag = membership.tag;
        let Some(target) = hubs.get(&tag) else {
            continue;
        };
        let resource = membership.resource;
        aggregate.include(target, Node::Resource(resource));
        aggregate.observe(
            &(resource.kind(), HAS_TAG, target),
            TAG_SOURCE,
            (Node::Resource(resource), Node::Hub(tag)),
        );
    }
    aggregate.finish(projection.coverage)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Resource(usize),
    Tag,
}

#[derive(Clone, Copy, Debug)]
pub enum Browse<'a> {
    Kind(&'a str),
    Linked { center: &'a str, kind: &'a str },
    Relation(&'a KindRelation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub source: usize,
    pub destination: Option<usize>,
}

impl Entry {
    const fn resource(source: usize) -> Self {
        Self {
            source,
            destination: None,
        }
    }

    const fn pair((from, to): &(Endpoint, Endpoint)) -> Option<Self> {
        let Endpoint::Resource(source) = *from else {
            return None;
        };
        let destination = match *to {
            Endpoint::Resource(index) => Some(index),
            Endpoint::Tag => None,
        };
        Some(Self {
            source,
            destination,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EntryPage {
    pub total: usize,
    pub entries: Vec<Entry>,
}

type LinkIndex = BTreeMap<String, BTreeMap<String, Vec<usize>>>;

#[derive(Default, Debug)]
pub struct Directory {
    members: BTreeMap<String, Vec<Endpoint>>,
    relations: Vec<RelationSample<Endpoint>>,
    links: LinkIndex,
}

fn index_links(relations: &[RelationSample<Endpoint>]) -> LinkIndex {
    let mut links = LinkIndex::new();
    for group in relations {
        if group.from_kind == group.to_kind {
            continue;
        }
        for (center, other, direction) in [
            (&group.from_kind, &group.to_kind, Direction::Destinations),
            (&group.to_kind, &group.from_kind, Direction::Sources),
        ] {
            let mut peers = group
                .pairs
                .iter()
                .filter_map(|(from, to)| {
                    let endpoint = match direction {
                        Direction::Sources => from,
                        Direction::Destinations => to,
                    };
                    match endpoint {
                        Endpoint::Resource(index) => Some(*index),
                        Endpoint::Tag => None,
                    }
                })
                .peekable();
            if peers.peek().is_some() {
                links
                    .entry(center.clone())
                    .or_default()
                    .entry(other.clone())
                    .or_default()
                    .extend(peers);
            }
        }
    }
    for rows in links.values_mut().flat_map(BTreeMap::values_mut) {
        rows.sort_unstable();
        rows.dedup();
    }
    links
}

#[derive(Clone, Copy)]
enum Direction {
    Sources,
    Destinations,
}

const fn resource(endpoint: &Endpoint) -> Option<Entry> {
    match *endpoint {
        Endpoint::Resource(index) => Some(Entry::resource(index)),
        Endpoint::Tag => None,
    }
}

impl Directory {
    pub fn browse(&self, selection: Browse<'_>, matches: impl Fn(usize) -> bool) -> Vec<Entry> {
        let include =
            |entry: &Entry| matches(entry.source) || entry.destination.is_some_and(&matches);
        match selection {
            Browse::Kind(kind) => self
                .members(kind)
                .iter()
                .filter_map(resource)
                .filter(include)
                .collect(),
            Browse::Linked { center, kind } => self
                .linked(center, kind)
                .iter()
                .copied()
                .map(Entry::resource)
                .filter(include)
                .collect(),
            Browse::Relation(relation) => self
                .pairs(relation)
                .iter()
                .filter_map(Entry::pair)
                .filter(include)
                .collect(),
        }
    }

    pub fn page(&self, selection: Browse<'_>, requested: usize, size: NonZeroUsize) -> EntryPage {
        let page = |total| crate::neighborhood::page(total, requested, size).range;
        match selection {
            Browse::Kind(kind) => {
                let entries = self.members(kind);
                EntryPage {
                    total: entries.len(),
                    entries: entries
                        .get(page(entries.len()))
                        .unwrap_or_default()
                        .iter()
                        .filter_map(resource)
                        .collect(),
                }
            }
            Browse::Linked { center, kind } => {
                let entries = self.linked(center, kind);
                EntryPage {
                    total: entries.len(),
                    entries: entries
                        .get(page(entries.len()))
                        .unwrap_or_default()
                        .iter()
                        .copied()
                        .map(Entry::resource)
                        .collect(),
                }
            }
            Browse::Relation(relation) => {
                let entries = self.pairs(relation);
                EntryPage {
                    total: entries.len(),
                    entries: entries
                        .get(page(entries.len()))
                        .unwrap_or_default()
                        .iter()
                        .filter_map(Entry::pair)
                        .collect(),
                }
            }
        }
    }

    pub fn linked(&self, center: &str, kind: &str) -> &[usize] {
        self.links
            .get(center)
            .and_then(|links| links.get(kind))
            .map_or(&[], Vec::as_slice)
    }

    pub fn members(&self, kind: &str) -> &[Endpoint] {
        self.members.get(kind).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn pairs(&self, relation: &KindRelation) -> &[(Endpoint, Endpoint)] {
        self.relations
            .iter()
            .find(|group| {
                group.from_kind == relation.from_kind
                    && group.relation == relation.relation
                    && group.to_kind == relation.to_kind
            })
            .map_or(&[], |group| group.pairs.as_slice())
    }

    pub fn dependencies<'a, R: Resource>(
        resources: &'a [R],
        edges: impl IntoIterator<Item = Dependency<'a>>,
        coverage: Coverage,
    ) -> (OntologyModel, Self) {
        let indexed = index(resources);
        Self::from_projection(dependencies(&indexed, edges, coverage, usize::MAX))
    }

    pub fn memberships<R: Resource>(
        resources: &[R],
        query: &str,
        limits: Limits,
    ) -> (OntologyModel, Self) {
        let indexed = index(resources);
        Self::from_projection(memberships(&indexed, query, limits, usize::MAX))
    }

    fn from_projection<R>(graph: Topology<Node<'_, Indexed<'_, R>>>) -> (OntologyModel, Self) {
        let inner_graph = graph.map_nodes(|node| match node {
            Node::Resource(row) => Endpoint::Resource(row.index),
            Node::Hub(_) => Endpoint::Tag,
        });
        let links = index_links(&inner_graph.samples);
        (
            inner_graph.model,
            Self {
                members: inner_graph.members,
                relations: inner_graph.samples,
                links,
            },
        )
    }
}

struct Indexed<'a, R> {
    index: usize,
    row: &'a R,
}

fn index<R>(rows: &[R]) -> Vec<Indexed<'_, R>> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| Indexed { index, row })
        .collect()
}

impl<R: Resource> TaggedResource for Indexed<'_, R> {
    fn resource_key(&self) -> &str {
        self.row.resource_key()
    }
    fn coverage(&self) -> Coverage {
        self.row.coverage()
    }
    fn tags(&self) -> impl Iterator<Item = tags::TagPair<'_>> {
        self.row.tags()
    }
}

impl<R: Resource> Resource for Indexed<'_, R> {
    fn kind(&self) -> &str {
        self.row.kind()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod invariant_tests;
