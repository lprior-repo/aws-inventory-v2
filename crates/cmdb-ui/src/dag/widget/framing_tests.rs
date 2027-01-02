use super::DagView;
use crate::data::{Edge, Graph, Row};
use makepad_widgets::{makepad_draw::cx_draw::CxDraw, test_cx::checkout_test_cx, *};

fn draw(cx: &mut Cx, root: &WidgetRef, size: DVec2) {
    let pass = DrawPass::new(cx);
    let mut list = DrawList2d::new(cx);
    pass.set_size(cx, size);
    let event = DrawEvent::default();
    let mut draw = CxDraw::new(cx, &event);
    let mut next_cx = Cx2d::new(&mut draw);
    next_cx.begin_pass(&pass, None);
    list.begin_always(&mut next_cx);
    next_cx.begin_root_turtle(size, Layout::flow_down());
    root.draw_all(&mut next_cx, &mut Scope::empty());
    next_cx.end_pass_sized_turtle();
    list.end(&mut next_cx);
    next_cx.end_pass(&pass);
}

fn chain() -> Graph {
    Graph {
        nodes: ["start", "via", "target"]
            .into_iter()
            .map(|key| Row {
                key: key.into(),
                id: key.into(),
                kind: "AWS::EC2::Instance".into(),
                ..Row::default()
            })
            .collect(),
        edges: [("start", "via"), ("via", "target")]
            .into_iter()
            .map(|(from, to)| Edge {
                from: from.into(),
                to: to.into(),
                label: "uses".into(),
                provenance: "model".into(),
            })
            .collect(),
        ..Graph::default()
    }
}

fn dag_widget() -> (makepad_widgets::test_cx::PooledCx, WidgetRef) {
    let mut cx = checkout_test_cx(|vm| {
        makepad_widgets::script_mod(vm);
        crate::symmetry::script_mod(vm);
        crate::templates::script_mod(vm);
        crate::dag::script_mod(vm);
    });
    let root = cx.with_vm(|vm| {
        vm.capture_errors();
        let value = script_eval!(vm, {
            use mod.prelude.widgets.*
            use mod.widgets.*
            DagView{width: Fill height: Fill}
        });
        WidgetRef::script_from_value(vm, value)
    });
    let errors = cx.with_vm(|vm| vm.take_errors());
    assert!(errors.is_empty(), "{errors:?}");
    (cx, root)
}

#[test]
fn explored_filter_keeps_exploration_marks_without_synthetic_containment()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut cx, root) = dag_widget();
    let graph = chain();
    let mut marks = crate::explore::canvas::Marks::default();
    marks.pinned.insert("start".to_owned());
    marks.expanded.insert("start".to_owned());
    marks.found.insert("start".to_owned());
    let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
    dag.set_filtered_explored(
        &mut cx,
        crate::data::FilteredGraph {
            nodes: graph.nodes.iter().take(1).collect(),
            edges: Vec::new(),
        },
        marks.clone(),
    );
    assert!(dag.presentation == super::Presentation::Relationships);
    assert_eq!(dag.node_count(), 1);
    assert_eq!(dag.edge_count(), 0);
    assert_eq!(dag.marks, marks);
    Ok(())
}

#[test]
fn evidence_overlay_requests_initial_frame_only_with_live_edges()
-> Result<(), Box<dyn std::error::Error>> {
    for (reduced, with_edges) in [(false, true), (true, true), (false, false)] {
        let (mut cx, root) = dag_widget();
        let mut graph = chain();
        if !with_edges {
            graph.edges.clear();
        }
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        dag.set_reduced_motion(&mut cx, true);
        dag.set_reduced_motion(&mut cx, reduced);
        assert_eq!(dag.next_frame, NextFrame::default());
        dag.set_evidence(&mut cx, &graph);
        let expected = !reduced && with_edges;
        assert_eq!(dag.flow_edges_active(), expected);
        assert_eq!(dag.next_frame != NextFrame::default(), expected);
    }
    Ok(())
}

