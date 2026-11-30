use makepad_widgets::*;

use crate::dag::widget::{DagSelectAction, DagView};
use crate::data::Graph;
use crate::table::ResourceTable;

pub(crate) fn sync(ui: &WidgetRef, cx: &mut Cx) {
    let table_ref = ui.widget(cx, ids!(table));
    let (graph, selected, status) = {
        let Some(table) = table_ref.borrow::<ResourceTable>() else {
            return;
        };
        (table.graph(), table.selected_key(), table.graph_status())
    };
    let (nodes, edges, back, dropped) = update_dag(ui, cx, &graph, selected.as_deref());
    let mut text = if graph.nodes.is_empty() {
        status
    } else {
        format!("{nodes} visual nodes · {edges} visual edges · {status}")
    };
    if let Some(affiliation) = graph.tag_affiliations.first() {
        text.push_str(&format!(
            " · {} live tag affiliations · provenance: {}",
            graph.tag_affiliations.len(),
            affiliation.provenance,
        ));
    }
    if back > 0 {
        text.push_str(&format!(" · {back} back edges"));
    }
    if dropped > 0 {
        text.push_str(&format!(" · {dropped} truncated"));
    }
    ui.label(cx, ids!(graph_counts)).set_text(cx, &text);
}

fn update_dag(
    ui: &WidgetRef,
    cx: &mut Cx,
    graph: &Graph,
    selected: Option<&str>,
) -> (usize, usize, usize, usize) {
    let dag_ref = ui.widget(cx, ids!(dag));
    let Some(mut dag) = dag_ref.borrow_mut::<DagView>() else {
        return (graph.nodes.len(), graph.edges.len(), 0, 0);
    };
    dag.set_graph(cx, graph);
    if let Some(key) = selected {
        dag.select_id(cx, key);
    } else {
        dag.clear_selection(cx);
    }
    (
        dag.node_count(),
        dag.edge_count(),
        dag.back_edge_count(),
        dag.dropped_nodes().saturating_add(dag.dropped_edges()),
    )
}

pub(crate) fn click_id(ui: &WidgetRef, cx: &mut Cx, actions: &Actions) -> Option<Option<String>> {
    let uid = ui.widget(cx, ids!(dag)).widget_uid();
    let item = actions.find_widget_action(uid)?;
    Some(item.cast::<DagSelectAction>().id)
}
