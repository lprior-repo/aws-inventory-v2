use super::{keyed, replace_edges};
use crate::encoding::{Query, digest, identifier, quote};
use crate::{EdgeRow, GraphError, MAX_EDGES, MAX_QUERY_BYTES, NodeKey};
use inventory_core::inventory::Relation;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Flow {
    Incoming,
    Outgoing,
}

impl Flow {
    fn peer(self, edge: &EdgeRow) -> &NodeKey {
        match self {
            Self::Incoming => &edge.from,
            Self::Outgoing => &edge.to,
        }
    }

    fn endpoints(self) -> (&'static str, &'static str) {
        match self {
            Self::Incoming => ("peer", "owner"),
            Self::Outgoing => ("owner", "peer"),
        }
    }
}

pub(crate) struct Replacement<'a> {
    owner: &'a NodeKey,
    groups: BTreeMap<(Relation, Flow), Query>,
    remaining: usize,
    pages: usize,
    count: usize,
}

impl<'a> Replacement<'a> {
    pub(crate) fn new(owner: &'a NodeKey) -> Self {
        Self {
            owner,
            groups: BTreeMap::new(),
            remaining: MAX_QUERY_BYTES,
            pages: 0,
            count: 0,
        }
    }

    pub(crate) fn stage(mut self, edges: &[EdgeRow]) -> Result<Self, GraphError> {
        if edges.len() > MAX_EDGES || self.pages >= MAX_QUERY_BYTES / 64 {
            return Err(GraphError::Limits);
        }
        self.pages = self.pages.saturating_add(1);
        self.count = self
            .count
            .checked_add(edges.len())
            .ok_or(GraphError::Limits)?;
        for edge in edges {
            let flow = if &edge.from == self.owner {
                Flow::Outgoing
            } else if &edge.to == self.owner {
                Flow::Incoming
            } else {
                return Err(GraphError::UnrelatedEdge);
            };
            let row = format!(
                "['{}',{}]",
                digest(flow.peer(edge))?,
                quote(edge.provenance.as_str())?
            );
            let rows = self.groups.entry((edge.relation.clone(), flow));
            let separator = if matches!(rows, std::collections::btree_map::Entry::Occupied(_)) {
                ","
            } else {
                ""
            };
            self.remaining = self
                .remaining
                .checked_sub(row.len().saturating_add(separator.len()))
                .ok_or(GraphError::QueryTooLarge)?;
            let group = rows.or_insert_with(Query::new);
            group.push(separator)?;
            group.push(&row)?;
        }
        Ok(self)
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    pub(crate) fn finish(self) -> Result<String, GraphError> {
        if self.groups.is_empty() {
            return replace_edges(self.owner, &[]);
        }
        let mut query = keyed(self.owner)?;
        let mut body = Query::new();
        body.push(" MATCH (owner:Resource {key:$key}) WITH owner,0 AS expected,0 AS found")?;
        for i in 0..self.groups.len() {
            body.push(&format!(" UNWIND $rows{i} AS row OPTIONAL MATCH (peer:Resource {{key:row[0]}}) WITH owner,expected+count(row) AS expected,found+count(peer) AS found"))?;
        }
        body.push(" OPTIONAL MATCH (owner)-[old]-(other:Resource) FOREACH (_ IN CASE WHEN expected=found AND old IS NOT NULL THEN [1] ELSE [] END | DELETE old) WITH DISTINCT owner,expected,found")?;
        for (i, ((relation, flow), rows)) in self.groups.into_iter().enumerate() {
            query.parameter(&format!("label{i}"), Some(relation.as_str()))?;
            query.push(&format!(" rows{i}=["))?;
            query.push(&rows.finish())?;
            query.push("]")?;
            let label = identifier(relation.as_str())?;
            let (from, to) = flow.endpoints();
            body.push(&format!(" UNWIND $rows{i} AS row OPTIONAL MATCH (peer:Resource {{key:row[0]}}) FOREACH (_ IN CASE WHEN expected=found AND peer IS NOT NULL THEN [1] ELSE [] END | MERGE ({from})-[:{label} {{relation:$label{i},provenance:row[1]}}]->({to})) WITH DISTINCT owner,expected,found"))?;
        }
        query.push(&body.finish())?;
        query.push(" RETURN owner.key,expected,found")?;
        Ok(query.finish())
    }
}