#[test]
fn disabling_reduced_motion_resumes_only_live_edge_flow() -> Result<(), Box<dyn std::error::Error>>
{
    for (evidence, with_edges) in [(true, true), (true, false), (false, true)] {
        let (mut cx, root) = dag_widget();
        let mut graph = chain();
        if !with_edges {
            graph.edges.clear();
        }
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        dag.set_reduced_motion(&mut cx, true);
        if evidence {
            dag.set_evidence(&mut cx, &graph);
        } else {
            dag.set_graph(&mut cx, &graph);
        }
        assert!(!dag.flow_edges_active());
        assert_eq!(dag.next_frame, NextFrame::default());
        dag.set_reduced_motion(&mut cx, false);
        let expected = evidence && with_edges;
        assert_eq!(dag.flow_edges_active(), expected);
        assert_eq!(dag.next_frame != NextFrame::default(), expected);
        let resumed = dag.next_frame;
        dag.set_reduced_motion(&mut cx, false);
        assert_eq!(dag.next_frame, resumed);
    }
    Ok(())
}

#[test]
fn evidence_frames_both_endpoints_on_first_draw_and_keeps_user_pan_on_refresh()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut cx, root) = dag_widget();
    let graph = chain();
    let wide = dvec2(940.0, 510.0);
    let compact = dvec2(630.0, 240.0);
    root.borrow_mut::<DagView>()
        .ok_or("missing graph")?
        .set_graph(&mut cx, &graph);
    draw(&mut cx, &root, wide);
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        assert!(dag.focus_id(&mut cx, "start"));
        dag.view = dag.view.panned(dvec2(800.0, 0.0));
        dag.set_evidence(&mut cx, &graph);
        assert!(dag.select_id(&mut cx, "target"));
    }
    for size in [wide, compact] {
        draw(&mut cx, &root, size);
        let dag = root.borrow::<DagView>().ok_or("missing graph")?;
        assert_eq!(dag.rect.size, size);
        assert_eq!(dag.focused_id(), None);
        assert_eq!(dag.selected_id(), Some("target"));
        assert!(!dag.camera.is_active());
        assert_eq!(dag.drawn_node_labels, 3);
        for id in ["start", "via", "target"] {
            let node = dag.graph.index_of(id).ok_or("missing path node")?;
            let r = dag.dag.rect(node).ok_or("missing layout")?;
            let left = dag.view.to_screen(dag.rect, r.x, r.y);
            let right = dag.view.to_screen(dag.rect, r.right(), r.y + r.height);
            assert!(left.x >= 24.0 && left.y >= 24.0, "{id} starts at {left:?}");
            assert!(
                right.x <= size.x - 24.0 && right.y <= size.y - 24.0,
                "{id} ends at {right:?}"
            );
        }
    }
    let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
    let panned = dag.view.panned(dvec2(-28.0, 15.0));
    dag.view = panned;
    dag.set_evidence(&mut cx, &graph);
    assert!(!dag.needs_fit);
    assert_eq!(dag.view, panned);
    assert_eq!(dag.selected_id(), Some("target"));
    Ok(())
}

#[test]
fn ontology_fit_reflows_labels_and_preserves_click_targets_at_both_window_sizes()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut cx, root) = dag_widget();
    for (nodes, edges) in [(50_usize, 20_usize), (67, 158)] {
        assert_ontology_case(&mut cx, &root, nodes, edges)?;
    }
    Ok(())
}

fn assert_ontology_case(
    cx: &mut Cx,
    root: &WidgetRef,
    nodes: usize,
    edges: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::dag::graph::{DagGraph, NodeKind};
    let mut graph = DagGraph::default();
    graph.set_grid_layout(true);
    graph.set_quiet_edges(true);
    for index in 0..nodes {
        let label = if nodes == 67 && index >= 31 {
            format!("Tag · Owner=Service{index}\n123 members")
        } else {
            format!("Lambda · Function{index}\n234 resources")
        };
        graph.add_node(NodeKind::Other, format!("kind-{index}"), label);
    }
    for slot in 0..edges {
        let from = slot.checked_rem(nodes).ok_or("no nodes")?;
        let to = from
            .saturating_add(1)
            .checked_rem(nodes)
            .ok_or("no nodes")?;
        graph.add_relationship_edge(from, to, format!("link-{slot}"), String::new());
    }
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing grid")?;
        dag.set_reduced_motion(cx, true);
        dag.set_dag(cx, graph);
    }
    for size in [
        dvec2(640.0, 482.0),
        dvec2(1120.0, 782.0),
        dvec2(640.0, 482.0),
    ] {
        assert_grid_size(cx, root, size, nodes, edges)?;
    }
    Ok(())
}

