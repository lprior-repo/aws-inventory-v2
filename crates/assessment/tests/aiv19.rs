use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::maps::svg::{
    MAX_SVG_EDGES, MAX_SVG_LABEL_BYTES, MAX_SVG_NODES, MAX_SVG_OUTPUT_BYTES, RenderError,
    RenderLimits, render_svg,
};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
#[path = "ais05/support.rs"]
mod svg_test_support;

use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use xmlparser::{ElementEnd, Token, Tokenizer};

const KINDS: &[&str] = &["aws::ec2::instance"];

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    Endpoint::new("123456789012", "us-east-1", "aws::ec2::instance", id)
}

fn route_for<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
    resolved: bool,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    if resolved {
        edge(source, target, relation)
    } else {
        Ok(unresolved(source, target, relation)?)
    }
}
fn edge<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let from = endpoint(source)?;
    let to = endpoint(target)?;
    let reference = Reference::new(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        RelationTargetMode::SelectedFields,
        &[101],
        target,
        KINDS,
    )?;
    Ok(svg_test_support::resolved_outcome_for(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference,
        to,
        &["evidence-a", "evidence<&>key"],
    )?)
}

fn unresolved<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        endpoint(source)?,
        relation,
        EdgeSource::Model,
        Reference::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            RelationTargetMode::SelectedRootText,
            &[],
            target,
            KINDS,
        )?,
        &["unresolved<&>-evidence"],
    )
}

fn finding(period: u64) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
        123_456 + period,
        901,
        AmountBasis::Incremental {
            usd_micros: 230_000,
        },
    )?;
    Finding::new(
        b"map<&>rule\"",
        b"v\"1",
        b"subject<&>\"",
        b"snapshot<&>",
        EvidenceReference::from_bytes(Sha256::digest(b"svg evidence").into()),
        period,
        envelope,
    )
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    evidence: &'a [Finding],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, GraphError> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence,
    })
}

fn renderable_svg() -> Result<String, Box<dyn std::error::Error>> {
    let nodes = [key("i-0123456789abcdef0")?, key("i-0fedcba9876543210")?];
    let edges = [edge(
        "i-0123456789abcdef0",
        "i-0fedcba9876543210",
        "contains",
    )?];
    let graph = graph(&nodes, &edges, &[], SnapshotCoverage::Complete)?;
    Ok(render_svg(&graph, RenderLimits::default())?)
}

fn collect_xml(xml: &str) -> Result<ParsedSvg, Box<dyn std::error::Error>> {
    let mut parsed = ParsedSvg::default();
    let mut stack: Vec<String> = Vec::new();
    let mut pending_element: Option<String> = None;
    for token in Tokenizer::from(xml) {
        collect_token(token?, &mut parsed, &mut stack, &mut pending_element)?;
    }
    if !parsed.root_seen
        || !parsed.root_closed
        || parsed.depth != 0
        || !stack.is_empty()
        || pending_element.is_some()
    {
        return Err("incomplete SVG document".into());
    }
    Ok(parsed)
}

fn collect_token(
    token: Token<'_>,
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    match token {
        Token::ElementStart { prefix, local, .. } => {
            start_element(prefix, local, parsed, pending_element)?
        }
        Token::Attribute {
            prefix,
            local,
            value,
            ..
        } => {
            let element = pending_element
                .as_deref()
                .ok_or("attribute outside an element start")?;
            let decoded = decode_xml_text(value.as_str())?;
            record_attribute(element, prefix.as_str(), local.as_str(), decoded, parsed)?;
        }
        Token::ElementEnd {
            end: ElementEnd::Open,
            ..
        } => open_element(parsed, stack, pending_element)?,
        Token::ElementEnd {
            end: ElementEnd::Empty,
            ..
        } => empty_element(parsed, stack, pending_element)?,
        Token::ElementEnd {
            end: ElementEnd::Close(prefix, local),
            ..
        } => close_element(prefix, local, parsed, stack)?,
        Token::Text { text } => record_text(text.as_str(), parsed, stack)?,
        Token::Cdata { text, .. } if parsed.current_text.is_some() => {
            parsed
                .current_text
                .as_mut()
                .ok_or("missing text accumulator")?
                .push_str(text.as_str());
        }
        Token::Declaration { .. } | Token::ProcessingInstruction { .. } | Token::Comment { .. }
            if parsed.depth == 0 && parsed.root_seen =>
        {
            return Err("trailing markup after SVG root".into());
        }
        Token::DtdStart { .. } | Token::EmptyDtd { .. } | Token::EntityDeclaration { .. } => {
            return Err("DTD is not permitted in SVG test input".into());
        }
        _ => {}
    }
    Ok(())
}

