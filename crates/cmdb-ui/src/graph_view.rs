use makepad_widgets::{
    Actions, Cx, LabelWidgetRefExt, LiveId, TextInputWidgetRefExt, WidgetRef, ids,
};
#[cfg(test)]
use makepad_widgets::{ButtonWidgetRefExt, ScriptNew, ViewWidgetRefExt, WidgetActionCxExt};

use crate::dag::widget::{DagOpenAction, DagSelectAction, DagView};
use crate::data::Graph;
use crate::explore::canvas::Marks;
use crate::table::ResourceTable;

pub(crate) struct Explored<'a> {
    pub graph: &'a Graph,
    pub error: Option<&'a str>,
    pub marks: &'a Marks,
    pub keep_camera: bool,
    pub stack: Option<String>,
}

pub(crate) fn sync(
    ui: &WidgetRef,
    cx: &mut Cx,
    source: &str,
    overlay: Option<(&Graph, &str)>,
    direction: crate::map_filter::Direction,
    explored: Option<Explored<'_>>,
) {
    let table_ref = ui.widget(cx, ids!(table));
    let Some(table) = table_ref.borrow::<ResourceTable>() else {
        return;
    };
    let selected = selected_key(&table, explored.as_ref());
    sync_controls(ui, cx, direction, overlay.is_none());
    let mut filter_status = String::new();
    let neighborhood;
    let mut filtered = None;
    let (view, label) = match overlay {
        Some((graph, label)) => (graph, label.to_owned()),
        None => {
            neighborhood = match explored.as_ref() {
                Some(present_explored) => std::borrow::Cow::Borrowed(present_explored.graph),
                None => table.visual_graph_ref(),
            };
            filtered = crate::map_filter::filtered(
                &neighborhood,
                selected.as_deref(),
                direction,
                &ui.text_input(cx, ids!(map_relation)).text(),
            );
            filter_status = matching_filter_status(filtered.as_ref());
            let status = display_status(&table, explored.as_ref());
            (neighborhood.as_ref(), format!("{source} · {status}"))
        }
    };
    let show_tags = filtered.is_none();
    let mut update = DagUpdate {
        graph: view,
        filtered,
        selected: selected.as_deref(),
        evidence: overlay.is_some(),
        explored: explored.as_ref(),
    };
    let counts = update_dag(ui, cx, &mut update);
    let text = graph_text(label, filter_status, view, show_tags, counts);
    ui.label(cx, ids!(graph_counts)).set_text(cx, &text);
}

fn selected_key(table: &ResourceTable, explored: Option<&Explored<'_>>) -> Option<String> {
    explored
        .and_then(|item_explored| item_explored.stack.clone())
        .or_else(|| table.selected_key())
}

fn sync_controls(
    ui: &WidgetRef,
    cx: &mut Cx,
    direction: crate::map_filter::Direction,
    neighborhood: bool,
) {
    for id in [
        ids!(map_filters),
        ids!(explore_actions),
        ids!(explore_bar),
        ids!(map_gesture_hint),
    ] {
        ui.widget(cx, id).set_visible(cx, neighborhood);
    }
    ui.widget(cx, ids!(map_direction))
        .set_text(cx, direction.label());
}

fn graph_text(
    mut label: String,
    filter_status: String,
    view: &Graph,
    show_tags: bool,
    (back, dropped): (usize, usize),
) -> String {
    label.push_str(&filter_status);
    if show_tags && let Some(affiliation) = view.tag_affiliations.first() {
        label.push_str(&format!(
            " · {} live tag affiliations · provenance: {}",
            view.tag_affiliations.len(),
            affiliation.provenance,
        ));
    }
    if back > 0 {
        label.push_str(&format!(" · {back} back edges"));
    }
    if dropped > 0 {
        label.push_str(&format!(" · {dropped} truncated"));
    }
    label
}

