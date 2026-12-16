use super::DagView;
use crate::data::{Edge, Graph, Row};
use makepad_widgets::{makepad_draw::cx_draw::CxDraw, test_cx::checkout_test_cx, *};

fn draw(cx: &mut Cx, root: &WidgetRef, size: DVec2) {
    let pass = DrawPass::new(cx);
    let mut list = DrawList2d::new(cx);
    pass.set_size(cx, size);
    let event = DrawEvent::default();
    let mut draw = CxDraw::new(cx, &event);
    let mut cx = Cx2d::new(&mut draw);
    cx.begin_pass(&pass, None);
    list.begin_always(&mut cx);
    cx.begin_root_turtle(size, Layout::flow_down());
    root.draw_all(&mut cx, &mut Scope::empty());
    cx.end_pass_sized_turtle();
    list.end(&mut cx);
    cx.end_pass(&pass);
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

#[test]
fn evidence_frames_both_endpoints_on_first_draw_and_keeps_user_pan_on_refresh()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cx = checkout_test_cx(|vm| {
        makepad_widgets::script_mod(vm);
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