fn start_element(
    prefix: xmlparser::StrSpan<'_>,
    local: xmlparser::StrSpan<'_>,
    parsed: &mut ParsedSvg,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let name = qualified_name(prefix.as_str(), local.as_str());
    if parsed.depth == 0 && parsed.root_seen {
        return Err("multiple XML roots".into());
    }
    if parsed.depth == 0 {
        if name != "svg" || parsed.root_closed {
            return Err("expected exactly one unqualified svg root".into());
        }
        parsed.root_seen = true;
    }
    parsed.pending_attributes.clear();
    parsed.element_names.insert(name.clone());
    *pending_element = Some(name);
    Ok(())
}

fn qualified_name(prefix: &str, local: &str) -> String {
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}

fn record_attribute(
    element: &str,
    prefix: &str,
    local: &str,
    decoded: String,
    parsed: &mut ParsedSvg,
) -> Result<(), Box<dyn std::error::Error>> {
    if prefix.is_empty() && local == "id" && !parsed.ids.insert(decoded.clone()) {
        return Err("duplicate SVG element id".into());
    }
    let attribute_key = qualified_name(prefix, local);
    if parsed
        .pending_attributes
        .insert(attribute_key, decoded.clone())
        .is_some()
    {
        return Err("duplicate XML attribute".into());
    }
    if prefix.is_empty() {
        parsed
            .attributes
            .entry((element.to_owned(), local.to_owned()))
            .or_default()
            .push(decoded);
    }
    Ok(())
}

fn open_element(
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let element = pending_element.take().ok_or("element start missing")?;
    if matches!(element.as_str(), "title" | "desc" | "text") {
        parsed.current_text = Some(String::new());
        parsed.current_text_class = parsed.pending_attributes.get("class").cloned();
    }
    parsed.save_element_attributes()?;
    stack.push(element);
    parsed.depth = parsed.depth.checked_add(1).ok_or("SVG depth overflow")?;
    Ok(())
}

fn empty_element(
    parsed: &mut ParsedSvg,
    stack: &[String],
    pending_element: &mut Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let element = pending_element
        .take()
        .ok_or("empty element start missing")?;
    if stack.is_empty() && element != "svg" {
        return Err("non-SVG empty root element".into());
    }
    parsed.save_element_attributes()?;
    if element == "svg" && stack.is_empty() {
        parsed.root_closed = true;
    }
    Ok(())
}

fn close_element(
    prefix: xmlparser::StrSpan<'_>,
    local: xmlparser::StrSpan<'_>,
    parsed: &mut ParsedSvg,
    stack: &mut Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let closing = qualified_name(prefix.as_str(), local.as_str());
    let is_root = stack.len() == 1 && closing == "svg";
    if stack.pop().as_deref() != Some(closing.as_str()) {
        return Err("mismatched element close".into());
    }
    parsed.depth = parsed.depth.checked_sub(1).ok_or("SVG depth underflow")?;
    if is_root {
        parsed.root_closed = true;
    }
    if matches!(closing.as_str(), "title" | "desc" | "text") {
        if let Some(text) = parsed.current_text.take() {
            if parsed.current_text_class.as_deref() == Some("identity") {
                parsed.identity_texts.push(text.clone());
            }
            parsed.texts.push(text);
        }
        parsed.current_text_class = None;
    }
    Ok(())
}