fn extend_chain(graph: &mut Graph, from: String, index: usize) -> String {
    let key = format!("next-{index}");
    graph.edges.push(Edge {
        from,
        to: key.clone(),
        label: "uses".into(),
        provenance: "model".into(),
    });
    graph.nodes.push(Row {
        key: key.clone(),
        id: key.clone(),
        kind: "AWS::EC2::Instance".into(),
        ..Row::default()
    });
    key
}

fn assert_grid_size(
    cx: &mut Cx,
    root: &WidgetRef,
    size: DVec2,
    nodes: usize,
    edges: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    draw(cx, root, size);
    let dag = root.borrow::<DagView>().ok_or("missing grid")?;
    assert_eq!(dag.drawn_node_labels, nodes);
    assert_eq!(dag.dag.edges().len(), edges);
    assert_eq!(dag.dropped_edges(), 0);
    let scale = dag.view.scale;
    assert!(f64::from(dag.dag.height() * scale) > size.y * 0.68);
    for node in 0..nodes {
        assert_grid_cell(&dag, size, node, scale)?;
    }
    let first = dag.dag.rect(0).ok_or("missing first cell")?;
    let second = dag.dag.rect(1).ok_or("missing second cell")?;
    let (start, end, _, bend) = dag.edge_anchors(first, second);
    let middle = dvec2(start.x + 0.75 * bend, (start.y + end.y) * 0.5);
    assert_eq!(super::input::hit_node(&dag, middle), None);
    assert_eq!(dag.edge_at(middle), Some(0));
    Ok(())
}

fn assert_grid_cell(
    dag: &DagView,
    size: DVec2,
    node: usize,
    scale: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    let r = dag.dag.rect(node).ok_or("missing grid cell")?;
    assert!(r.width * scale > 110.0 && r.height * scale > 18.0);
    if size.x > 1_000.0 {
        assert!(r.height * scale > 35.0);
    }
    let center = dag
        .view
        .to_screen(dag.rect, r.x + r.width * 0.5, r.center_y());
    assert!(dag.rect.contains(center));
    assert_eq!(super::input::hit_node(dag, center), Some(node));
    Ok(())
}

#[test]
fn small_iam_fan_fits_both_directions_and_keeps_each_target_selectable()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut cx, root) = dag_widget();
    let mut graph = chain();
    for (row, name) in graph.nodes.iter_mut().zip([
        "backstage-provisioner-load-balancing",
        "backstage-provisioner-deployment-role",
        "AWSReservedSSO_backstage-provisioner_0123456789abcdef",
    ]) {
        row.kind = if row.key == "start" {
            "AWS::IAM::ManagedPolicy"
        } else {
            "AWS::IAM::Role"
        }
        .into();
        row.name = name.into();
    }
    for edge in &mut graph.edges {
        edge.from = "start".into();
        edge.label = "ATTACHED_TO".into();
        edge.provenance = "iam:ListEntitiesForPolicy".into();
    }
    for reverse in [false, true] {
        assert_iam_direction(&mut cx, &root, &mut graph, reverse)?;
    }
    Ok(())
}

fn assert_iam_direction(
    cx: &mut Cx,
    root: &WidgetRef,
    graph: &mut Graph,
    reverse: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if reverse {
        for edge in &mut graph.edges {
            std::mem::swap(&mut edge.from, &mut edge.to);
        }
    }
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing diagram")?;
        dag.set_reduced_motion(cx, true);
        dag.set_graph(cx, graph);
        dag.select_id(cx, "start");
    }
    for size in [
        dvec2(632.0, 538.0),
        dvec2(420.0, 216.0),
        dvec2(905.0, 538.0),
    ] {
        assert_iam_size(cx, root, size, reverse)?;
    }
    Ok(())
}

