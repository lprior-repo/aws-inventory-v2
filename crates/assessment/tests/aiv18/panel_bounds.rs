use super::*;
use inventory_assessment::maps::graph::SnapshotCoverage;
use inventory_assessment::maps::html::{MAX_HTML_OUTPUT_BYTES, RenderError};
use inventory_assessment::maps::html_path::{HtmlPathRenderError, MAX_HTML_PATH_OUTPUT_BYTES};
use inventory_assessment::maps::path::MAX_PATH_RESULTS;
use inventory_core::inventory::ResourceKey;
use std::error::Error;

const ROUTE_COUNT: usize = MAX_PATH_RESULTS * 3;
const EVIDENCE_PER_EDGE: usize = 64;
const MAX_EVIDENCE_KEY_BYTES: usize = 128;

fn resource_ids() -> Vec<String> {
    (0..34).map(|index| format!("node-{index:02}")).collect()
}

fn resource_keys(ids: &[String]) -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let mut nodes = ids
        .iter()
        .map(|id| super::key(id))
        .collect::<Result<Vec<_>, _>>()?;
    nodes.sort_unstable_by(|left, right| left.id.cmp(&right.id));
    Ok(nodes)
}

fn evidence_keys(mut reduction: usize) -> Result<Vec<String>, Box<dyn Error>> {
    let mut keys = Vec::new();
    for edge in 0..ROUTE_COUNT {
        for index in 0..EVIDENCE_PER_EDGE {
            let prefix = format!("e{edge:02}-k{index:02}-");
            let available = MAX_EVIDENCE_KEY_BYTES
                .checked_sub(prefix.len())
                .ok_or("evidence key prefix exceeds its cap")?;
            let shorten = reduction.min(available);
            reduction = reduction
                .checked_sub(shorten)
                .ok_or("evidence key reduction underflow")?;
            let filler = available
                .checked_sub(shorten)
                .ok_or("evidence key length underflow")?;
            keys.push(format!("{prefix}{}", "x".repeat(filler)));
        }
    }
    if reduction != 0 {
        return Err("requested panel reduction exceeds evidence capacity".into());
    }
    Ok(keys)
}

fn route_edges<'a>(
    ids: &'a [String],
    keys: &'a [String],
) -> Result<Vec<ReferenceOutcome<'a>>, Box<dyn Error>> {
    let mut edges = Vec::new();
    edges
        .try_reserve_exact(ROUTE_COUNT)
        .map_err(|_| "route fixture allocation failed")?;
    for branch in 0..MAX_PATH_RESULTS {
        let first = branch
            .checked_mul(2)
            .and_then(|index| index.checked_add(1))
            .ok_or("branch index overflow")?;
        let second = first.checked_add(1).ok_or("branch index overflow")?;
        let target = ids
            .len()
            .checked_sub(1)
            .ok_or("route fixture has no target")?;
        for (from_index, to_index) in [(0, first), (first, second), (second, target)] {
            let from_id = ids.get(from_index).ok_or("route source is missing")?;
            let to_id = ids.get(to_index).ok_or("route target is missing")?;
            let edge_index = edges.len();
            let evidence_start = edge_index
                .checked_mul(EVIDENCE_PER_EDGE)
                .ok_or("evidence offset overflow")?;
            let evidence_end = evidence_start
                .checked_add(EVIDENCE_PER_EDGE)
                .ok_or("evidence range overflow")?;
            let evidence = keys
                .get(evidence_start..evidence_end)
                .ok_or("route evidence is missing")?;
            let mut evidence_refs = Vec::new();
            evidence_refs
                .try_reserve_exact(evidence.len())
                .map_err(|_| "route evidence references allocation failed")?;
            evidence_refs.extend(evidence.iter().map(String::as_str));
            let relation: &'a str = "connects";
            let edge = super::verified_edge(
                super::endpoint(from_id)?,
                super::endpoint(to_id)?,
                relation,
                &evidence_refs,
            )?;
            edges.push(edge);
        }
    }
    Ok(edges)
}

fn expect(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn panel_for_reduction(reduction: usize) -> Result<(String, String), Box<dyn Error>> {
    let ids = resource_ids();
    let nodes = resource_keys(&ids)?;
    let keys = evidence_keys(reduction)?;
    let edges = route_edges(&ids, &keys)?;
    let graph = super::graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let source = nodes.first().ok_or("route source node is missing")?;
    let target = nodes.last().ok_or("route target node is missing")?;
    let selection = super::select_for_test(&graph, Some(source), Some(target))?;
    let html = render_path_panel(&selection)?;
    let document = super::render_document(&graph, &selection)?;
    Ok((html, document))
}

#[test]
fn standalone_and_integrated_path_panel_enforce_exact_and_over_byte_caps()
-> Result<(), Box<dyn Error>> {
    let ids = resource_ids();
    let nodes = resource_keys(&ids)?;
    let full_keys = evidence_keys(0)?;
    let edges = route_edges(&ids, &full_keys)?;
    let graph = super::graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let source = nodes.first().ok_or("route source node is missing")?;
    let target = nodes.last().ok_or("route target node is missing")?;
    let selection = super::select_for_test(&graph, Some(source), Some(target))?;
    let scene = super::prepare_scene(&graph)?;
    let actual = match render_path_panel(&selection) {
        Err(HtmlPathRenderError::OutputLimitExceeded { actual, limit }) => {
            expect(limit == MAX_HTML_PATH_OUTPUT_BYTES, "panel limit mismatch")?;
            actual
        }
        Ok(_) => return Err("maximum path panel unexpectedly fit under its byte cap".into()),
        Err(error) => return Err(error.into()),
    };
    expect(
        actual > MAX_HTML_PATH_OUTPUT_BYTES,
        "over-cap panel did not exceed its cap",
    )?;
    expect(
        matches!(
            super::render_html_with_path_panel(&scene, RenderLimits::default(), &selection),
            Err(RenderError::PathPanel(HtmlPathRenderError::OutputLimitExceeded { actual: observed, limit }))
                if observed == actual && limit == MAX_HTML_PATH_OUTPUT_BYTES
        ),
        "integrated panel cap must fail with the same size",
    )?;
    drop(scene);
    drop(selection);
    drop(graph);
    drop(edges);

    let reduction = actual
        .checked_sub(MAX_HTML_PATH_OUTPUT_BYTES)
        .ok_or("over-cap panel did not exceed its cap")?;
    let (panel, document) = panel_for_reduction(reduction)?;
    expect(
        panel.len() == MAX_HTML_PATH_OUTPUT_BYTES,
        "panel must fit the cap exactly",
    )?;
    expect(panel.ends_with("</section>\n"), "panel close missing")?;
    expect(document.contains(&panel), "document must embed the panel")?;
    expect(
        document.len() <= MAX_HTML_OUTPUT_BYTES,
        "document exceeded output cap",
    )?;
    Ok(())
}