fn record_text(
    text: &str,
    parsed: &mut ParsedSvg,
    stack: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    if !stack.is_empty() && parsed.current_text.is_some() {
        parsed
            .current_text
            .as_mut()
            .ok_or("missing text accumulator")?
            .push_str(&decode_xml_text(text)?);
    } else if stack.is_empty() && !text.trim().is_empty() {
        return Err("non-whitespace text outside document root".into());
    }
    Ok(())
}

fn decode_xml_text(text: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut stream = xmlparser::Stream::from(text);
    let mut decoded = String::new();
    while !stream.at_end() {
        if stream.curr_byte()? == b'&' {
            match stream.consume_reference()? {
                xmlparser::Reference::Char(character) => decoded.push(character),
                xmlparser::Reference::Entity(_) => return Err("unexpanded XML entity".into()),
            }
        } else {
            let character = text
                .get(stream.pos()..)
                .ok_or("invalid XML byte cursor")?
                .chars()
                .next()
                .ok_or("missing XML character")?;
            decoded.push(character);
            stream.advance(character.len_utf8());
        }
    }
    Ok(decoded)
}

#[derive(Default)]
struct ParsedSvg {
    ids: BTreeSet<String>,
    attributes: BTreeMap<(String, String), Vec<String>>,
    texts: Vec<String>,
    identity_texts: Vec<String>,
    current_text_class: Option<String>,
    root_seen: bool,
    root_closed: bool,
    depth: usize,
    current_text: Option<String>,
    pending_attributes: BTreeMap<String, String>,
    element_attributes: BTreeMap<String, BTreeMap<String, String>>,
    element_names: BTreeSet<String>,
}

impl ParsedSvg {
    fn save_element_attributes(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(id) = self.pending_attributes.get("id") {
            if self
                .element_attributes
                .insert(id.clone(), std::mem::take(&mut self.pending_attributes))
                .is_some()
            {
                return Err("duplicate element attribute record".into());
            }
        } else {
            self.pending_attributes.clear();
        }
        Ok(())
    }
}