fn assert_iam_size(
    cx: &mut Cx,
    root: &WidgetRef,
    size: DVec2,
    reverse: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    draw(cx, root, size);
    let dag = root.borrow::<DagView>().ok_or("missing diagram")?;
    assert!(dag.detailed_cards);
    assert_eq!(dag.drawn_node_labels, 3);
    assert_eq!(dag.dag.edges().len(), 2);
    for node in 0..3 {
        assert_iam_card(&dag, size, node)?;
    }
    for (slot, edge) in dag.dag.edges().iter().enumerate() {
        assert_iam_edge(&dag, slot, edge, reverse)?;
    }
    Ok(())
}

fn assert_iam_card(
    dag: &DagView,
    size: DVec2,
    node: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let card = dag.dag.rect(node).ok_or("missing card")?;
    let tl = dag.view.to_screen(dag.rect, card.x, card.y);
    let br = dag
        .view
        .to_screen(dag.rect, card.right(), card.y + card.height);
    assert!(tl.x >= 24.0 && tl.y >= 24.0 && br.x <= size.x - 24.0 && br.y <= size.y - 24.0);
    let center = dvec2((tl.x + br.x) * 0.5, (tl.y + br.y) * 0.5);
    assert_eq!(super::input::hit_node(dag, center), Some(node));
    Ok(())
}

fn assert_iam_edge(
    dag: &DagView,
    slot: usize,
    edge: &crate::dag::layout::LayoutEdge,
    reverse: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let from = dag.dag.rect(edge.from).ok_or("missing from")?;
    let to = dag.dag.rect(edge.to).ok_or("missing to")?;
    let (a, b, forward, _) = dag.edge_anchors(from, to);
    assert!(forward && b.x > a.x);
    assert_eq!(
        dag.edge_at(dvec2((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)),
        Some(slot)
    );
    let detail = dag.edge_detail(slot).ok_or("missing edge")?;
    assert_eq!(detail.relation, "ATTACHED_TO");
    assert_eq!(detail.provenance, "iam:ListEntitiesForPolicy");
    assert_eq!(detail.from == "start", !reverse);
    assert_eq!(detail.to == "start", reverse);
    Ok(())
}

#[test]
fn fit_keeps_labels_on_a_five_column_map_beside_the_panel() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut cx, root) = dag_widget();
    let mut graph = chain();
    for (from, to) in [("target", "subnet"), ("subnet", "vpc")] {
        graph.nodes.push(Row {
            key: to.into(),
            id: to.into(),
            kind: "AWS::EC2::VPC".into(),
            ..Row::default()
        });
        graph.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            label: "in".into(),
            provenance: "model".into(),
        });
    }
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        dag.set_explored(&mut cx, &graph, Default::default(), false);
        dag.fit_graph(&mut cx);
    }
    draw(&mut cx, &root, dvec2(632.0, 470.0));
    let dag = root.borrow::<DagView>().ok_or("missing graph")?;
    assert_eq!(dag.drawn_node_labels, 5);
    assert_eq!(dag.clipped_node_titles, 0);
    Ok(())
}

#[test]
fn fit_includes_both_ends_of_a_long_neighborhood_even_after_resize()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut cx, root) = dag_widget();
    let mut graph = chain();
    let mut last = String::from("target");
    for index in 0..18 {
        last = extend_chain(&mut graph, last, index);
    }
    let normal = dvec2(632.0, 538.0);
    root.borrow_mut::<DagView>()
        .ok_or("missing graph")?
        .set_explored(&mut cx, &graph, Default::default(), false);
    draw(&mut cx, &root, normal);
    for reduced in [false, true] {
        settle_camera(&mut cx, &root, &last, reduced)?;
        for size in [normal, dvec2(420.0, 216.0), dvec2(905.0, 538.0), normal] {
            assert_fitted_size(&mut cx, &root, size, &last, graph.nodes.len())?;
        }
    }
    Ok(())
}

