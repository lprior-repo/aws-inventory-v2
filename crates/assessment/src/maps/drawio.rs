#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::budget::{BudgetError, BudgetInput, BudgetLimits, BudgetResource, estimate_budget};
use super::graph::{CanonicalGraph, GraphPublication, MAX_GRAPH_EDGES, MAX_GRAPH_NODES};
use super::layout::LayoutError;
use super::scene::{ExportScene, SceneNode, SceneRoute, prepare_scene};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

pub const MAX_DRAWIO_LABEL_BYTES: usize = 1_048_576;
pub const MAX_DRAWIO_OUTPUT_BYTES: usize = 8_388_608;

#[path = "drawio/decision.rs"]
pub(crate) mod decision;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RenderLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_label_bytes: usize,
    pub max_output_bytes: usize,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            max_nodes: MAX_GRAPH_NODES,
            max_edges: MAX_GRAPH_EDGES,
            max_label_bytes: MAX_DRAWIO_LABEL_BYTES,
            max_output_bytes: MAX_DRAWIO_OUTPUT_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
pub enum RenderError {
    #[cfg_attr(not(inventory_verus), error("draw.io layout rejected: {0}"))]
    Layout(#[cfg_attr(not(inventory_verus), source)] LayoutError),
    #[cfg_attr(
        not(inventory_verus),
        error("draw.io output contains an XML-invalid character")
    )]
    InvalidXmlCharacter,
    #[cfg_attr(not(inventory_verus), error("draw.io render allocation failed"))]
    Allocation,
    #[cfg_attr(not(inventory_verus), error("draw.io render budget rejected: {0}"))]
    Budget(#[cfg_attr(not(inventory_verus), source)] BudgetError),
    #[cfg_attr(
        not(inventory_verus),
        error("draw.io output requires {estimate} bytes; limit is {limit}")
    )]
    OutputLimitExceeded { estimate: usize, limit: usize },
}

