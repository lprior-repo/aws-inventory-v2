use super::*;
use crate::data::{Counts, Graph, Row};
use crate::worker::tests::{expansion_probe, real::fixtures::TestResult};

fn row(id: &str) -> Row {
    Row {
        account: "111111111111".into(),
        region: "us-east-1".into(),
        kind: "AWS::EC2::VPC".into(),
        id: id.into(),
        key: format!("key-{id}"),
        name: id.into(),
        ..Row::default()
    }
}

#[test]
fn later_page_replaces_the_fallback_graph_only_when_selection_changes() -> TestResult {
    let mut cx = Cx::new(Box::new(|_, _| {}));
    let mut app = cx.with_vm(|vm| {
        vm.capture_errors();
        let value = <App as AppMain>::script_mod(vm);
        let mut app = App::script_from_value(vm, value);
        <App as AppMain>::after_new_from_script(vm, &mut app);
        app
    });
    let errors = cx.with_vm(|vm| vm.take_errors());
    assert!(errors.is_empty(), "{errors:?}");
    for restore in [false, true] {
        let (worker, mut next_expansion) = expansion_probe();
        app.worker = Some(worker);
        let widget = app.table(&mut cx);
        let wanted = row("wanted");
        let fallback = row("fallback");
        let graph = Graph {
            tag_root: Some(fallback.key.clone()),
            nodes: vec![fallback.clone(), row("neighbor")],
            ..Graph::default()
        };
        let filter = {
            let mut table = widget
                .borrow_mut::<ResourceTable>()
                .ok_or("missing table")?;
            table.apply_snapshot(
                &mut cx,
                Counts::default(),
                vec![wanted.clone()],
                1,
                false,
                None,
            );
            table.apply_snapshot(
                &mut cx,
                Counts::default(),
                vec![fallback.clone()],
                2,
                true,
                None,
            );
            assert!(table.apply_graph(&mut cx, graph.clone(), None));
            table.begin_more().ok_or("missing continuation")?
        };
        let page = |next_filter| WorkerEvent::PageMore {
            filter: next_filter,
            rows: vec![if restore {
                wanted.clone()
            } else {
                row("other")
            }],
            has_more: false,
            error: None,
        };
        app.apply_worker_event(
            &mut cx,
            page(Filter {
                query: "stale".into(),
                ..filter.clone()
            }),
        );
        assert_eq!(app.selected_row(&mut cx), Some(fallback.clone()));
        assert!(next_expansion().is_none());
        app.apply_worker_event(&mut cx, page(filter.clone()));
        if restore {
            assert_eq!(app.selected_row(&mut cx), Some(wanted.clone()));
            assert_eq!(
                next_expansion().map(|node| node.id),
                Some(wanted.id.clone())
            );
            let mut table = widget
                .borrow_mut::<ResourceTable>()
                .ok_or("missing table")?;
            assert!(!table.apply_graph(&mut cx, graph.clone(), None));
            assert_eq!(table.graph().nodes, vec![wanted.clone()]);
        } else {
            assert_eq!(app.selected_row(&mut cx), Some(fallback));
            assert_eq!(
                widget
                    .borrow::<ResourceTable>()
                    .ok_or("missing table")?
                    .graph(),
                graph
            );
        }
        app.apply_worker_event(&mut cx, page(filter));
        assert!(next_expansion().is_none());
    }
    Ok(())
}