fn settle_camera(
    cx: &mut Cx,
    root: &WidgetRef,
    last: &str,
    reduced: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
    dag.set_reduced_motion(cx, reduced);
    dag.select_id(cx, last);
    dag.view = dag.view.panned(dvec2(-320.0, 36.0));
    dag.fit_graph(cx);
    for frame in 0..90 {
        if !dag.camera.is_active() {
            break;
        }
        dag.tick(cx, f64::from(frame) / 60.0);
    }
    assert!(!dag.camera.is_active());
    Ok(())
}

fn assert_fitted_size(
    cx: &mut Cx,
    root: &WidgetRef,
    size: DVec2,
    last: &str,
    node_total: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    draw(cx, root, size);
    let dag = root.borrow::<DagView>().ok_or("missing graph")?;
    assert_eq!(dag.selected_id(), Some(last));
    assert_eq!(dag.node_count(), node_total);
    for node in 0..dag.node_count() {
        assert_fitted_node(&dag, size, node)?;
    }
    Ok(())
}

fn assert_fitted_node(
    dag: &DagView,
    size: DVec2,
    node: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let r = dag.dag.rect(node).ok_or("missing node")?;
    let tl = dag.view.to_screen(dag.rect, r.x, r.y);
    let br = dag.view.to_screen(dag.rect, r.right(), r.y + r.height);
    assert!(
        tl.x >= 23.0 && tl.y >= 23.0 && br.x <= size.x - 23.0 && br.y <= size.y - 23.0,
        "node {node} at {tl:?}..{br:?} in {size:?}"
    );
    assert_eq!(super::input::hit_node(dag, (tl + br) * 0.5), Some(node));
    Ok(())
}

#[test]
fn folded_incoming_fan_fits_after_panel_opens_and_keeps_camera_on_expansion()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::explore::{ExploreGraph, canvas};
    let (mut cx, root) = dag_widget();
    let role = "test-lambda-cleanup-rt5jmc-lambda-role";
    let mut rows = vec![Row {
        key: role.into(),
        id: role.into(),
        name: role.into(),
        kind: "AWS::IAM::Role".into(),
        ..Row::default()
    }];
    let mut edges = Vec::new();
    for index in 0..2_556 {
        let function = format!("production-management-lambda-function-{index:04}");
        rows.push(Row {
            key: function.clone(),
            id: function.clone(),
            name: function.clone(),
            kind: "AWS::Lambda::Function".into(),
            ..Row::default()
        });
        edges.push(Edge {
            from: function,
            to: role.into(),
            label: "ASSUMES_ROLE".into(),
            provenance: "reviewed-rule".into(),
        });
    }
    let graph = Graph {
        nodes: rows,
        tag_root: Some(role.into()),
        edges,
        ..Graph::default()
    };
    let mut explore = ExploreGraph::default();
    explore.seed(&canvas::seed_hood(
        &graph,
        graph.nodes.first().ok_or("role missing")?,
    ));
    let (drawn, marks) = canvas::drawn(&explore.visible());
    let stack = marks.stacks.keys().next().ok_or("missing stack")?.clone();
    assert_eq!(drawn.nodes.len(), 10);
    assert_eq!(marks.stacks.get(&stack), Some(&2_548));
    root.borrow_mut::<DagView>()
        .ok_or("missing graph")?
        .set_graph(&mut cx, &chain());
    draw(&mut cx, &root, dvec2(905.0, 538.0));
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        dag.set_explored(&mut cx, &drawn, marks, false);
        dag.select_id(&mut cx, role);
        dag.fit_around(&mut cx, role);
    }
    let normal = dvec2(632.0, 538.0);
    for size in [normal, dvec2(420.0, 216.0), dvec2(905.0, 538.0), normal] {
        assert_folded_size(&mut cx, &root, size, &stack)?;
    }
    let adjusted = {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing graph")?;
        dag.view = dag
            .view
            .zoomed(1.25, normal * 0.5, dag.rect)
            .panned(dvec2(-45.0, 29.0));
        dag.view
    };
    explore.unfold(&stack);
    let (expanded, next_marks) = canvas::drawn(&explore.visible());
    assert!(expanded.nodes.len() > drawn.nodes.len());
    root.borrow_mut::<DagView>()
        .ok_or("missing graph")?
        .set_explored(&mut cx, &expanded, next_marks, true);
    draw(&mut cx, &root, normal);
    let dag = root.borrow::<DagView>().ok_or("missing graph")?;
    assert_eq!(dag.view, adjusted);
    Ok(())
}