fn identity_fields(key: &ResourceKey) -> [&str; 4] {
    [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
}

#[cfg_attr(flux, flux::sig(fn(value: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
fn valid_xml_characters(value: &str) -> bool {
    value
        .chars()
        .all(|character| decision::xml_character_admitted(u32::from(character)))
}

#[cfg_attr(flux, flux::sig(fn(total: &mut usize, value: &str, limit: usize) -> Result<(), RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
fn add_label_bytes(total: &mut usize, value: &str, limit: usize) -> Result<(), RenderError> {
    if !valid_xml_characters(value) {
        return Err(RenderError::InvalidXmlCharacter);
    }
    *total = decision::checked_label_total(*total, value.len())
        .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    if *total > limit {
        return Err(RenderError::Budget(BudgetError::LimitExceeded {
            resource: BudgetResource::Labels,
            estimate: *total,
            limit,
        }));
    }
    Ok(())
}

#[cfg_attr(flux, flux::sig(fn(graph: &CanonicalGraph<'_>, limit: usize) -> Result<usize, RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
fn label_bytes(graph: &CanonicalGraph<'_>, limit: usize) -> Result<usize, RenderError> {
    let mut total = 0usize;
    for node in graph.nodes() {
        for field in identity_fields(node) {
            add_label_bytes(&mut total, field, limit)?;
        }
    }
    for edge in graph.edges() {
        add_label_bytes(&mut total, edge.relation(), limit)?;
        if edge.resolution() != ResolutionStatus::VerifiedResolved {
            for field in target_fields(edge) {
                add_label_bytes(&mut total, field, limit)?;
            }
        }
        if let Resolution::Ambiguous(candidates) = edge.claimed_resolution() {
            for candidate in candidates.iter() {
                for field in endpoint_fields(*candidate) {
                    add_label_bytes(&mut total, field, limit)?;
                }
            }
        }
        let evidence_keys = edge.evidence_keys();
        if !decision::evidence_count_admitted(evidence_keys.len()) {
            return Err(RenderError::Budget(BudgetError::ArithmeticOverflow));
        }
        for key in evidence_keys {
            add_label_bytes(&mut total, key, limit)?;
        }
    }
    Ok(total)
}

fn budget_limits(limits: RenderLimits) -> BudgetLimits {
    BudgetLimits {
        max_nodes: limits.max_nodes,
        max_edges: limits.max_edges,
        max_labels: limits.max_label_bytes,
        max_output_items: MAX_DRAWIO_OUTPUT_BYTES,
    }
}

fn target_fields<'a>(edge: &ReferenceOutcome<'a>) -> [&'a str; 4] {
    let target = edge.target();
    [
        target.account(),
        target.region(),
        target.kind(),
        target.value(),
    ]
}
fn endpoint_fields(endpoint: Endpoint<'_>) -> [&str; 4] {
    [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ]
}
fn stable_hash_text(hash: &mut Sha256, value: &str) -> Result<(), RenderError> {
    let length = u64::try_from(value.len())
        .map_err(|_| RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    hash.update(length.to_be_bytes());
    hash.update(value.as_bytes());
    Ok(())
}

fn stable_hash_sequence(hash: &mut Sha256, count: usize) -> Result<(), RenderError> {
    let count =
        u64::try_from(count).map_err(|_| RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    hash.update(count.to_be_bytes());
    Ok(())
}

fn stable_hash_endpoint(hash: &mut Sha256, endpoint: Endpoint<'_>) -> Result<(), RenderError> {
    for field in endpoint_fields(endpoint) {
        stable_hash_text(hash, field)?;
    }
    Ok(())
}

fn stable_hash_term(
    hash: &mut Sha256,
    mode: inventory_core::catalog::runtime::RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<(), RenderError> {
    let mode = match mode {
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields => 0,
        inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText => 1,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields => 2,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextRootText => 3,
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId => 4,
    };
    hash.update([mode]);
    stable_hash_sequence(hash, path.len())?;
    for field in path {
        hash.update(field.to_be_bytes());
    }
    stable_hash_text(hash, value)
}

fn stable_edge_digest(edge: &ReferenceOutcome<'_>) -> Result<[u8; 32], RenderError> {
    let mut hash = Sha256::new();
    hash.update(b"inventory-drawio-edge-v1");
    stable_hash_endpoint(&mut hash, edge.from())?;
    stable_hash_text(&mut hash, edge.relation())?;
    stable_hash_text(&mut hash, edge.provenance().as_str())?;
    let target = edge.target();
    for field in [target.account(), target.region(), target.kind()] {
        stable_hash_text(&mut hash, field)?;
    }
    stable_hash_term(&mut hash, target.mode(), target.path(), target.value())?;
    stable_hash_sequence(&mut hash, target.candidate_kinds().len())?;
    for kind in target.candidate_kinds() {
        stable_hash_text(&mut hash, kind)?;
    }
    stable_hash_sequence(&mut hash, target.components().len())?;
    for term in target.components() {
        stable_hash_term(&mut hash, term.mode(), term.path(), term.value())?;
    }
    match edge.claimed_resolution() {
        Resolution::Resolved(endpoint) => {
            hash.update([1]);
            stable_hash_endpoint(&mut hash, *endpoint)?;
        }
        Resolution::Ambiguous(candidates) => {
            hash.update([2]);
            stable_hash_sequence(&mut hash, candidates.len())?;
            for candidate in candidates.iter() {
                stable_hash_endpoint(&mut hash, *candidate)?;
            }
        }
        Resolution::Unresolved => {
            hash.update([0]);
        }
    }
    hash.update([match edge.resolution() {
        ResolutionStatus::Unresolved => 0,
        ResolutionStatus::UnverifiedClaim => 1,
        ResolutionStatus::VerifiedResolved => 2,
        ResolutionStatus::VerifiedAmbiguous => 3,
    }]);
    stable_hash_sequence(&mut hash, edge.evidence_keys().len())?;
    for key in edge.evidence_keys() {
        stable_hash_text(&mut hash, key)?;
    }
    let digest = hash.finalize();
    let mut result = [0u8; 32];
    result.copy_from_slice(&digest);
    Ok(result)
}

struct Counter {
    length: usize,
    overflowed: bool,
}

struct MeasuredWriter<'a, W> {
    output: &'a mut W,
    length: usize,
}

impl<W: std::fmt::Write> std::fmt::Write for MeasuredWriter<'_, W> {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        let length = self
            .length
            .checked_add(value.len())
            .ok_or(std::fmt::Error)?;
        self.output.write_str(value)?;
        self.length = length;
        Ok(())
    }
}

impl std::fmt::Write for Counter {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        match self.length.checked_add(value.len()) {
            Some(length) => {
                self.length = length;
                Ok(())
            }
            None => {
                self.overflowed = true;
                Err(std::fmt::Error)
            }
        }
    }
}

