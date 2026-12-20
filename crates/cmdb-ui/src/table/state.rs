use crate::data::{Counts, Data, Estate, Filter, Graph, Row};

pub(super) fn apply_filter_enqueue_result(
    data: &mut Data,
    filter: Filter,
    result: Result<(), String>,
) -> bool {
    match result {
        Ok(()) => {
            data.set_filter(filter);
            data.set_error(None);
            data.set_loading(true);
            true
        }
        Err(error) => {
            data.set_loading(false);
            data.set_error(Some(error));
            false
        }
    }
}

/// What happens to the selection when the rows the table shows change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DisplayChange {
    Keep,
    /// The displayed rows are now empty, so nothing stays selected.
    Clear,
    /// Rows came back after an empty display, so the first one is selected,
    /// as a search that finds rows again selects its first row.
    SelectFirst,
}

/// Decides the selection change for a display that was `was_empty` and is now
/// `now_empty`, given whether a row is currently `selected`.
pub(super) fn display_change(was_empty: bool, now_empty: bool, selected: bool) -> DisplayChange {
    match (now_empty, was_empty, selected) {
        (true, _, _) => DisplayChange::Clear,
        (false, true, false) => DisplayChange::SelectFirst,
        _ => DisplayChange::Keep,
    }
}

pub(super) fn apply_selection_enqueue_result(
    data: &mut Data,
    row: Row,
    result: Result<(), String>,
) -> bool {
    match result {
        Ok(()) => data.select_row(row),
        Err(error) => {
            data.set_graph_error(Some(error));
            false
        }
    }
}

pub(super) fn apply_snapshot_data(
    data: &mut Data,
    counts: Counts,
    rows: Vec<Row>,
    total_matching: u64,
    has_more: bool,
    error: Option<String>,
) {
    data.set_loading(false);
    if error.is_some() {
        data.clear_counts();
        data.replace_page(Vec::new(), 0, false);
    } else {
        data.set_counts(counts);
        data.replace_page(rows, total_matching, has_more);
    }
    data.set_graph(Graph::default(), None);
    data.set_error(error);
}

/// Empty input leaves the current view untouched apart from its visible error.
/// Failed evidence, malformed input, or mismatched counts clear the previous
/// successful page and every denominator so stale evidence cannot look verified.
pub(super) fn apply_portable_error_data(data: &mut Data, error: String, preserve_view: bool) {
    data.set_loading(false);
    if !preserve_view {
        data.clear_counts();
        data.replace_page(Vec::new(), 0, false);
        data.set_graph(Graph::default(), Some(error.clone()));
        data.set_estate(Estate::default(), Some(error.clone()));
    }
    data.set_error(Some(error));
}

pub(super) fn apply_graph_data(data: &mut Data, graph: Graph, error: Option<String>) -> bool {
    if graph.tag_root.as_deref().is_some_and(|root| {
        data.selected_row()
            .is_none_or(|selected| selected.key != root)
    }) {
        return false;
    }
    let graph = if error.is_some() {
        Graph::default()
    } else {
        graph
    };
    data.set_graph(graph, error);
    data.reconcile_selected_with_graph();
    true
}

#[cfg(test)]
#[path = "../app/state_tests.rs"]
mod state_tests;

#[cfg(test)]
#[path = "../app/request_state_tests.rs"]
mod request_state_tests;

#[cfg(test)]
mod display_change_tests {
    use super::{DisplayChange, display_change};

    #[test]
    fn given_rows_shown_and_a_row_selected_when_a_window_empties_them_then_the_selection_clears() {
        assert_eq!(display_change(false, true, true), DisplayChange::Clear);
    }

    #[test]
    fn given_an_empty_display_that_stays_empty_when_a_row_is_selected_then_it_clears() {
        assert_eq!(display_change(true, true, true), DisplayChange::Clear);
        assert_eq!(display_change(true, true, false), DisplayChange::Clear);
    }

    #[test]
    fn given_an_empty_display_when_rows_come_back_with_no_selection_then_the_first_row_is_selected()
    {
        assert_eq!(
            display_change(true, false, false),
            DisplayChange::SelectFirst
        );
    }

    #[test]
    fn given_rows_shown_and_still_shown_then_the_selection_is_kept() {
        assert_eq!(display_change(false, false, true), DisplayChange::Keep);
        assert_eq!(display_change(false, false, false), DisplayChange::Keep);
    }
}
