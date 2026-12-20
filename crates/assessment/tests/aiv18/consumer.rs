use super::*;
use inventory_assessment::maps::html_path::{HtmlPathPublication, HtmlPathRenderError};

fn identity(id: &str) -> String {
    format!("{ACCOUNT} / {REGION} / {KIND} / {id}")
}

fn expected_known_panel(source: &str, target: &str) -> String {
    let source_identity = identity(source);
    let target_identity = identity(target);
    format!(
        "<section class=\"path-explanation\" aria-labelledby=\"path-heading\"><h2 id=\"path-heading\">Selected path explanation</h2>\n\
<p class=\"path-endpoints\"><span>From: {source_identity}</span>\n\
<span>To: {target_identity}</span></p>\n\
<p class=\"path-status known-path\" data-coverage=\"complete\" data-completeness=\"complete\">1 known path(s); coverage is complete.</p>\n\
<ol class=\"known-paths\" aria-label=\"Known paths\">\n\
<li class=\"path\" data-path-index=\"0\"><ol class=\"path-edges\" aria-label=\"Edges in this path\">\n\
<li class=\"path-edge\"><span class=\"path-from\">{source_identity}</span>\n\
<span aria-hidden=\"true\"> → </span><span class=\"path-to\">{target_identity}</span>\n\
<span class=\"path-relation\">Relation: connects</span>\n\
<span class=\"path-provenance\">Provenance: reviewed-rule</span>\n\
<span class=\"path-evidence\">Evidence: verified-link</span></li>\n\
</ol></li>\n\
</ol>\n\
</section>\n"
    )
}

fn expected_disconnected_panel(source: &str, target: &str) -> String {
    format!(
        "<section class=\"path-explanation\" aria-labelledby=\"path-heading\"><h2 id=\"path-heading\">Selected path explanation</h2>\n\
<p class=\"path-endpoints\"><span>From: {}</span>\n\
<span>To: {}</span></p>\n\
<p class=\"path-status no-known-path\" data-coverage=\"complete\">No known path between the selected resources in the complete snapshot.</p>\n</section>\n",
        identity(source),
        identity(target),
    )
}

fn expected_invalid_target_panel() -> &'static str {
    "<section class=\"path-explanation\" aria-labelledby=\"path-heading\"><h2 id=\"path-heading\">Selected path explanation</h2>\n<p class=\"path-status invalid-selection\" data-endpoint=\"target\">Invalid target selection. Choose a target resource present in this map.</p>\n</section>\n"
}

fn expect(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn checked_panel(document: &str) -> Result<&str, Box<dyn Error>> {
    expect(
        document
            .starts_with("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">"),
        "document head missing",
    )?;
    expect(
        document
            .contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"),
        "viewport meta missing",
    )?;
    expect(
        document.contains("<title>Inventory map</title>"),
        "title missing",
    )?;
    expect(
        document.contains(".path-edges{list-style:none;padding:0;margin:0}"),
        "path edge lists must not add duplicate numbering",
    )?;
    expect(
        document.contains(".path-endpoints{display:flex;gap:1rem;flex-wrap:wrap}"),
        "endpoint labels must remain visually separated",
    )?;
    expect(
        document.contains("</head>\n<body><main><h1>Inventory map</h1>\n"),
        "body open missing",
    )?;
    expect(
        document
            .matches("<section class=\"path-explanation\"")
            .count()
            == 1,
        "path section count mismatch",
    )?;
    expect(
        document.ends_with("</main></body>\n</html>\n"),
        "document close missing",
    )?;
    let panel_start = document
        .find("<section class=\"path-explanation\"")
        .ok_or("path section is missing")?;
    let document_tail = document
        .get(panel_start..)
        .ok_or("path section offset is invalid")?;
    let panel_end = document_tail
        .find("</section>")
        .ok_or("path section close is missing")?;
    let panel_end = panel_end
        .checked_add("</section>\n".len())
        .ok_or("path section end overflowed")?;
    Ok(document_tail
        .get(..panel_end)
        .ok_or("path section range is invalid")?)
}

fn assert_selected<'a>(
    nodes: &[ResourceKey],
    graph: &'a CanonicalGraph<'a>,
    publication: &mut HtmlPathPublication<'a>,
) -> Result<(), Box<dyn Error>> {
    publication.replace(
        graph,
        Some(node(nodes, 0)?),
        Some(node(nodes, 1)?),
        PathLimits::DEFAULT,
    )?;
    let selected = publication.get().ok_or("selected path did not publish")?;
    expect(
        selected.endpoints() == Some((node(nodes, 0)?, node(nodes, 1)?)),
        "selected endpoints mismatch",
    )?;
    let document = render_document(graph, selected)?;
    expect(
        checked_panel(&document)? == expected_known_panel("a", "b"),
        "known panel mismatch",
    )?;
    Ok(())
}

fn assert_disconnected<'a>(
    nodes: &[ResourceKey],
    graph: &'a CanonicalGraph<'a>,
    publication: &mut HtmlPathPublication<'a>,
) -> Result<(), Box<dyn Error>> {
    publication.replace(
        graph,
        Some(node(nodes, 0)?),
        Some(node(nodes, 2)?),
        PathLimits::DEFAULT,
    )?;
    let document = render_document(
        graph,
        publication
            .get()
            .ok_or("disconnected path result did not publish")?,
    )?;
    let panel = checked_panel(&document)?;
    expect(
        panel == expected_disconnected_panel("a", "c"),
        "disconnected panel mismatch",
    )?;
    expect(
        !panel.contains("verified-link"),
        "evidence leaked into disconnected panel",
    )?;
    expect(
        !panel.contains("class=\"path-edge\""),
        "edges leaked into disconnected panel",
    )?;
    Ok(())
}