fn matching_filter_status(filtered: Option<&crate::data::FilteredGraph<'_>>) -> String {
    let Some(graph) = filtered else {
        return String::new();
    };
    let count = graph
        .edges
        .iter()
        .filter(|edge| crate::explore::canvas::is_relationship(edge))
        .count();
    let noun = if count == 1 { "edge" } else { "edges" };
    format!(" · showing {count} matching {noun}")
}

fn display_status(table: &ResourceTable, explored: Option<&Explored<'_>>) -> String {
    match explored {
        Some(present_explored) => crate::data::graph_display_status(
            present_explored.graph,
            present_explored.error,
            crate::data::GraphContext::Explored,
        ),
        None => table.graph_status(),
    }
}

struct DagUpdate<'a> {
    graph: &'a Graph,
    filtered: Option<crate::data::FilteredGraph<'a>>,
    selected: Option<&'a str>,
    evidence: bool,
    explored: Option<&'a Explored<'a>>,
}

fn update_dag(ui: &WidgetRef, cx: &mut Cx, update: &mut DagUpdate<'_>) -> (usize, usize) {
    let dag_ref = ui.widget(cx, ids!(dag));
    let Some(mut dag) = dag_ref.borrow_mut::<DagView>() else {
        return (0, 0);
    };
    if update.evidence {
        dag.set_evidence(cx, update.graph);
    } else if let Some(present_explored) = update.explored {
        set_explored_graph(&mut dag, cx, present_explored, update.filtered.take());
    } else if let Some(view) = update.filtered.take() {
        dag.set_filtered(cx, view);
    } else {
        dag.set_graph(cx, update.graph);
    }
    if let Some(key) = update.selected {
        if !dag.select_id(cx, key) && dag.selected_id() != Some(key) {
            dag.clear_selection(cx);
        }
    } else {
        dag.clear_selection(cx);
    }
    (
        dag.back_edge_count(),
        dag.dropped_nodes().saturating_add(dag.dropped_edges()),
    )
}

fn set_explored_graph(
    dag: &mut DagView,
    cx: &mut Cx,
    explored: &Explored<'_>,
    filtered: Option<crate::data::FilteredGraph<'_>>,
) {
    let marks = explored.marks.clone();
    if let Some(view) = filtered {
        dag.set_filtered_explored(cx, view, marks);
    } else {
        dag.set_explored(cx, explored.graph, marks, explored.keep_camera);
    }
}

pub(crate) fn click_id(ui: &WidgetRef, cx: &mut Cx, actions: &Actions) -> Option<Option<String>> {
    ui.widget(cx, ids!(dag))
        .filter_actions(actions)
        .find_map(|item| {
            item.action
                .downcast_ref::<DagSelectAction>()
                .map(|select| select.id.clone())
        })
}

pub(crate) fn open_id(ui: &WidgetRef, cx: &mut Cx, actions: &Actions) -> Option<String> {
    let dag = ui.widget(cx, ids!(dag));
    dag.filter_actions(actions)
        .find_map(|item| item.cast::<DagOpenAction>().id)
}

#[cfg(test)]
mod fixture {
    use makepad_widgets::*;

    script_mod! {
        use mod.prelude.widgets.*
        use mod.widgets.*

        mod.widgets.GraphViewFixture = View{
            width: 800 height: 600
            flow: Down
            table := mod.widgets.ResourceTable{width: Fill height: 100}
            map_filters := View{
                width: Fit height: Fit
                flow: Right
                map_direction := mod.widgets.InspectorAction{text: "All directions"}
                map_relation := mod.widgets.FilterInput{width: 220 height: 30}
            }
            explore_actions := View{width: Fit height: Fit}
            explore_bar := View{width: Fill height: Fit}
            dag := mod.widgets.DagView{width: Fill height: 200}
            map_gesture_hint := Label{width: Fill height: Fit text: "Double-click to expand"}
            graph_counts := Label{width: Fill height: Fit text: ""}
        }

        mod.widgets.GraphViewFixture{}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Edge, Row};
    use crate::map_filter::Direction;
    use crate::worker::tests::isolation::supervised;
    use crate::worker::tests::real::fixtures::TestResult;

