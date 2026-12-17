//! Everything the estate map draws, derived once from an [`Estate`]: the
//! layout, per-dot labels, tips and colours, the services by size and the captions of
//! standalone service clusters. Painting only reads this.

use std::collections::HashMap;

use super::layout::{EstateLayout, MAX_ESTATE_NODES, fnv};
use super::tip::tip_text;
use crate::age::{now_ms, recently_changed};
use crate::data::{Estate, Row};

/// Muted service colours, most common service first; later services share
/// `OTHER`. Selection alone uses the saturated accent.
const PALETTE: [u32; 11] = [
    0x6f9fd8, 0xd2b06e, 0x6fbf9a, 0xd48c8c, 0xa696d4, 0x6fb5c2, 0xd4a072, 0x9ebd7d, 0xc69ab8,
    0x8e9ed6, 0xbcb27e,
];
pub const OTHER: u32 = 0x7d8696;

/// One service of the estate: its name, how many resources it holds and its dot colour.
/// Services are ranked by count, so a service's rank is its index.
#[derive(Clone, Debug, PartialEq)]
pub struct ServiceEntry {
    pub name: String,
    pub count: usize,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub text: String,
    pub x: f32,
    pub y: f32,
    /// The service rank the standalone cluster belongs to.
    pub rank: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstateModel {
    layout: EstateLayout,
    keys: Vec<String>,
    labels: Vec<String>,
    kinds: Vec<String>,
    tips: Vec<String>,
    colors: Vec<u32>,
    ranks: Vec<usize>,
    recent: Vec<bool>,
    index: HashMap<String, usize>,
    services: Vec<ServiceEntry>,
    captions: Vec<Caption>,
    fingerprint: u64,
}

/// `EC2` from `AWS::EC2::VPC`, `Bedrock` from `AWS::ApiOnly::Bedrock::Agent`;
/// the whole kind when it has no namespace.
pub fn service_of(kind: &str) -> &str {
    let mut parts = short_kind(kind).split("::");
    match (parts.next(), parts.next()) {
        (Some(service), Some(_)) if !service.is_empty() => service,
        _ => kind,
    }
}

/// `EC2::VPC` from `AWS::EC2::VPC` and `Bedrock::Agent` from
/// `AWS::ApiOnly::Bedrock::Agent`.
fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("AWS::ApiOnly::")
        .or_else(|| kind.strip_prefix("AWS::"))
        .unwrap_or(kind)
}

/// Identity of the drawn estate: every row's key, name and kind (labels and
/// colours come from them) and every edge's endpoints.
pub fn fingerprint(estate: &Estate) -> u64 {
    let nodes = estate.nodes.iter().map(|row| {
        fnv(row.key.as_bytes())
            ^ fnv(row.name.as_bytes()).rotate_left(23)
            ^ fnv(row.kind.as_bytes()).rotate_left(41)
    });
    let edges = estate
        .edges
        .iter()
        .map(|edge| fnv(edge.from.as_bytes()) ^ fnv(edge.to.as_bytes()).rotate_left(17));
    nodes.chain(edges).fold(fnv(&[]), |hash, item| {
        (hash ^ item).wrapping_mul(0x0100_0000_01b3)
    })
}

impl EstateModel {
    /// Model the first [`MAX_ESTATE_NODES`] rows; the layout reports the
    /// rest as not drawn, and nothing else (services, index, captions)
    /// counts them.
    pub fn build(estate: &Estate) -> Self {
        Self::build_with_fingerprint(estate, fingerprint(estate))
    }

    pub(super) fn build_with_fingerprint(estate: &Estate, fingerprint: u64) -> Self {
        let rows = estate
            .nodes
            .get(..MAX_ESTATE_NODES)
            .unwrap_or(&estate.nodes);
        let index: HashMap<String, usize> = rows
            .iter()
            .enumerate()
            .rev()
            .map(|(node, row)| (row.key.clone(), node))
            .collect();
        let (ranked, service_rank) = rank_services(rows);
        // Decided once per build, like the colours: rings do not follow the clock.
        let now = now_ms();
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        let edges: Vec<(usize, usize)> = estate
            .edges
            .iter()
            .filter_map(|edge| Some((*index.get(&edge.from)?, *index.get(&edge.to)?)))
            .collect();
        let layout =
            EstateLayout::compute_bounded(&keys, estate.nodes.len(), &service_rank, &edges);
        let captions = layout
            .groups()
            .iter()
            .filter_map(|group| {
                let rank = group.service?;
                let (name, _) = ranked.get(rank)?;
                Some(Caption {
                    text: format!("{name} · {}", group.size),
                    x: group.centre[0],
                    y: group.centre[1] + group.radius + 6.0,
                    rank,
                })
            })
            .collect();
        let labels: Vec<String> = rows.iter().map(label_of).collect();
        let kinds: Vec<String> = rows
            .iter()
            .map(|row| {
                let mut kind = String::new();
                crate::naming::write_friendly_kind(&row.kind, &mut kind);
                kind
            })
            .collect();
        let tips = rows
            .iter()
            .zip(labels.iter().zip(&kinds))
            .map(|(row, (label, kind))| tip_text(label, kind, &row.account, &row.region))
            .collect();
        Self {
            colors: service_rank.iter().map(|&rank| color_of(rank)).collect(),
            ranks: service_rank.clone(),
            recent: rows
                .iter()
                .map(|row| recently_changed(now, row.last_changed_ms))
                .collect(),
            services: ranked
                .iter()
                .enumerate()
                .map(|(rank, (name, count))| ServiceEntry {
                    name: name.clone(),
                    count: *count,
                    color: color_of(rank),
                })
                .collect(),
            captions,
            keys: rows.iter().map(|row| row.key.clone()).collect(),
            labels,
            kinds,
            tips,
            index,
            fingerprint,
            layout,
        }
    }