fn write_document(
    output: &mut impl std::fmt::Write,
    scene: &ExportScene<'_>,
) -> Result<(), RenderError> {
    output
        .write_str("<mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>")
        .map_err(|_| RenderError::Allocation)?;
    for node in scene.nodes() {
        write_node(output, node)?;
    }
    let mut previous_digest = None;
    let mut duplicate_id = 0usize;
    for route in scene.routes() {
        let digest = stable_edge_digest(route.edge())?;
        duplicate_id = if previous_digest == Some(digest) {
            duplicate_id
                .checked_add(1)
                .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?
        } else {
            0
        };
        write_edge(output, route, digest, duplicate_id)?;
        previous_digest = Some(digest);
    }
    output
        .write_str("</root></mxGraphModel>")
        .map_err(|_| RenderError::Allocation)
}

#[cfg_attr(flux, flux::sig(fn(fields: [&str; 4]) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
fn identity_fields_output_size(fields: [&str; 4]) -> Option<usize> {
    decision::identity_fields_size(fields)
}

fn write_identity_fields(
    output: &mut impl std::fmt::Write,
    prefix: &str,
    fields: [&str; 4],
) -> Result<(), RenderError> {
    let total_size = identity_fields_output_size(fields)
        .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    if total_size > MAX_DRAWIO_OUTPUT_BYTES {
        return Err(RenderError::OutputLimitExceeded {
            estimate: total_size,
            limit: MAX_DRAWIO_OUTPUT_BYTES,
        });
    }
    let mut measured = MeasuredWriter { output, length: 0 };
    measured
        .write_str(prefix)
        .map_err(|_| RenderError::Allocation)?;
    for field in fields {
        let component_size = decision::identity_component_size(field.len())
            .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
        let total_size =
            decision::checked_identity_end_from_component(measured.length, component_size)
                .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
        let component_size = total_size
            .checked_sub(measured.length)
            .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
        if !decision::output_admitted(total_size, MAX_DRAWIO_OUTPUT_BYTES) {
            return Err(RenderError::OutputLimitExceeded {
                estimate: total_size,
                limit: MAX_DRAWIO_OUTPUT_BYTES,
            });
        }
        let before = measured.length;
        for position in 0..decision::IDENTITY_LENGTH_DIGITS {
            let digit = decision::identity_length_hex_digit(field.len(), position)
                .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
            measured
                .write_char(char::from(digit))
                .map_err(|_| RenderError::Allocation)?;
        }
        measured
            .write_char(':')
            .map_err(|_| RenderError::Allocation)?;
        for byte in field.bytes() {
            let (high, low) = decision::hexadecimal_byte_digits(byte);
            measured
                .write_char(char::from(high))
                .map_err(|_| RenderError::Allocation)?;
            measured
                .write_char(char::from(low))
                .map_err(|_| RenderError::Allocation)?;
        }
        if measured
            .length
            .checked_sub(before)
            .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?
            != component_size
        {
            return Err(RenderError::Budget(BudgetError::ArithmeticOverflow));
        }
    }
    Ok(())
}

#[cfg_attr(flux, flux::sig(fn(output: &mut impl std::fmt::Write, prefix: &str, key: &ResourceKey) -> Result<(), RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
fn write_identity_id(
    output: &mut impl std::fmt::Write,
    prefix: &str,
    key: &ResourceKey,
) -> Result<(), RenderError> {
    write_identity_fields(output, prefix, identity_fields(key))
}

fn write_escaped(output: &mut impl std::fmt::Write, value: &str) -> Result<(), RenderError> {
    for character in value.chars() {
        let emission = decision::xml_character_emission(u32::from(character))
            .ok_or(RenderError::InvalidXmlCharacter)?;
        if let Some(escaped) = emission.entity {
            if escaped.len() != emission.byte_len {
                return Err(RenderError::Budget(BudgetError::ArithmeticOverflow));
            }
            output
                .write_str(escaped)
                .map_err(|_| RenderError::Allocation)?;
            continue;
        }
        if emission.kind != decision::XmlEscapeKind::Plain
            || character.len_utf8() != emission.byte_len
        {
            return Err(RenderError::Budget(BudgetError::ArithmeticOverflow));
        }
        output
            .write_char(character)
            .map_err(|_| RenderError::Allocation)?;
    }
    Ok(())
}