    fn view() -> TestResult<(Cx, WidgetRef)> {
        let mut cx = Cx::new(Box::new(|_, _| {}));
        let ui = cx.with_vm(|vm| {
            vm.capture_errors();
            makepad_widgets::script_mod(vm);
            crate::symmetry::script_mod(vm);
            crate::templates::script_mod(vm);
            crate::table::script_mod(vm);
            crate::dag::script_mod(vm);
            let value = super::fixture::script_mod(vm);
            WidgetRef::script_from_value(vm, value)
        });
        let errors = cx.with_vm(|vm| vm.take_errors());
        assert!(errors.is_empty(), "graph view widget tree: {errors:?}");
        Ok((cx, ui))
    }

    fn row(key: &str) -> Row {
        Row {
            key: key.to_owned(),
            id: key.to_owned(),
            name: key.to_owned(),
            ..Default::default()
        }
    }

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: "uses".to_owned(),
            provenance: "model".to_owned(),
        }
    }

    fn chain() -> Graph {
        Graph {
            nodes: vec![row("a"), row("b"), row("c")],
            edges: vec![edge("a", "b"), edge("b", "c")],
            ..Default::default()
        }
    }

    fn with_table<T>(
        ui: &WidgetRef,
        cx: &mut Cx,
        job: impl FnOnce(&mut ResourceTable, &mut Cx) -> T,
    ) -> TestResult<T> {
        let table = ui.widget(cx, ids!(table));
        let mut resolved_table = table.borrow_mut::<ResourceTable>().ok_or("missing table")?;
        Ok(job(&mut resolved_table, cx))
    }

    fn dag<T>(ui: &WidgetRef, cx: &mut Cx, job: impl FnOnce(&DagView) -> T) -> TestResult<T> {
        let widget = ui.widget(cx, ids!(dag));
        let dag = widget.borrow::<DagView>().ok_or("missing DAG")?;
        Ok(job(&dag))
    }

    fn counts(ui: &WidgetRef, cx: &mut Cx) -> String {
        ui.label(&cx, ids!(graph_counts)).text()
    }

    fn select_and_load(ui: &WidgetRef, cx: &mut Cx, graph: Graph) -> TestResult {
        with_table(ui, cx, |table, item_cx| {
            table.apply_selection_result(item_cx, row("a"), Ok(()));
            table.apply_graph(item_cx, graph, None);
        })
    }

    fn select(ui: &WidgetRef, cx: &mut Cx) -> TestResult {
        with_table(ui, cx, |table, item_cx| {
            table.apply_selection_result(item_cx, row("a"), Ok(()));
        })
    }

    #[test]
    fn sync_with_no_selection_tells_the_user_how_to_expand_a_graph() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · Select a resource to expand its graph neighbors"
            );
            assert_eq!(dag(&ui, &mut cx, |dag| dag.node_count())?, 0);
            Ok(())
        })
    }

    #[test]
    fn sync_reports_the_supplied_graph_instead_of_stale_table_status() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            with_table(&ui, &mut cx, |table, item_cx| {
                table.apply_graph(item_cx, Graph::default(), Some("fixture outage".into()));
            })?;
            let graph = chain();
            let marks = Marks::default();
            sync(
                &ui,
                &mut cx,
                "PostgreSQL",
                None,
                Direction::All,
                Some(Explored {
                    graph: &graph,
                    error: None,
                    marks: &marks,
                    keep_camera: false,
                    stack: Some("a".into()),
                }),
            );
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 3 nodes · 2 relationships · model(2)"
            );
            Ok(())
        })
    }

    #[test]
    fn explored_filter_matching_nothing_preserves_relationship_presentation() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            let graph = chain();
            let mut marks = Marks::default();
            marks.pinned.insert("a".to_owned());
            ui.text_input(&cx, ids!(map_relation))
                .set_text(&mut cx, "no such relation");
            sync(
                &ui,
                &mut cx,
                "PostgreSQL",
                None,
                Direction::All,
                Some(Explored {
                    graph: &graph,
                    error: None,
                    marks: &marks,
                    keep_camera: false,
                    stack: Some("a".into()),
                }),
            );
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 3 nodes · 2 relationships · model(2) · showing 0 matching edges"
            );
            let (nodes, edges, selected) = dag(&ui, &mut cx, |dag| {
                (
                    dag.node_count(),
                    dag.edge_count(),
                    dag.selected_id().map(str::to_owned),
                )
            })?;
            assert_eq!(selected, Some("a".to_owned()));
            assert_eq!((nodes, edges), (1, 0));
            Ok(())
        })
    }

    #[test]
    fn sync_with_an_empty_loaded_graph_keeps_the_selection_hint() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            with_table(&ui, &mut cx, |table, item_cx| {
                table.apply_graph(item_cx, Graph::default(), None);
            })?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · Select a resource to expand its graph neighbors"
            );
            assert_eq!(dag(&ui, &mut cx, |dag| dag.node_count())?, 0);
            Ok(())
        })
    }

    #[test]
    fn sync_with_a_selection_but_no_graph_data_says_so() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select(&ui, &mut cx)?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · No graph data loaded for the selected resource"
            );
            Ok(())
        })
    }

    #[test]
    fn sync_with_a_loaded_graph_reports_nodes_edges_and_provenance() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            let graph = Graph {
                nodes: vec![row("a"), row("b")],
                edges: vec![edge("a", "b")],
                ..Default::default()
            };
            select_and_load(&ui, &mut cx, graph)?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 2 nodes · 1 relationship · model(1)"
            );
            assert_eq!(dag(&ui, &mut cx, |dag| dag.node_count())?, 2);
            assert_eq!(dag(&ui, &mut cx, |dag| dag.edge_count())?, 1);
            assert!(ui.view(&cx, ids!(map_filters)).visible());
            assert_eq!(ui.button(&cx, ids!(map_direction)).text(), "All directions");
            Ok(())
        })
    }

    #[test]
    fn sync_keeps_the_selected_resource_highlighted_in_the_dag() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, chain())?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                dag(&ui, &mut cx, |dag| dag.selected_id().map(str::to_owned))?,
                Some("a".to_owned())
            );
            Ok(())
        })
    }

    #[test]
    fn sync_with_a_cleared_selection_removes_the_dag_highlight() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, chain())?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            with_table(&ui, &mut cx, |table, item_cx| {
                table.clear_selection(item_cx);
            })?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                dag(&ui, &mut cx, |dag| dag.selected_id().map(str::to_owned))?,
                None
            );
            Ok(())
        })
    }

    #[test]
    fn sync_with_an_offline_graph_reports_the_outage_and_drops_every_relationship() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, chain())?;
            with_table(&ui, &mut cx, |table, item_cx| {
                table.apply_graph(item_cx, Graph::default(), Some("fixture outage".to_owned()));
            })?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · Graph offline · fixture outage"
            );
            let (nodes, edges, selected) = dag(&ui, &mut cx, |dag| {
                (
                    dag.node_count(),
                    dag.edge_count(),
                    dag.selected_id().map(str::to_owned),
                )
            })?;
            assert_eq!(selected, Some("a".to_owned()));
            assert_eq!((nodes, edges), (4, 3));
            Ok(())
        })
    }

    #[test]
    fn sync_with_a_truncated_fallback_graph_appends_both_qualifiers() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            let graph = Graph {
                nodes: vec![row("a"), row("b")],
                edges: vec![edge("a", "b")],
                truncated: true,
                postgres_fallback: true,
                ..Default::default()
            };
            select_and_load(&ui, &mut cx, graph)?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 2 nodes · 1 relationship · model(1) · direct relationships only · neighborhood truncated by query limits"
            );
            Ok(())
        })
    }

    #[test]
    fn sync_with_an_overlay_replaces_the_label_and_hides_the_filters() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, Graph::default())?;
            let overlay = chain();
            sync(
                &ui,
                &mut cx,
                "PostgreSQL",
                Some((&overlay, "Directed path found · 2 hops")),
                Direction::All,
                None,
            );
            assert_eq!(counts(&ui, &mut cx), "Directed path found · 2 hops");
            assert_eq!(dag(&ui, &mut cx, |dag| dag.edge_count())?, 2);
            let neighborhood = [
                ui.widget(&cx, ids!(map_filters)),
                ui.widget(&cx, ids!(explore_actions)),
                ui.widget(&cx, ids!(explore_bar)),
                ui.widget(&cx, ids!(map_gesture_hint)),
            ];
            assert!(neighborhood.iter().all(|widget| !widget.visible()));
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert!(neighborhood.iter().all(|widget| widget.visible()));
            Ok(())
        })
    }

    #[test]
    fn sync_with_an_outgoing_filter_reports_the_matching_edge_count() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, chain())?;
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::Outgoing, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 3 nodes · 2 relationships · model(2) · showing 1 matching edge"
            );
            assert_eq!(dag(&ui, &mut cx, |dag| dag.node_count())?, 2);
            assert_eq!(dag(&ui, &mut cx, |dag| dag.edge_count())?, 1);
            assert_eq!(ui.widget(&cx, ids!(map_direction)).text(), "Outgoing");
            Ok(())
        })
    }

    #[test]
    fn sync_with_a_filter_matching_nothing_keeps_the_selection_and_drops_every_relationship()
    -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            select_and_load(&ui, &mut cx, chain())?;
            ui.text_input(&cx, ids!(map_relation))
                .set_text(&mut cx, "no such relation");
            sync(&ui, &mut cx, "PostgreSQL", None, Direction::All, None);
            assert_eq!(
                counts(&ui, &mut cx),
                "PostgreSQL · 3 nodes · 2 relationships · model(2) · showing 0 matching edges"
            );
            let (nodes, edges, selected) = dag(&ui, &mut cx, |dag| {
                (
                    dag.node_count(),
                    dag.edge_count(),
                    dag.selected_id().map(str::to_owned),
                )
            })?;
            assert_eq!(selected, Some("a".to_owned()));
            assert_eq!((nodes, edges), (4, 3));
            Ok(())
        })
    }

    #[test]
    fn click_id_reads_a_dag_selection_action_and_ignores_other_actions() -> TestResult {
        supervised(|| {
            let (mut cx, ui) = view()?;
            let uid = ui.widget(&cx, ids!(dag)).widget_uid();
            let actions = cx.capture_actions(|inner_cx| {
                inner_cx.widget_action(
                    uid,
                    DagSelectAction {
                        id: Some("node-7".to_owned()),
                    },
                )
            });
            assert_eq!(
                click_id(&ui, &mut cx, &actions),
                Some(Some("node-7".to_owned()))
            );
            assert_eq!(click_id(&ui, &mut cx, &[]), None);
            let other = cx.capture_actions(|inner_cx| {
                inner_cx.widget_action(
                    uid,
                    DagOpenAction {
                        id: Some("node-7".into()),
                    },
                );
                inner_cx.widget_action(uid, crate::dag::widget::DagEdgeAction { slot: Some(2) });
            });
            assert_eq!(click_id(&ui, &mut cx, &other), None);
            let clear = cx.capture_actions(|inner_cx| {
                inner_cx.widget_action(uid, crate::dag::widget::DagEdgeAction { slot: Some(2) });
                inner_cx.widget_action(uid, DagSelectAction { id: None });
            });
            assert_eq!(click_id(&ui, &mut cx, &clear), Some(None));
            Ok(())
        })
    }
}
