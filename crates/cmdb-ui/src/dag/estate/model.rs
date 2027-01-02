use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::layout::{EstateLayout, MAX_ESTATE_NODES, fnv};
use super::tip::tip_text;
use crate::age::{now_ms, recently_changed};
use crate::data::{Estate, Row};
use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};
use inventory_deployment::EvidenceSource;

pub(super) const HUB_DEGREE: usize = 10;
const LABEL_CHARS: usize = 21;
const HUB_LABEL_CHARS: usize = 44;
const PALETTE: [u32; 11] = [
    0x6f9fd8, 0xd2b06e, 0x6fbf9a, 0xd48c8c, 0xa696d4, 0x6fb5c2, 0xd4a072, 0x9ebd7d, 0xc69ab8,
    0x8e9ed6, 0xbcb27e,
];
pub const OTHER: u32 = 0x7d8696;

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceEntry {
    pub name: String,
    pub count: usize,
    pub excluded: usize,
    pub unknown: usize,
    pub unreadable: usize,
    pub explanations: Vec<String>,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub rank: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstateModel {
    layout: EstateLayout,
    keys: Vec<String>,
    labels: Vec<String>,
    hub_labels: HashMap<usize, String>,
    kinds: Vec<String>,
    tips: Vec<String>,
    colors: Vec<u32>,
    ranks: Vec<usize>,
    recent: Vec<bool>,
    changed_at: Vec<Option<i64>>,
    index: HashMap<String, usize>,
    services: Vec<ServiceEntry>,
    captions: Vec<Caption>,
    missing_connections: usize,
    duplicate_nodes: usize,
    fingerprint: u64,
}

#[must_use]
pub fn service_of(kind: &str) -> &str {
    let mut parts = short_kind(kind).split("::");
    match (parts.next(), parts.next()) {
        (Some(service), Some(_)) if !service.is_empty() => service,
        _ => kind,
    }
}

fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("AWS::ApiOnly::")
        .or_else(|| kind.strip_prefix("AWS::"))
        .map_or(kind, |prefix_free| prefix_free)
}

pub fn fingerprint(estate: &Estate) -> u64 {
    let nodes = estate.nodes.iter().map(|row| {
        let tags = row.tags.iter().fold(0_u64, |hash, tag| {
            (hash ^ fnv(tag.key.as_bytes()) ^ fnv(tag.value.as_bytes()).rotate_left(19))
                .wrapping_mul(0x0100_0000_01b3)
        });
        let coverage = row.tag_observation.as_ref().map_or(0, |observation| {
            fnv(observation.coverage.as_str().as_bytes()) ^ fnv(&observation.observed_at_ms.to_le_bytes()).rotate_left(29)
        });
        fnv(row.key.as_bytes())
            ^ fnv(row.name.as_bytes()).rotate_left(23)
            ^ fnv(row.kind.as_bytes()).rotate_left(41)
            ^ fnv(row.id.as_bytes()).rotate_left(7)
            ^ fnv(row.account.as_bytes()).rotate_left(13)
            ^ fnv(row.region.as_bytes()).rotate_left(31)
            ^ row
                .last_changed_ms
                .map_or(0, |ms| fnv(&ms.to_le_bytes()))
                .rotate_left(53)
            ^ tags.rotate_left(37)
            ^ coverage.rotate_left(47)
    });
    let edges = estate
        .edges
        .iter()
        .map(|edge| fnv(edge.from.as_bytes()) ^ fnv(edge.to.as_bytes()).rotate_left(17));
    let records = estate.records.iter().map(record_fingerprint);
    nodes
        .chain(edges)
        .chain(records)
        .fold(fnv(&[]), |hash, item| {
            (hash ^ item).wrapping_mul(0x0100_0000_01b3)
        })
}

impl EstateModel {
    #[must_use]
    pub fn build(estate: &Estate) -> Self {
        Self::build_with_fingerprint(estate, fingerprint(estate))
    }

    pub(super) fn build_with_fingerprint(estate: &Estate, fingerprint: u64) -> Self {
        Self::build_with_fingerprint_at(estate, fingerprint, now_ms())
    }