fn assert_folded_size(
    cx: &mut Cx,
    root: &WidgetRef,
    size: DVec2,
    stack: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    draw(cx, root, size);
    let dag = root.borrow::<DagView>().ok_or("missing graph")?;
    assert_eq!(dag.drawn_node_labels, 10);
    assert_eq!(dag.clipped_node_titles, 0, "viewport {size:?}");
    assert_eq!(dag.displayed_resources_and_links(), (9, 8));
    assert!(!dag.camera.is_active());
    for node in 0..dag.node_count() {
        assert_folded_card(&dag, size, node, stack)?;
    }
    Ok(())
}

fn assert_folded_card(
    dag: &DagView,
    size: DVec2,
    node: usize,
    stack: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let card = dag.dag.rect(node).ok_or("missing card")?;
    let tl = dag.view.to_screen(dag.rect, card.x, card.y);
    let br = dag
        .view
        .to_screen(dag.rect, card.right(), card.y + card.height);
    let inset = if dag.graph.node(node).is_some_and(|n| n.id() == stack) {
        8.0
    } else {
        0.0
    };
    assert!(
        tl.x >= 16.0
            && tl.y - inset >= 16.0
            && br.x + inset <= size.x - 16.0
            && br.y <= size.y - 24.0
    );
    assert_eq!(super::input::hit_node(dag, (tl + br) * 0.5), Some(node));
    assert_eq!(
        super::input::hit_node(dag, dvec2(br.x - 2.0, br.y - 2.0)),
        Some(node)
    );
    Ok(())
}

#[test]
fn parallel_policy_chips_and_curves_target_the_exact_relation_in_both_directions()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::dag::graph::{DagGraph, NodeKind};
    let (mut cx, root) = dag_widget();
    let mut graph = DagGraph::default();
    graph.set_grid_layout(true);
    for key in ["policy", "function", "role"] {
        graph.add_node(NodeKind::Other, key, key);
    }
    graph.center_kind("role");
    for (from, to, caption) in [
        (0, 2, "Attached to · 16"),
        (0, 2, "Boundary for · 14"),
        (2, 1, "Uses · 2"),
    ] {
        graph.add_relationship_edge(from, to, caption.into(), String::new());
    }
    {
        let mut dag = root.borrow_mut::<DagView>().ok_or("missing ontology")?;
        dag.set_reduced_motion(&mut cx, true);
        dag.set_dag(&mut cx, graph);
        dag.select_id(&mut cx, "role");
    }
    for size in [dvec2(1080., 702.), dvec2(872., 537.), dvec2(1222., 768.)] {
        assert_policy_size(&mut cx, &root, size)?;
    }
    Ok(())
}

fn assert_policy_size(
    cx: &mut Cx,
    root: &WidgetRef,
    size: DVec2,
) -> Result<(), Box<dyn std::error::Error>> {
    draw(cx, root, size);
    let dag = root.borrow::<DagView>().ok_or("missing ontology")?;
    let chips: Vec<_> = dag.rendered_links().collect();
    assert_eq!(chips.len(), 3, "viewport {size:?}");
    for (slot, position) in chips {
        assert_policy_chip(&dag, slot, position)?;
    }
    Ok(())
}

fn assert_policy_chip(
    dag: &DagView,
    slot: usize,
    position: DVec2,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(dag.edge_at(position), Some(slot));
    let edge = dag.dag.edges().get(slot).ok_or("missing edge")?;
    let start = dag.dag.rect(edge.from).ok_or("missing source")?;
    let end = dag.dag.rect(edge.to).ok_or("missing end")?;
    let (from, to, _, _) = dag.routed_anchors(edge.source, start, end);
    assert_eq!(dag.edge_at((from + to) * 0.5), Some(slot));
    Ok(())
}