    pub fn layout(&self) -> &EstateLayout {
        &self.layout
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn key(&self, node: usize) -> Option<&str> {
        self.keys.get(node).map(String::as_str)
    }

    pub fn label(&self, node: usize) -> &str {
        self.labels.get(node).map_or("", String::as_str)
    }

    pub fn kind(&self, node: usize) -> &str {
        self.kinds.get(node).map_or("", String::as_str)
    }

    pub fn color(&self, node: usize) -> u32 {
        self.colors.get(node).copied().unwrap_or(OTHER)
    }

    /// Whether the node changed within a week when the model was built.
    pub fn recently_changed(&self, node: usize) -> bool {
        self.recent.get(node).copied().unwrap_or(false)
    }

    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.index.get(key).copied()
    }

    /// The hover tip's text for `node`: name, then friendly kind, account and region.
    pub fn tip(&self, node: usize) -> &str {
        self.tips.get(node).map_or("", String::as_str)
    }

    /// The service rank of `node`; `usize::MAX` for a node the model does not hold.
    pub fn rank(&self, node: usize) -> usize {
        self.ranks.get(node).copied().unwrap_or(usize::MAX)
    }

    /// Services by size; a service's rank is its index here.
    pub fn services(&self) -> &[ServiceEntry] {
        &self.services
    }

    /// The rank of the service called `name`, if the estate has one.
    pub fn rank_of_service(&self, name: &str) -> Option<usize> {
        self.services
            .iter()
            .position(|service| service.name == name)
    }

    pub fn captions(&self) -> &[Caption] {
        &self.captions
    }
}

/// The name a person calls the resource (`backstage-portal-task`, not its
/// task-definition ARN).
fn label_of(row: &crate::data::Row) -> String {
    crate::naming::short_name(&row.name, &row.id).to_owned()
}

fn color_of(rank: usize) -> u32 {
    PALETTE.get(rank).copied().unwrap_or(OTHER)
}

/// Each node's service. A flat API-only kind such as
/// `AWS::ApiOnly::Ec2SecurityGroupVpcAssociation` joins the namespaced service
/// it starts with (`EC2`, longest match, ignoring case) so it is not a lone
/// group; with no match it stands under its own short name.
fn node_services(rows: &[Row]) -> Vec<&str> {
    let mut known: Vec<&str> = rows
        .iter()
        .map(|row| service_of(&row.kind))
        .filter(|service| !service.contains("::"))
        .collect();
    known.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    known.dedup();
    rows.iter()
        .map(|row| {
            let service = service_of(&row.kind);
            if !service.contains("::") {
                return service;
            }
            let short = short_kind(service);
            known
                .iter()
                .copied()
                .find(|candidate| {
                    short
                        .get(..candidate.len())
                        .is_some_and(|head| head.eq_ignore_ascii_case(candidate))
                })
                .unwrap_or(short)
        })
        .collect()
}

/// Services by resource count (then name), and each node's service rank.
fn rank_services(rows: &[Row]) -> (Vec<(String, usize)>, Vec<usize>) {
    let services = node_services(rows);
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for service in &services {
        let count = counts.entry(service).or_insert(0);
        *count = count.saturating_add(1);
    }
    let mut ranked: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(name, count)| (name.to_owned(), count))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let rank: HashMap<&str, usize> = ranked
        .iter()
        .enumerate()
        .map(|(rank, (name, _))| (name.as_str(), rank))
        .collect();
    let service_rank = services
        .iter()
        .map(|service| rank.get(service).copied().unwrap_or(usize::MAX))
        .collect();
    (ranked, service_rank)
}