#[test]
fn emits_every_canonical_relationship_and_only_verified_resource_links()
-> Result<(), Box<dyn std::error::Error>> {
    let keys = [key("node-0")?, key("node-1")?, key("node-2")?];
    let routes = [
        route_for("node-0", "node-1", "verified", true)?,
        route_for("node-0", "missing-0", "unresolved", false)?,
        route_for("node-1", "missing-1", "claim", false)?,
        route_for("node-2", "node-0", "reverse", true)?,
    ];
    let graph = graph(&keys, &routes, &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let rendered = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .count();
    assert_eq!(rendered, routes.len());
    assert!(
        parsed
            .element_attributes
            .values()
            .filter(|attributes| attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge ")))
            .all(|attributes| attributes
                .get("data-change")
                .is_some_and(|change| change == "unknown"))
    );
    let expected_routes = BTreeSet::from([
        (
            "node-0",
            "node-1",
            "verified",
            "verified resolved",
            "resource",
        ),
        (
            "node-0",
            "missing-0",
            "unresolved",
            "unresolved",
            "reference",
        ),
        ("node-1", "missing-1", "claim", "unresolved", "reference"),
        (
            "node-2",
            "node-0",
            "reverse",
            "verified resolved",
            "resource",
        ),
    ]);
    let actual_routes: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|(_, attributes)| {
            (
                attributes
                    .get("data-source-id")
                    .map(String::as_str)
                    .unwrap_or_default(),
                attributes
                    .get("data-target-value")
                    .map(String::as_str)
                    .unwrap_or_default(),
                attributes
                    .get("data-relation")
                    .map(String::as_str)
                    .unwrap_or_default(),
                attributes
                    .get("data-status")
                    .map(String::as_str)
                    .unwrap_or_default(),
                attributes
                    .get("data-target-kind")
                    .map(String::as_str)
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual_routes, expected_routes);
    let linked = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
                && attributes
                    .get("data-target-kind")
                    .is_some_and(|kind| kind == "resource")
        })
        .count();
    let referenced = rendered - linked;
    assert_eq!(linked, 2);
    assert_eq!(referenced, 2);
    Ok(())
}

#[test]
fn preflight_svg_dimensions_match_the_rendered_root() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source<&>")?, key("destination")?];
    let edges = [
        edge("source<&>", "destination", "links")?,
        unresolved("source<&>", "outside", "claims")?,
    ];
    let evidence = [finding(17)?];
    let graph = graph(&nodes, &edges, &evidence, SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let dimensions =
        inventory_assessment::maps::svg::preflight_svg_dimensions(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let view_box = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .ok_or("missing preflight SVG viewBox")?;
    let values = view_box.split_whitespace().collect::<Vec<_>>();
    assert_eq!(
        values.get(2).and_then(|width| width.parse::<usize>().ok()),
        Some(dimensions.0)
    );
    assert_eq!(
        values
            .get(3)
            .and_then(|height| height.parse::<usize>().ok()),
        Some(dimensions.1)
    );
    Ok(())
}

#[test]
fn svg_is_stable_self_contained_and_preserves_typed_map_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("node-b<&\"'")?, key("node-a")?, key("\"><script>&")?];
    let edges = [
        edge("node-a", "node-b<&\"'", "owns")?,
        unresolved("node-b<&\"'", "not-in-snapshot<&>", "claims")?,
    ];
    let evidence = [finding(9)?];
    let canonical_graph = graph(&nodes, &edges, &evidence, SnapshotCoverage::Complete)?;
    let first = render_svg(&canonical_graph, RenderLimits::default())?;
    let second = render_svg(&canonical_graph, RenderLimits::default())?;
    let reordered_nodes = [key("\"><script>&")?, key("node-a")?, key("node-b<&\"'")?];
    let reordered_edges = [
        unresolved("node-b<&\"'", "not-in-snapshot<&>", "claims")?,
        edge("node-a", "node-b<&\"'", "owns")?,
    ];
    let reordered_graph = graph(
        &reordered_nodes,
        &reordered_edges,
        &evidence,
        SnapshotCoverage::Complete,
    )?;
    assert_eq!(first, second);
    assert_eq!(
        first,
        render_svg(&reordered_graph, RenderLimits::default())?
    );
    let representative = renderable_svg()?;
    assert!(representative.starts_with("<?xml version=\"1.0\""));
    assert!(!representative.contains("<script"));
    assert!(first.starts_with(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\""
    ));
    assert!(!first.contains("<script"));
    let parsed = collect_xml(&first)?;
    let view_box = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .ok_or("missing viewBox")?;
    let measured = view_box.split_whitespace().skip(2).collect::<Vec<_>>();
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "width".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        measured.first().copied()
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "height".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        measured.get(1).copied()
    );
    assert!(!parsed.element_names.contains("script"));
    let expected_nodes = BTreeSet::from([
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "node-a".to_owned(),
        ),
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "node-b<&\"'".to_owned(),
        ),
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "\"><script>&".to_owned(),
        ),
    ]);
    let actual_nodes: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .map(|(_, attributes)| {
            (
                attributes.get("data-account").cloned().unwrap_or_default(),
                attributes.get("data-region").cloned().unwrap_or_default(),
                attributes.get("data-kind").cloned().unwrap_or_default(),
                attributes
                    .get("data-resource-id")
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual_nodes, expected_nodes);
    assert!(
        parsed
            .element_attributes
            .values()
            .filter(|attributes| attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node ")))
            .all(|attributes| attributes
                .get("data-change")
                .is_some_and(|change| change == "unknown"))
    );
    let expected_edges = BTreeSet::from([
        (
            "node-a".to_owned(),
            "node-b<&\"'".to_owned(),
            "owns".to_owned(),
            "verified resolved".to_owned(),
            "resource".to_owned(),
        ),
        (
            "node-b<&\"'".to_owned(),
            "not-in-snapshot<&>".to_owned(),
            "claims".to_owned(),
            "unresolved".to_owned(),
            "reference".to_owned(),
        ),
    ]);
    let actual_edges: BTreeSet<_> = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|attributes| {
            (
                attributes
                    .get("data-source-id")
                    .cloned()
                    .unwrap_or_default(),
                attributes
                    .get("data-target-value")
                    .cloned()
                    .unwrap_or_default(),
                attributes.get("data-relation").cloned().unwrap_or_default(),
                attributes.get("data-status").cloned().unwrap_or_default(),
                attributes
                    .get("data-target-kind")
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual_edges, expected_edges);
    for attributes in parsed.element_attributes.values().filter(|attributes| {
        attributes
            .get("class")
            .is_some_and(|class| class.starts_with("edge "))
    }) {
        let target = attributes
            .get("data-target-value")
            .map(String::as_str)
            .unwrap_or_default();
        assert!(parsed.texts.iter().any(|text| text.contains(target)));
    }
    let expected_resource_ids: BTreeSet<_> =
        expected_nodes.iter().map(|node| node.3.clone()).collect();
    let observed_resource_ids: BTreeSet<_> = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .filter_map(|attributes| attributes.get("data-resource-id").cloned())
        .collect();
    let expected_node_labels: BTreeSet<_> = canonical_graph
        .nodes()
        .iter()
        .map(|node| {
            format!(
                "{} / {} / {} / {}",
                node.account.as_str(),
                node.region.as_str(),
                node.kind.as_str(),
                node.id.as_str()
            )
        })
        .collect();
    let actual_node_labels: BTreeSet<_> = parsed.identity_texts.iter().cloned().collect();
    assert_eq!(actual_node_labels, expected_node_labels);
    assert_eq!(observed_resource_ids, expected_resource_ids);
    let node_elements: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(node_elements.len(), expected_nodes.len());
    assert!(node_elements.iter().all(|id| {
        id.strip_prefix("resource-")
            .and_then(|suffix| suffix.rsplit_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    let relationship_elements: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(relationship_elements.len(), expected_edges.len());
    assert!(relationship_elements.iter().all(|id| {
        id.strip_prefix("relationship-")
            .and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    for (id, attributes) in parsed.element_attributes.iter().filter(|(_, attributes)| {
        attributes
            .get("class")
            .is_some_and(|class| class.starts_with("edge "))
    }) {
        assert!(id.strip_prefix("relationship-").and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok()));
        let decoded_source = (
            attributes
                .get("data-source-account")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-region")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-kind")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-id")
                .cloned()
                .unwrap_or_default(),
        );
        assert!(expected_nodes.contains(&decoded_source));
        let target = attributes
            .get("data-target-value")
            .cloned()
            .unwrap_or_default();
        assert!(target == "node-b<&\"'" || target == "not-in-snapshot<&>");
        assert_eq!(
            attributes.get("data-target-account").map(String::as_str),
            Some("123456789012")
        );
        assert_eq!(
            attributes.get("data-target-region").map(String::as_str),
            Some("us-east-1")
        );
        assert_eq!(
            attributes
                .get("data-target-resource-kind")
                .map(String::as_str),
            Some("aws::ec2::instance")
        );
        let expected_status = if target == "node-b<&\"'" {
            "verified resolved"
        } else {
            "unresolved"
        };
        assert_eq!(
            attributes.get("data-status").map(String::as_str),
            Some(expected_status)
        );
        let expected_kind = if expected_status == "verified resolved" {
            "resource"
        } else {
            "reference"
        };
        assert_eq!(
            attributes.get("data-target-kind").map(String::as_str),
            Some(expected_kind)
        );
    }
    assert!(parsed.texts.iter().any(|text| text.contains("node-b<&\"'")));
    assert!(parsed.texts.iter().any(|text| text.contains("owns")));
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("\"><script>&"))
    );
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("not-in-snapshot<&>"))
    );
    assert!(parsed.texts.iter().any(|text| text.contains("claims")));
    assert!(parsed.texts.iter().any(|text| text.contains("evidence-a")));
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("evidence<&>key"))
    );
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("unresolved<&>-evidence"))
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("relationship-evidence-"))
            .count(),
        3
    );
    assert!(first.contains("evidence&lt;&amp;&gt;key"));
    assert!(first.contains("unresolved&lt;&amp;&gt;-evidence"));
    assert!(
        parsed
            .attributes
            .get(&("metadata".to_owned(), "data-reference-value".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "not-in-snapshot<&>"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-rule".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "6d61703c263e72756c6522"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-version".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "762231"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-subject".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "7375626a6563743c263e22"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-evidence-reference".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value.len() == 64))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-observed-at-ms".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "123465"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-confidence-permille".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "901"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-amount-micros".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "230000"))
    );
    assert!(parsed.ids.contains("arrowhead"));
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("resource-"))
            .count(),
        expected_nodes.len()
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| {
                id.strip_prefix("relationship-")
                    .and_then(|suffix| suffix.split_once('-'))
                    .is_some_and(|(digest, index)| {
                        digest.len() == 64 && index.parse::<usize>().is_ok()
                    })
            })
            .count(),
        expected_edges.len()
    );
    let finding_ids: BTreeSet<_> = parsed
        .ids
        .iter()
        .filter(|id| id.starts_with("finding-") && !id.contains("provenance"))
        .cloned()
        .collect();
    assert_eq!(finding_ids.len(), evidence.len());
    assert!(finding_ids.iter().all(|id| {
        id.strip_prefix("finding-")
            .and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    Ok(())
}

#[test]
fn empty_complete_snapshot_produces_valid_svg_without_fabricated_resources()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = graph(&[], &[], &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "viewBox".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("0 0 720 180")
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "width".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("720")
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "height".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("180")
    );
    assert_eq!(
        parsed.ids,
        BTreeSet::from([
            "arrowhead".to_owned(),
            "map-title".to_owned(),
            "map-description".to_owned(),
            "empty-map".to_owned()
        ])
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("resource-"))
            .count(),
        0
    );
    assert!(svg.contains("Snapshot map with 0 resources and 0 relationships"));
    Ok(())
}