    pub(super) fn build_with_fingerprint_at(estate: &Estate, fingerprint: u64, now: i64) -> Self {
        let truncated = estate
            .nodes
            .get(..MAX_ESTATE_NODES)
            .map_or(estate.nodes.as_slice(), |rows| rows);
        let mut seen: HashSet<&str> = HashSet::new();
        let rows: Vec<Row> = truncated
            .iter()
            .filter(|row| seen.insert(row.key.as_str()))
            .cloned()
            .collect();
        let duplicate_nodes = truncated.len().saturating_sub(rows.len());
        let index: HashMap<String, usize> = rows
            .iter()
            .enumerate()
            .map(|(node, row)| (row.key.clone(), node))
            .collect();
        let (ranked, service_rank) = rank_services(&rows, &estate.records);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        let edges: Vec<(usize, usize)> = estate
            .edges
            .iter()
            .filter_map(|edge| Some((*index.get(&edge.from)?, *index.get(&edge.to)?)))
            .collect();
        let layout =
            EstateLayout::compute_bounded(&keys, rows.len(), &service_rank, &edges);
        let missing_connections = estate.edges.len().saturating_sub(layout.edges().len());
        let captions = captions(&layout, &ranked);
        let labels: Vec<String> = rows.iter().map(label_of).collect();
        let hub_labels = hub_labels(&rows, &labels, &layout);
        let kinds = kinds(&rows);
        let tips = tips(&rows, &labels, &kinds);
        let services = services(&ranked);
        Self {
            colors: service_rank.iter().map(|&rank| color_of(rank)).collect(),
            ranks: service_rank,
            changed_at: rows.iter().map(|row| row.last_changed_ms).collect(),
            recent: rows
                .iter()
                .map(|row| recently_changed(now, row.last_changed_ms))
                .collect(),
            services,
            captions,
            missing_connections,
            duplicate_nodes,
            keys: rows.iter().map(|row| row.key.clone()).collect(),
            labels,
            hub_labels,
            kinds,
            tips,
            index,
            fingerprint,
            layout,
        }
    }
}

fn captions(layout: &EstateLayout, ranked: &[(String, ServiceTotals)]) -> Vec<Caption> {
    layout
        .groups()
        .iter()
        .filter_map(|group| {
            let rank = group.service?;
            let (name, _) = ranked.get(rank)?;
            Some(Caption {
                text: caption_text(name, group.size),
                x: group.centre[0],
                y: group.centre[1] + group.radius + 6.0,
                rank,
            })
        })
        .collect()
}

fn hub_labels(rows: &[Row], labels: &[String], layout: &EstateLayout) -> HashMap<usize, String> {
    rows.iter()
        .zip(labels)
        .enumerate()
        .filter_map(|(node, (row, label))| {
            let degree = layout.degree(node);
            if degree < HUB_DEGREE {
                return None;
            }
            let unit = if row.kind == "AWS::Tags::SharedTag" {
                "resources"
            } else {
                "links"
            };
            let shown = crate::naming::grouped(u64::try_from(degree).unwrap_or(u64::MAX));
            Some((node, format!("{shown} {unit} · {label}")))
        })
        .collect()
}

fn kinds(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let mut kind = String::new();
            crate::naming::write_friendly_kind(&row.kind, &mut kind);
            kind
        })
        .collect()
}

fn tips(rows: &[Row], labels: &[String], kinds: &[String]) -> Vec<String> {
    rows.iter()
        .zip(labels.iter().zip(kinds))
        .map(|(row, (label, kind))| tip_text(label, kind, &row.account, &row.region))
        .collect()
}

fn services(ranked: &[(String, ServiceTotals)]) -> Vec<ServiceEntry> {
    ranked
        .iter()
        .enumerate()
        .map(|(rank, (name, totals))| ServiceEntry {
            name: name.clone(),
            count: totals.deployed,
            excluded: totals.excluded,
            unknown: totals.unknown,
            unreadable: totals.unreadable,
            explanations: totals.explanations.clone(),
            color: color_of(rank),
        })
        .collect()
}

impl EstateModel {
    pub(super) fn refresh_recent(&mut self, now: i64) {
        for (recent, changed_at) in self.recent.iter_mut().zip(&self.changed_at) {
            *recent = recently_changed(now, *changed_at);
        }
    }

    #[must_use]
    pub fn layout(&self) -> &EstateLayout {
        &self.layout
    }

    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn key(&self, node: usize) -> Option<&str> {
        self.keys.get(node).map(String::as_str)
    }

    pub fn label(&self, node: usize) -> &str {
        self.labels.get(node).map_or("", String::as_str)
    }