fn assert_invalid_target<'a>(
    nodes: &[ResourceKey],
    graph: &'a CanonicalGraph<'a>,
    foreign: &ResourceKey,
    publication: &mut HtmlPathPublication<'a>,
) -> Result<(), Box<dyn Error>> {
    let no_query_budget = PathLimits::new(0, 0, 0, 0, 0)?;
    publication.replace(graph, Some(node(nodes, 0)?), Some(foreign), no_query_budget)?;
    let invalid = publication
        .get()
        .ok_or("invalid target selection did not publish")?;
    expect(
        invalid.invalid_endpoint() == Some(PathEndpoint::Target),
        "target endpoint flag missing",
    )?;
    expect(invalid.result().is_none(), "invalid target must not query")?;
    expect(
        invalid.endpoints().is_none(),
        "invalid target endpoints must be cleared",
    )?;
    let document = render_document(graph, invalid)?;
    let panel = checked_panel(&document)?;
    expect(
        panel == expected_invalid_target_panel(),
        "invalid target panel mismatch",
    )?;
    expect(panel.ends_with("</section>\n"), "panel close missing")?;
    expect(
        !panel.contains("verified-link"),
        "evidence leaked into invalid panel",
    )?;
    expect(
        !panel.contains("no-known-path"),
        "no-known-path leaked into invalid panel",
    )?;
    expect(
        !panel.contains("class=\"path-endpoints\""),
        "endpoints leaked into invalid panel",
    )?;
    expect(
        !panel.contains("class=\"path-edge\""),
        "edges leaked into invalid panel",
    )?;
    Ok(())
}

fn assert_recovered<'a>(
    nodes: &[ResourceKey],
    graph: &'a CanonicalGraph<'a>,
    publication: &mut HtmlPathPublication<'a>,
) -> Result<(), Box<dyn Error>> {
    publication.replace(
        graph,
        Some(node(nodes, 0)?),
        Some(node(nodes, 1)?),
        PathLimits::DEFAULT,
    )?;
    let document = render_document(
        graph,
        publication.get().ok_or("recovered path did not publish")?,
    )?;
    let panel = checked_panel(&document)?;
    expect(
        panel == expected_known_panel("a", "b"),
        "recovered panel mismatch",
    )?;
    expect(
        !panel.contains("invalid-selection"),
        "invalid state survived recovery",
    )?;
    expect(
        !panel.contains("no-known-path"),
        "disconnected state survived recovery",
    )?;
    Ok(())
}

#[test]
fn selection_disconnection_invalid_target_and_recovery_replace_the_html_consumer_state()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?];
    let evidence = ["verified-link"];
    let edges = [verified_edge(
        endpoint("a")?,
        endpoint("b")?,
        "connects",
        &evidence,
    )?];
    let connected = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let disconnected = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let foreign = key("outside")?;
    let mut publication = HtmlPathPublication::default();

    let disconnected_scene = prepare_scene(&disconnected)?;
    let partial = graph(&nodes, &edges, SnapshotCoverage::Partial)?;
    expect(
        matches!(
            prepare_scene(&partial),
            Err(
                inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                    SnapshotCoverage::Partial
                )
            )
        ),
        "partial coverage must be rejected",
    )?;
    let partial_selection = select_path(
        &partial,
        Some(node(&nodes, 0)?),
        Some(node(&nodes, 1)?),
        PathLimits::DEFAULT,
    )?;
    let partial_panel =
        inventory_assessment::maps::html_path::render_path_panel(&partial_selection)?;
    expect(
        partial_panel.contains("class=\"path-status known-path\""),
        "known path status missing",
    )?;
    expect(
        partial_panel.contains("data-coverage=\"partial\""),
        "partial coverage marker missing",
    )?;
    expect(
        partial_panel.contains("data-completeness=\"partial\""),
        "partial completeness missing",
    )?;
    expect(
        partial_panel.contains("Evidence: verified-link"),
        "evidence label missing",
    )?;
    expect(
        !partial_panel.contains("class=\"path-status no-known-path\""),
        "partial must not claim no path",
    )?;
    let connected_scene = prepare_scene(&connected)?;
    expect(
        matches!(
            render_html_with_path_panel(
                &connected_scene,
                RenderLimits::default(),
                &partial_selection
            ),
            Err(RenderError::PathPanel(
                HtmlPathRenderError::SelectionOutsideScene
            ))
        ),
        "partial selection must be rejected on connected scene",
    )?;
    expect(
        matches!(
            render_html_with_path_panel(
                &disconnected_scene,
                RenderLimits::default(),
                &partial_selection
            ),
            Err(RenderError::PathPanel(
                HtmlPathRenderError::SelectionOutsideScene
            ))
        ),
        "partial selection must be rejected on disconnected scene",
    )?;
    assert_selected(&nodes, &connected, &mut publication)?;
    assert_disconnected(&nodes, &disconnected, &mut publication)?;
    expect(
        matches!(
            graph(&nodes, &edges, SnapshotCoverage::Failed),
            Err(error) if matches!(error.downcast_ref::<GraphError>(), Some(GraphError::CoverageUnavailable(SnapshotCoverage::Failed)))
        ),
        "failed coverage must be rejected",
    )?;
    assert_invalid_target(&nodes, &connected, &foreign, &mut publication)?;
    assert_recovered(&nodes, &connected, &mut publication)?;
    Ok(())
}