#[test]
fn partial_snapshot_coverage_is_rejected_without_stale_render_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("partial-node")?];
    let partial = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let good = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&good)?;
    let previous = render_svg(
        publication.get().ok_or("missing complete graph")?,
        RenderLimits::default(),
    )?;
    publication.replace(&partial)?;
    let partial_graph = publication.get().ok_or("partial graph was not published")?;
    assert_eq!(partial_graph.coverage(), SnapshotCoverage::Partial);
    assert_eq!(
        render_svg(partial_graph, RenderLimits::default()),
        Err(RenderError::Layout(
            inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                SnapshotCoverage::Partial
            )
        ))
    );
    publication.replace(&good)?;
    let recovered = render_svg(
        publication.get().ok_or("missing recovered graph")?,
        RenderLimits::default(),
    )?;
    assert_eq!(recovered, previous);
    Ok(())
}

#[test]
fn exact_label_and_output_caps_accept_the_whole_rendered_document()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("n")?];
    let graph = graph(&nodes, &[], &[], SnapshotCoverage::Complete)?;
    let label_cap = 9
        + nodes[0].account.as_str().len()
        + nodes[0].region.as_str().len()
        + nodes[0].kind.as_str().len()
        + nodes[0].id.as_str().len();
    let exact_counts = RenderLimits {
        max_nodes: 1,
        max_edges: 0,
        max_findings: 0,
        max_label_bytes: label_cap,
        ..RenderLimits::default()
    };
    let svg = render_svg(&graph, exact_counts)?;
    let exact_output = RenderLimits {
        max_output_bytes: svg.len(),
        ..exact_counts
    };
    assert_eq!(render_svg(&graph, exact_output)?, svg);
    assert_eq!(
        render_svg(
            &graph,
            RenderLimits {
                max_output_bytes: svg.len() - 1,
                ..exact_counts
            }
        ),
        Err(RenderError::OutputLimitExceeded {
            actual: svg.len(),
            limit: svg.len() - 1
        })
    );
    assert_eq!(
        render_svg(
            &graph,
            RenderLimits {
                max_label_bytes: label_cap - 1,
                ..exact_counts
            }
        ),
        Err(RenderError::LabelLimitExceeded {
            actual: label_cap,
            limit: label_cap - 1
        })
    );
    Ok(())
}