    pub(super) fn short_label(&self, node: usize) -> Cow<'_, str> {
        let longest = if self.layout.degree(node) >= HUB_DEGREE {
            HUB_LABEL_CHARS
        } else {
            LABEL_CHARS
        };
        crate::naming::elide_middle(self.map_label(node), longest)
    }

    pub(super) fn map_label(&self, node: usize) -> &str {
        self.hub_labels
            .get(&node)
            .map_or_else(|| self.label(node), String::as_str)
    }

    pub fn kind(&self, node: usize) -> &str {
        self.kinds.get(node).map_or("", String::as_str)
    }

    #[must_use]
    pub fn color(&self, node: usize) -> u32 {
        self.colors.get(node).copied().unwrap_or(OTHER)
    }

    #[must_use]
    pub fn recently_changed(&self, node: usize) -> bool {
        self.recent.get(node).copied().unwrap_or(false)
    }

    #[must_use]
    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.index.get(key).copied()
    }

    pub fn tip(&self, node: usize) -> &str {
        self.tips.get(node).map_or("", String::as_str)
    }

    #[must_use]
    pub fn rank(&self, node: usize) -> usize {
        self.ranks.get(node).copied().unwrap_or(usize::MAX)
    }

    #[must_use]
    pub fn services(&self) -> &[ServiceEntry] {
        &self.services
    }

    #[must_use]
    pub fn rank_of_service(&self, name: &str) -> Option<usize> {
        self.services
            .iter()
            .position(|service| service.name == name)
    }

    #[must_use]
    pub fn captions(&self) -> &[Caption] {
        &self.captions
    }

    #[must_use]
    pub const fn missing_connections(&self) -> usize {
        self.missing_connections
    }

    #[must_use]
    pub const fn duplicate_nodes(&self) -> usize {
        self.duplicate_nodes
    }

    #[must_use]
    pub fn largest_service_group(&self) -> Option<&super::layout::Group> {
        self.layout.largest_service_group()
    }
}

#[must_use]
pub fn caption_text(name: &str, size: usize) -> String {
    format!(
        "{name} standalone · {}",
        crate::naming::items(size, "resource", "resources")
    )
}

fn label_of(row: &crate::data::Row) -> String {
    super::tip::single_line(&crate::naming::short_name(&row.name, &row.id))
}

fn record_fingerprint(record: &inventory_assessment::evidence::estate::EstateRecord) -> u64 {
    identity_fingerprint(record)
        ^ disposition_code(record.disposition)
        ^ (reason_code(record.reason) << 8)
        ^ record.exclusion.map_or(0, |reason| fnv(reason.as_bytes()))
        ^ sources_fingerprint(record)
        ^ evidence_flags(record)
}

fn identity_fingerprint(record: &inventory_assessment::evidence::estate::EstateRecord) -> u64 {
    fnv(record.account.as_bytes())
        ^ fnv(record.region.as_bytes()).rotate_left(11)
        ^ fnv(record.kind.as_bytes()).rotate_left(23)
        ^ fnv(record.id.as_bytes()).rotate_left(37)
}

fn disposition_code(disposition: EstateDisposition) -> u64 {
    match disposition {
        EstateDisposition::Deployed => 1,
        EstateDisposition::Excluded => 2,
        EstateDisposition::Unknown => 3,
        EstateDisposition::Unreadable => 4,
    }
}

fn reason_code(reason: EstateReason) -> u64 {
    match reason {
        EstateReason::OwnerCreated => 1,
        EstateReason::DefaultVpc => 2,
        EstateReason::MainRouteTable => 3,
        EstateReason::MissingVpcEvidence => 4,
        EstateReason::MissingSecurityGroupEvidence => 5,
        EstateReason::MissingRoleEvidence => 6,
        EstateReason::MissingKmsAliasEvidence => 7,
        EstateReason::AmbiguousVpcEvidence => 8,
        EstateReason::IncompleteVpcEvidence => 9,
        EstateReason::IncompleteResource => 10,
        EstateReason::UnresolvedField => 11,
        EstateReason::NoDeploymentRule => 12,
        EstateReason::InvalidRecord => 13,
        EstateReason::IncompleteEvidence => 14,
        EstateReason::IdentityMismatch => 16,
        EstateReason::RuleExcluded => 15,
        EstateReason::MissingParentEvidence => 17,
    }
}

fn sources_fingerprint(record: &inventory_assessment::evidence::estate::EstateRecord) -> u64 {
    record
        .evidence
        .sources
        .iter()
        .map(identity_fingerprint_parts)
        .fold(0_u64, |hash, source| {
            hash.wrapping_mul(0x0100_0000_01b3) ^ source
        })
}

fn identity_fingerprint_parts(source: &EvidenceSource) -> u64 {
    fnv(source.account.as_bytes())
        ^ fnv(source.region.as_bytes()).rotate_left(11)
        ^ fnv(source.kind.as_bytes()).rotate_left(23)
        ^ fnv(source.id.as_bytes()).rotate_left(37)
}

fn evidence_flags(record: &inventory_assessment::evidence::estate::EstateRecord) -> u64 {
    let evidence = &record.evidence;
    flag(evidence.ambiguous, 41)
        ^ flag(evidence.missing, 42)
        ^ flag(evidence.default_vpc, 43)
        ^ flag(evidence.owner_created_vpc, 44)
        ^ flag(evidence.main_route_table, 45)
        ^ flag(evidence.incomplete_resource, 46)
        ^ flag(evidence.incomplete_vpc, 47)
        ^ flag(evidence.unresolved_field, 48)
}