fn write_node(
    output: &mut impl std::fmt::Write,
    node: SceneNode<'_, '_>,
) -> Result<(), RenderError> {
    let identity = node.identity();
    let x = decision::coordinate(node.x(), decision::NODE_COLUMN_PITCH)
        .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    let y = decision::coordinate(node.y(), decision::NODE_ROW_PITCH)
        .ok_or(RenderError::Budget(BudgetError::ArithmeticOverflow))?;
    output
        .write_str("<mxCell id=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_identity_id(output, "n", identity)?;
    output
        .write_str("\" account=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_escaped(output, identity.account.as_str())?;
    output
        .write_str("\" region=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_escaped(output, identity.region.as_str())?;
    output
        .write_str("\" kind=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_escaped(output, identity.kind.as_str())?;
    output
        .write_str("\" value=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_escaped(output, identity.id.as_str())?;
    write!(output, "\" vertex=\"1\" parent=\"1\"><mxGeometry x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" as=\"geometry\"/></mxCell>", decision::NODE_PIXEL_WIDTH, decision::NODE_PIXEL_HEIGHT)
        .map_err(|_| RenderError::Allocation)
}

fn resolution_text(edge: &ReferenceOutcome<'_>) -> &'static str {
    match (edge.claimed_resolution(), edge.resolution()) {
        (Resolution::Resolved(_), ResolutionStatus::VerifiedResolved) => "verified-resolved",
        (Resolution::Resolved(_), _) => "unverified-resolved",
        (Resolution::Ambiguous(_), ResolutionStatus::VerifiedAmbiguous) => "verified-ambiguous",
        (Resolution::Ambiguous(_), _) => "unverified-ambiguous",
        (Resolution::Unresolved, _) => "unresolved",
    }
}
fn write_edge_endpoints(
    output: &mut impl std::fmt::Write,
    route: &SceneRoute<'_, '_>,
    source: &ResourceKey,
) -> Result<(), RenderError> {
    output
        .write_str("\" edge=\"1\" parent=\"1\" source=\"")
        .map_err(|_| RenderError::Allocation)?;
    let observed_target_fields = route
        .destination()
        .map(|target| identity_fields(target.node()));
    let endpoints =
        decision::directed_endpoints(Some(identity_fields(source)), observed_target_fields)
            .ok_or(RenderError::Layout(LayoutError::GraphRejected))?;
    write_identity_fields(output, "n", endpoints.source)?;
    if let Some(target_identity) = endpoints.target {
        output
            .write_str("\" target=\"")
            .map_err(|_| RenderError::Allocation)?;
        write_identity_fields(output, "n", target_identity)
    } else {
        output
            .write_str("\" targetAccount=\"")
            .map_err(|_| RenderError::Allocation)?;
        let fields = target_fields(route.edge());
        write_escaped(output, fields[0])?;
        output
            .write_str("\" targetRegion=\"")
            .map_err(|_| RenderError::Allocation)?;
        write_escaped(output, fields[1])?;
        output
            .write_str("\" targetKind=\"")
            .map_err(|_| RenderError::Allocation)?;
        write_escaped(output, fields[2])?;
        output
            .write_str("\" targetValue=\"")
            .map_err(|_| RenderError::Allocation)?;
        write_escaped(output, fields[3])?;
        Ok(())
    }
}

fn write_edge_candidates(
    output: &mut impl std::fmt::Write,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    if let Resolution::Ambiguous(candidates) = edge.claimed_resolution() {
        for (index, candidate) in candidates.iter().enumerate() {
            write!(output, " candidate{index}=\"").map_err(|_| RenderError::Allocation)?;
            write_identity_fields(output, "n", endpoint_fields(*candidate))?;
            output
                .write_char('"')
                .map_err(|_| RenderError::Allocation)?;
        }
    }
    Ok(())
}

fn write_edge(
    output: &mut impl std::fmt::Write,
    route: SceneRoute<'_, '_>,
    edge_digest: [u8; 32],
    duplicate_id: usize,
) -> Result<(), RenderError> {
    let Some(source) = route.source() else {
        return Err(RenderError::Layout(LayoutError::GraphRejected));
    };
    output
        .write_str("<mxCell id=\"e")
        .map_err(|_| RenderError::Allocation)?;
    for byte in &edge_digest {
        write!(output, "{byte:02x}").map_err(|_| RenderError::Allocation)?;
    }
    if duplicate_id > 0 {
        write!(output, "-{duplicate_id}").map_err(|_| RenderError::Allocation)?;
    }
    output
        .write_str("\" value=\"")
        .map_err(|_| RenderError::Allocation)?;
    write_escaped(output, route.edge().relation())?;
    write_edge_endpoints(output, &route, source.node())?;
    write!(
        output,
        "\" resolution=\"{}\" provenance=\"{}\"",
        resolution_text(route.edge()),
        route.edge().provenance().as_str()
    )
    .map_err(|_| RenderError::Allocation)?;
    write_edge_candidates(output, route.edge())?;
    for (index, key) in route.edge().evidence_keys().iter().enumerate() {
        write!(output, " evidenceKey{index}=\"").map_err(|_| RenderError::Allocation)?;
        write_escaped(output, key)?;
        output
            .write_char('"')
            .map_err(|_| RenderError::Allocation)?;
    }
    output
        .write_str("><mxGeometry relative=\"1\" as=\"geometry\"/></mxCell>")
        .map_err(|_| RenderError::Allocation)
}

#[cfg_attr(flux, flux::sig(fn(limits: RenderLimits) -> RenderLimits))]
#[cfg_attr(inventory_verus, verus_verify)]
fn admitted_limits(limits: RenderLimits) -> RenderLimits {
    RenderLimits {
        max_nodes: limits.max_nodes.min(MAX_GRAPH_NODES),
        max_edges: limits.max_edges.min(MAX_GRAPH_EDGES),
        max_label_bytes: limits.max_label_bytes.min(MAX_DRAWIO_LABEL_BYTES),
        max_output_bytes: limits.max_output_bytes.min(MAX_DRAWIO_OUTPUT_BYTES),
    }
}

#[cfg_attr(flux, flux::sig(fn(scene: &ExportScene<'_>, limits: RenderLimits) -> Result<String, RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
fn render_scene(scene: &ExportScene<'_>, limits: RenderLimits) -> Result<String, RenderError> {
    let mut counter = Counter {
        length: 0,
        overflowed: false,
    };
    if write_document(&mut counter, scene).is_err() {
        return if counter.overflowed {
            Err(RenderError::Budget(BudgetError::ArithmeticOverflow))
        } else {
            Err(RenderError::Allocation)
        };
    }
    if counter.length > MAX_DRAWIO_OUTPUT_BYTES {
        return Err(RenderError::OutputLimitExceeded {
            estimate: counter.length,
            limit: MAX_DRAWIO_OUTPUT_BYTES,
        });
    }
    if !decision::output_admitted(counter.length, limits.max_output_bytes) {
        return Err(RenderError::OutputLimitExceeded {
            estimate: counter.length,
            limit: limits.max_output_bytes,
        });
    }
    let mut output = String::new();
    output
        .try_reserve_exact(counter.length)
        .map_err(|_| RenderError::Allocation)?;
    write_document(&mut output, scene)?;
    if output.len() != counter.length {
        return Err(RenderError::Budget(BudgetError::ArithmeticOverflow));
    }
    Ok(output)
}

#[cfg_attr(flux, flux::sig(fn(graph: &CanonicalGraph<'_>, limits: RenderLimits) -> Result<String, RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(xml) => xml@.len() <= limits.max_output_bytes.min(MAX_DRAWIO_OUTPUT_BYTES),
        Err(RenderError::OutputLimitExceeded { estimate, limit }) => estimate > limit,
        Err(RenderError::Budget(_)) | Err(RenderError::Layout(_))
        | Err(RenderError::Allocation) | Err(RenderError::InvalidXmlCharacter) => true,
    },
))]
pub fn render_drawio(
    graph: &CanonicalGraph<'_>,
    limits: RenderLimits,
) -> Result<String, RenderError> {
    let limits = admitted_limits(limits);
    if graph.nodes().len() > limits.max_nodes {
        return Err(RenderError::Budget(BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate: graph.nodes().len(),
            limit: limits.max_nodes,
        }));
    }
    if graph.edges().len() > limits.max_edges {
        return Err(RenderError::Budget(BudgetError::LimitExceeded {
            resource: BudgetResource::Edges,
            estimate: graph.edges().len(),
            limit: limits.max_edges,
        }));
    }
    let labels = label_bytes(graph, limits.max_label_bytes)?;
    let scene = prepare_scene(graph).map_err(RenderError::Layout)?;
    estimate_budget(
        BudgetInput {
            nodes: scene.nodes().count(),
            edges: scene.routes().count(),
            labels,
        },
        budget_limits(limits),
    )
    .map_err(RenderError::Budget)?;
    render_scene(&scene, limits)
}

const _: () = {
    assert!(MAX_DRAWIO_LABEL_BYTES == 1_048_576);
    assert!(MAX_DRAWIO_OUTPUT_BYTES == 8_388_608);
};

#[cfg_attr(flux, flux::sig(fn(publication: &GraphPublication<'_>, limits: RenderLimits) -> Result<Option<String>, RenderError>))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn render_published_drawio(
    publication: &GraphPublication<'_>,
    limits: RenderLimits,
) -> Result<Option<String>, RenderError> {
    publication
        .get()
        .map(|graph| render_drawio(graph, limits))
        .transpose()
}