#[test]
fn adverse_rejections_are_bounded_and_publication_recovers_in_order()
-> Result<(), Box<dyn std::error::Error>> {
    let good_nodes = [key("node-a")?, key("node-b")?];
    let good_edges = [edge("node-a", "node-b", "links")?];
    let good_evidence = [finding(1)?];
    let good = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &good_nodes,
        edges: &good_edges,
        evidence: &good_evidence,
    };
    let rejected = SnapshotEvidence {
        coverage: SnapshotCoverage::Unobserved,
        nodes: &good_nodes,
        edges: &good_edges,
        evidence: &good_evidence,
    };
    let mut publication = GraphPublication::default();
    publication.replace(&good)?;
    let before = render_svg(
        publication.get().ok_or("missing initial publication")?,
        RenderLimits::default(),
    )?;
    assert_eq!(
        publication.replace(&rejected),
        Err(GraphError::CoverageUnavailable(
            SnapshotCoverage::Unobserved
        ))
    );
    assert!(publication.get().is_none());
    publication.replace(&good)?;
    let after = render_svg(
        publication.get().ok_or("missing recovered publication")?,
        RenderLimits::default(),
    )?;
    assert_eq!(before, after);

    let graph = graph(
        &good_nodes,
        &good_edges,
        &good_evidence,
        SnapshotCoverage::Complete,
    )?;
    let node_limited = RenderLimits {
        max_nodes: good_nodes.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, node_limited),
        Err(RenderError::NodeLimitExceeded {
            actual: good_nodes.len(),
            limit: good_nodes.len() - 1
        })
    );
    let edge_limited = RenderLimits {
        max_edges: good_edges.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, edge_limited),
        Err(RenderError::EdgeLimitExceeded {
            actual: good_edges.len(),
            limit: good_edges.len() - 1
        })
    );
    let finding_limited = RenderLimits {
        max_findings: good_evidence.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, finding_limited),
        Err(RenderError::FindingLimitExceeded {
            actual: good_evidence.len(),
            limit: good_evidence.len() - 1
        })
    );
    let too_small = RenderLimits {
        max_output_bytes: 64,
        ..RenderLimits::default()
    };
    assert!(
        matches!(render_svg(&graph, too_small), Err(RenderError::OutputLimitExceeded { actual, limit: 64 }) if actual > 64)
    );
    let label_limited = RenderLimits {
        max_label_bytes: 1,
        ..RenderLimits::default()
    };
    assert!(
        matches!(render_svg(&graph, label_limited), Err(RenderError::LabelLimitExceeded { actual, limit: 1 }) if actual > 1)
    );
    let clamped = RenderLimits {
        max_nodes: usize::MAX,
        max_edges: usize::MAX,
        max_findings: usize::MAX,
        max_label_bytes: usize::MAX,
        max_output_bytes: usize::MAX,
    };
    assert_eq!(render_svg(&graph, clamped)?, before);
    assert!(MAX_SVG_NODES >= good_nodes.len());
    assert!(MAX_SVG_EDGES >= good_edges.len());
    assert!(MAX_SVG_LABEL_BYTES > 1);
    assert!(MAX_SVG_OUTPUT_BYTES > 64);
    Ok(())
}