const fn flag(enabled: bool, bit: u32) -> u64 {
    if enabled { 1 << bit } else { 0 }
}

fn color_of(rank: usize) -> u32 {
    PALETTE.get(rank).copied().unwrap_or(OTHER)
}

fn service_names<'a>(kind: &'a str) -> &'a str {
    service_of(kind)
}

#[derive(Default)]
struct ServiceTotals {
    deployed: usize,
    excluded: usize,
    unknown: usize,
    unreadable: usize,
    explanations: Vec<String>,
}

fn rank_services<'a>(
    rows: &'a [Row],
    records: &'a [inventory_assessment::evidence::estate::EstateRecord],
) -> (Vec<(String, ServiceTotals)>, Vec<usize>) {
    let mut known: Vec<&str> = rows
        .iter()
        .map(|row| row.kind.as_str())
        .chain(records.iter().map(|record| record.kind.as_str()))
        .map(service_of)
        .filter(|service| !service.contains("::"))
        .collect();
    known.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    known.dedup();
    let services: Vec<&str> = rows
        .iter()
        .map(|row| service_names(&row.kind))
        .collect();
    let mut totals: HashMap<&str, ServiceTotals> = HashMap::new();
    for service in &services {
        let inner_service = totals.entry(service).or_default();
        inner_service.deployed = inner_service.deployed.saturating_add(1);
    }
    for record in records {
        let service = totals
            .entry(service_names(&record.kind))
            .or_default();
        match record.disposition {
            EstateDisposition::Deployed => {}
            EstateDisposition::Excluded => service.excluded = service.excluded.saturating_add(1),
            EstateDisposition::Unknown => service.unknown = service.unknown.saturating_add(1),
            EstateDisposition::Unreadable => {
                service.unreadable = service.unreadable.saturating_add(1)
            }
        }
        if record.disposition != EstateDisposition::Deployed && service.explanations.len() < 5 {
            service.explanations.push(record_explanation(record));
        }
    }
    let mut ranked: Vec<(String, ServiceTotals)> = totals
        .into_iter()
        .map(|(name, item_totals)| (name.to_owned(), item_totals))
        .collect();
    ranked.sort_by(|a, b| b.1.deployed.cmp(&a.1.deployed).then_with(|| a.0.cmp(&b.0)));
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

fn record_explanation(record: &inventory_assessment::evidence::estate::EstateRecord) -> String {
    let disposition = match record.disposition {
        EstateDisposition::Excluded => "metadata",
        EstateDisposition::Unknown => "unknown",
        EstateDisposition::Unreadable => "unreadable",
        EstateDisposition::Deployed => "deployed",
    };
    let reason = match record.reason {
        inventory_assessment::evidence::estate::EstateReason::OwnerCreated => "owner-created",
        inventory_assessment::evidence::estate::EstateReason::DefaultVpc => "default VPC",
        inventory_assessment::evidence::estate::EstateReason::MainRouteTable => "main route table",
        inventory_assessment::evidence::estate::EstateReason::MissingVpcEvidence => {
            "missing VPC evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::MissingSecurityGroupEvidence => {
            "missing security-group evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::MissingRoleEvidence => {
            "missing role evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::MissingKmsAliasEvidence => {
            "missing KMS alias evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::AmbiguousVpcEvidence => {
            "ambiguous VPC evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::IncompleteVpcEvidence => {
            "incomplete VPC evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::IncompleteResource => {
            "incomplete resource"
        }
        inventory_assessment::evidence::estate::EstateReason::UnresolvedField => "unresolved field",
        inventory_assessment::evidence::estate::EstateReason::NoDeploymentRule => {
            "no deployment rule"
        }
        inventory_assessment::evidence::estate::EstateReason::InvalidRecord => "invalid record",
        inventory_assessment::evidence::estate::EstateReason::IncompleteEvidence => {
            "incomplete evidence"
        }
        inventory_assessment::evidence::estate::EstateReason::IdentityMismatch => {
            "linked identity mismatch"
        }
        inventory_assessment::evidence::estate::EstateReason::RuleExcluded => {
            "not a separate deployment"
        }
        inventory_assessment::evidence::estate::EstateReason::MissingParentEvidence => {
            "parent resource not found"
        }
    };
    let exclusion = record
        .exclusion
        .map_or_else(String::new, |reason| format!(" · {reason}"));
    let sources = record
        .evidence
        .sources
        .iter()
        .map(|source| {
            format!(
                "{} {} ({}/{})",
                source.kind, source.id, source.account, source.region
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    if sources.is_empty() {
        format!(
            "{} {}: {} ({reason}{exclusion})",
            record.kind, record.id, disposition
        )
    } else {
        format!(
            "{} {}: {} ({reason}{exclusion}) · evidence: {sources}",
            record.kind, record.id, disposition
        )
    }
}
