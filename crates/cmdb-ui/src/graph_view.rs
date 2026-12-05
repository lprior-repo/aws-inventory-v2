use makepad_widgets::*;

use crate::dag::widget::{DagSelectAction, DagView};
use crate::data::Graph;
use crate::table::ResourceTable;

pub(crate) fn sync(
    ui: &WidgetRef,
    cx: &mut Cx,
    source: &str,
    overlay: Option<(&Graph, &str)>,
    direction: crate::map_filter::Direction,
) {
    let table_ref = ui.widget(cx, ids!(table));
    let Some(table) = table_ref.borrow::<ResourceTable>() else {
        return;
    };
    let selected = table.selected_key();
    ui.view(cx, ids!(map_filters))
        .set_visible(cx, overlay.is_none());
    ui.button(cx, ids!(map_direction))
        .set_text(cx, direction.label());
    let mut filter_status = String::new();
    let neighborhood;
    let filtered;
    let (view, label) = match overlay {
        Some((graph, label)) => (graph, label.to_owned()),
        None => {
            neighborhood = table.visual_graph_ref();
            filtered = crate::map_filter::filtered(
                &neighborhood,
                selected.as_deref(),
                direction,
                &ui.text_input(cx, ids!(map_relation)).text(),
            );
            if let Some(graph) = &filtered {
                let count = graph.edges.len();
                let noun = if count == 1 { "edge" } else { "edges" };
                filter_status = format!(" · showing {count} matching {noun}");
            }
            (
                filtered.as_ref().unwrap_or(&neighborhood),
                format!("{source} · {}", table.graph_status()),
            )
        }
    };
    let (back, dropped) = update_dag(ui, cx, view, selected.as_deref());
    let mut text = label;
    text.push_str(&filter_status);
    if let Some(affiliation) = view.tag_affiliations.first() {
        text.push_str(&format!(
            " · {} live tag affiliations · provenance: {}",
            view.tag_affiliations.len(),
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
) -> (usize, usize) {
    let dag_ref = ui.widget(cx, ids!(dag));
    let Some(mut dag) = dag_ref.borrow_mut::<DagView>() else {
        return (0, 0);
    };
    dag.set_graph(cx, graph);
    if let Some(key) = selected {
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

pub(crate) fn click_id(ui: &WidgetRef, cx: &mut Cx, actions: &Actions) -> Option<Option<String>> {
    let uid = ui.widget(cx, ids!(dag)).widget_uid();
    let item = actions.find_widget_action(uid)?;
    Some(item.cast::<DagSelectAction>().id)
}