#[test]
fn wide_unicode_resource_identity_wraps_inside_canvas_without_losing_text()
-> Result<(), Box<dyn std::error::Error>> {
    let id = "界".repeat(96);
    let nodes = [key(&id)?];
    let graph = graph(&nodes, &[], &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    assert!(parsed.texts.iter().any(|text| text.contains(&id)));
    assert!(parsed.element_attributes.values().any(|attributes| {
        attributes
            .get("data-resource-id")
            .is_some_and(|rendered| rendered == &id)
    }));
    assert!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "viewBox".to_owned()))
            .and_then(|values| values.first())
            .and_then(|value| value.split_whitespace().nth(3))
            .and_then(|height| height.parse::<usize>().ok())
            .is_some_and(|height| height > 180)
    );
    Ok(())
}

#[test]
fn full_utf8_finding_fields_are_readable_and_fit_their_card()
-> Result<(), Box<dyn std::error::Error>> {
    let rule = vec![b'r'; 256];
    let version = vec![b'v'; 64];
    let subject = "界".repeat(80);
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
        42,
        901,
        AmountBasis::Incremental {
            usd_micros: 230_000,
        },
    )?;
    let finding = Finding::new(
        &rule,
        &version,
        subject.as_bytes(),
        b"source",
        EvidenceReference::from_bytes(Sha256::digest(subject.as_bytes()).into()),
        202612,
        envelope,
    )?;
    let graph = graph(
        &[],
        &[],
        std::slice::from_ref(&finding),
        SnapshotCoverage::Complete,
    )?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    assert!(parsed.texts.iter().any(|text| text.contains(&subject)));
    let finding_id = parsed
        .element_attributes
        .iter()
        .find(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class == "finding")
        })
        .map(|(id, _)| id.as_str())
        .ok_or("finding has stable id")?;
    assert!(
        finding_id.starts_with("finding-")
            && parsed
                .element_attributes
                .iter()
                .any(|(id, attributes)| id == finding_id
                    && attributes
                        .get("class")
                        .is_some_and(|class| class == "finding"))
    );
    assert!(svg.contains("height=\""));
    assert!(
        parsed
            .attributes
            .get(&("rect".to_owned(), "width".to_owned()))
            .is_some_and(|widths| widths
                .iter()
                .filter_map(|width| width.parse::<usize>().ok())
                .any(|width| width > 680))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-rule".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == &"72".repeat(256)))
    );
    Ok(())
}

#[test]
fn actual_xml_parser_rejects_malformed_adversarial_documents() {
    for input in [
        "<svg><text>bad & unescaped</text></svg>",
        "<svg><g></svg>",
        "<svg><script/></svg><svg/>",
        "<svg><g id=\"same\"/><g id=\"same\"/></svg>",
        "<svg><g id=\"same\" id=\"other\"/></svg>",
        "<svg><text>&unknown;</text></svg>",
        "<svg><text><![CDATA[forbidden ]]> sequence]]></text></svg>",
    ] {
        assert!(
            collect_xml(input).is_err(),
            "accepted malformed XML: {input}"
        );
    }
}

proptest! {
    #[test]
    fn finding_card_grows_to_fit_long_unicode_subject(raw in "[a-zA-Z0-9<&>\"']{1,48}") {
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let envelope = Envelope::new(context, CoverageClass::Partial, ReasonCode::PartialCoverage, 100, 901,
            AmountBasis::Incremental { usd_micros: 230_000 }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let finding = Finding::new(b"rule", b"version", raw.as_bytes(), b"source",
            EvidenceReference::from_bytes(Sha256::digest(raw.as_bytes()).into()), 202601, envelope)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = graph(&[], &[], std::slice::from_ref(&finding), SnapshotCoverage::Complete)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let svg = render_svg(&graph, RenderLimits::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parsed = collect_xml(&svg).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert!(parsed.texts.iter().any(|text| text.contains(&raw)));
        let finding_group = parsed.element_attributes.values()
            .find(|attributes| attributes.get("class").is_some_and(|class| class == "finding"))
            .ok_or_else(|| TestCaseError::fail("missing finding card"))?;
        prop_assert!(finding_group.contains_key("data-stable-id"));
    }

    #[test]
    fn malformed_xml_characters_are_rejected_in_resource_labels(raw in "[a-zA-Z0-9]{1,12}") {
        let invalid = format!("{raw}{}", '\u{fffe}');
        let node = key(&invalid).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence { coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&node), edges: &[], evidence: &[] })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(render_svg(&graph, RenderLimits::default()), Err(RenderError::InvalidXmlCharacter));
    }
    #[test]
    fn rendered_svg_roundtrips_generated_resource_text(raw in "[a-zA-Z0-9<&>\"']{1,48}") {
        let node = key(&raw).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&node),
            edges: &[],
            evidence: &[],
        }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let svg = render_svg(&graph, RenderLimits::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parsed = collect_xml(&svg).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert!(parsed.texts.iter().any(|value| value.ends_with(&raw)));
        prop_assert!(parsed.element_attributes.values().any(|attributes|
            attributes.get("class").is_some_and(|class| class.starts_with("node "))
                && attributes.get("data-resource-id").is_some_and(|id| id == &raw)));
    }
}
