//! Saved investigations panel: saved filters, bookmarked resources, and their
//! selection, navigation and empty states.
use super::{Bookmark, EMPTY_NAME_REASON, SaveOutcome, SavedView, Workspace, compare};
use crate::data::{Filter, Row};
use cmdb_ui::investigate::remember_slot;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use makepad_widgets::*;

/// Height of one saved-filter or bookmark row, and of a list's empty-state row.
const ROW_HEIGHT: f64 = 64.0;
/// A list grows with its entries up to this many rows, then scrolls.
const MAX_VISIBLE_ROWS: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkflowAction {
    ApplyFilter(Filter),
    ExportLoadedRows,
    OpenResource(Bookmark),
}

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*
    // Panel actions are the inspector's quiet button. A card's main action is the
    // primary face; disabled actions keep their shape and draw their text faint.
    let PanelAction = mod.widgets.InspectorAction{
        draw_text +: {color_disabled: mod.tokens.text_faint}
        draw_bg +: {color_disabled: mod.tokens.surface border_color_disabled: mod.tokens.border_subtle}
    }
    let PanelPrimary = PanelAction{
        draw_bg +: {
            color: mod.tokens.surface_selected
            color_hover: mod.tokens.surface_hover
            border_color: mod.tokens.accent
            border_color_hover: mod.tokens.accent
        }
        draw_text +: {color: mod.tokens.text_strong color_hover: mod.tokens.text_strong}
    }
    let SavedInvestigationRow = View{
        width: Fill height: 64 flow: Down spacing: 0
        row_head := RoundedView{width: Fill height: 63 new_batch: true flow: Right spacing: 9 padding: Inset{left: 9 right: 8 top: 8 bottom: 8} align: Align{y: 0.5} cursor: MouseCursor.Default
            draw_bg.color: mod.tokens.surface draw_bg.border_color: mod.tokens.surface_hover draw_bg.border_radius: theme.radius_s
            View{width: 3 height: 40 selected_mark := SolidView{width: 3 height: 40 draw_bg.color: mod.tokens.accent visible: false}}
            mod.widgets.IconStack{}
            View{width: Fill height: Fit flow: Down spacing: 3
                row_name := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_m}
                row_filter := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
            }
            select_row := PanelAction{text: "Select"}
        }
        SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}
    }
    let BookmarkInvestigationRow = View{
        width: Fill height: 64 flow: Down spacing: 0
        row_head := RoundedView{width: Fill height: 63 new_batch: true flow: Right spacing: 9 padding: Inset{left: 9 right: 8 top: 8 bottom: 8} align: Align{y: 0.5} cursor: MouseCursor.Default
            draw_bg.color: mod.tokens.surface draw_bg.border_color: mod.tokens.surface_hover draw_bg.border_radius: theme.radius_s
            View{width: 3 height: 40 selected_mark := SolidView{width: 3 height: 40 draw_bg.color: mod.tokens.accent visible: false}}
            mod.widgets.IconPin{}
            View{width: Fill height: Fit flow: Down spacing: 3
                row_resource := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_m}
                row_scope := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
            }
            select_row := PanelAction{text: "Select"}
        }
        SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}
    }
    let InvestigationListEmpty = View{width: Fill height: 64 padding: Inset{left: 12 right: 12} align: Align{x: 0.5 y: 0.5}
        empty_label := Label{width: Fit height: Fit max_lines: 2 text: "No matching entries" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
    }
    mod.widgets.WorkflowPanelBase = #(WorkflowPanel::register_widget(vm))
    mod.widgets.WorkflowPanel = set_type_default() do mod.widgets.WorkflowPanelBase{
        width: Fill height: Fill flow: Down spacing: 12
        padding: Inset{left: 28 right: 28 top: 20 bottom: 18}
        draw_bg +: {color: mod.tokens.bg}
        View{width: Fill height: Fit flow: Down spacing: 4
            View{width: Fill height: Fit flow: Right spacing: 14 align: Align{y: 0.5}
                Label{text: "Saved investigations" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_title_m}
                status := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "Saved on this device only." draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
            }
            Label{text: "Keep useful filters and compare bookmarked resource observations." draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_m}
        }
        RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
            draw_bg.color: mod.tokens.surface draw_bg.border_color: mod.tokens.surface_hover draw_bg.border_radius: theme.radius_s
            Label{text: "CURRENT INVENTORY" draw_text.color: mod.tokens.accent draw_text.text_style: theme.font_body_s}
            View{width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
                save_name := mod.widgets.FilterInput{width: Fill height: 38 empty_text: "Name this filter"}
                save_view := PanelPrimary{text: "Save current filter" enabled: false}
                bookmark_current := PanelAction{text: "Bookmark selected resource" enabled: false}
                export_loaded := PanelAction{text: "Copy loaded rows (TSV)"}
            }
        }
        View{width: Fill height: Fit flow: Right spacing: 16
            RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
                draw_bg.color: mod.tokens.surface draw_bg.border_color: mod.tokens.surface_hover draw_bg.border_radius: theme.radius_s
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    Label{text: "SAVED FILTERS" draw_text.color: mod.tokens.accent draw_text.text_style: theme.font_body_m}
                    RoundedView{width: Fit height: Fit padding: Inset{left: 7 right: 7 top: 2 bottom: 2} draw_bg.color: mod.tokens.surface_raised draw_bg.border_color: mod.tokens.border draw_bg.border_radius: 9
                        view_count := Label{text: "0" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    }
                }
                saved_search := mod.widgets.FilterInput{width: Fill height: 38 empty_text: "Search saved filters"}
                saved_rows := PortalList{width: Fill height: 64 scroll_bar: ScrollBar{} Row := CachedView{SavedInvestigationRow{}} Empty := CachedView{InvestigationListEmpty{}}}
                selected_view := Label{width: Fill height: Fit visible: false text: "" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_m}
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    previous_view := PanelAction{text: "‹ Previous" enabled: false}
                    next_view := PanelAction{text: "Next ›" enabled: false}
                    apply_view := PanelPrimary{text: "Apply filter" enabled: false}
                }
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    rename_name := mod.widgets.FilterInput{width: Fill height: 38 empty_text: "Rename selected filter"}
                    rename_view := PanelAction{text: "Rename" enabled: false}
                    delete_view := PanelAction{text: "Delete" enabled: false}
                }
            }
            RoundedView{width: Fill height: Fit flow: Down spacing: 10 padding: Inset{left: 16 right: 16 top: 14 bottom: 14}
                draw_bg.color: mod.tokens.surface draw_bg.border_color: mod.tokens.surface_hover draw_bg.border_radius: theme.radius_s
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    Label{text: "BOOKMARKED RESOURCES" draw_text.color: mod.tokens.accent draw_text.text_style: theme.font_body_m}
                    RoundedView{width: Fit height: Fit padding: Inset{left: 7 right: 7 top: 2 bottom: 2} draw_bg.color: mod.tokens.surface_raised draw_bg.border_color: mod.tokens.border draw_bg.border_radius: 9
                        bookmark_count := Label{text: "0" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    }
                }
                bookmark_search := mod.widgets.FilterInput{width: Fill height: 38 empty_text: "Search by ID, name, account, region, or kind"}
                bookmark_rows := PortalList{width: Fill height: 64 scroll_bar: ScrollBar{} Row := CachedView{BookmarkInvestigationRow{}} Empty := CachedView{InvestigationListEmpty{}}}
                selected_bookmark := Label{width: Fill height: Fit visible: false text: "" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_m}
                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                    previous_bookmark := PanelAction{text: "‹ Previous" enabled: false}
                    next_bookmark := PanelAction{text: "Next ›" enabled: false}
                    compare_bookmark := PanelPrimary{text: "Investigate bookmark" enabled: false}
                    delete_bookmark := PanelAction{text: "Remove" enabled: false}
                }
                comparison := Label{width: Fill height: Fit max_lines: 2 visible: false text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct WorkflowPanel {
    #[deref]
    view: View,
    #[rust]
    workspace: Workspace,
    #[rust]
    current: Option<Row>,
    #[rust]
    current_filter: Filter,
    #[rust]
    view_index: usize,
    #[rust]
    bookmark_index: usize,
    #[rust]
    status_text: String,
    #[rust]
    initialized: bool,
    #[rust]
    view_matches: Vec<usize>,
    #[rust]
    bookmark_matches: Vec<usize>,
    #[rust]
    view_pressed: Option<usize>,
    #[rust]
    bookmark_pressed: Option<usize>,
    #[rust]
    last_view_query: String,
    #[rust]
    last_bookmark_query: String,
    #[rust]
    matches_generation: Option<u64>,
    /// Row counts last applied to the saved-filter and bookmark list heights.
    #[rust]
    list_rows: [Option<u32>; 2],
    /// Saved-filter and bookmark entries under the pointer, by storage index.
    #[rust]
    view_hover: Option<usize>,
    /// The hover state each saved-filter row slot last painted.
    #[rust]
    view_painted: Vec<Option<bool>>,
    #[rust]
    bookmark_hover: Option<usize>,
    /// The hover state each bookmark row slot last painted.
    #[rust]
    bookmark_painted: Vec<Option<bool>>,
}
impl Widget for WorkflowPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let mut list_index = 0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                match list_index {
                    0 => self.draw_views(cx, &mut list),
                    1 => self.draw_bookmarks(cx, &mut list),
                    _ => {}
                }
                list_index += 1;
            }
        }
        DrawStep::done()
    }
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

/// Draws one empty-state row. `PortalList` keeps asking for items until its
/// viewport is full, so only item 0 is drawn; drawing nothing ends the pass.
fn draw_list_empty(cx: &mut Cx2d, list: &mut PortalList, message: &str) {
    list.set_item_range(cx, 0, 1);
    while let Some(item_id) = list.next_visible_item(cx) {
        if item_id != 0 {
            continue;
        }
        let item = list.item(cx, item_id, id!(Empty));
        item.label(cx, ids!(empty_label)).set_text(cx, message);
        item.draw_all_unscoped(cx);
    }
}

/// The storage index of the entry whose row the pointer is over after this frame's
/// actions, starting from `current`. Rows are keyed by entry, not list position, so the
/// highlight follows the entry when the list is filtered or scrolled.
fn hovered_row(
    cx: &mut Cx,
    view: &View,
    actions: &Actions,
    path: &[LiveId],
    matches: &[usize],
    current: Option<usize>,
) -> Option<usize> {
    let mut hover = current;
    for (position, item) in view.portal_list(cx, path).items_with_actions(actions) {
        let Some(&index) = matches.get(position) else {
            continue;
        };
        let head = item.view(cx, ids!(row_head));
        if head.finger_hover_in(actions).is_some() {
            hover = Some(index);
        }
        if head.finger_hover_out(actions).is_some() && hover == Some(index) {
            hover = None;
        }
    }
    hover
}

/// Rows a list shows for `entries` matches: one empty-state row when nothing
/// matches, otherwise every match up to the scroll limit.
fn visible_rows(entries: usize) -> u32 {
    u32::try_from(entries).map_or(MAX_VISIBLE_ROWS, |n| n.clamp(1, MAX_VISIBLE_ROWS))
}

/// Selection that replaces a deleted entry: the next match (its storage index
/// shifts down by one once the entry is gone), else the previous match.
fn selection_after_delete(matches: &[usize], position: usize) -> Option<usize> {
    matches
        .get(position.saturating_add(1))
        .map(|next| next.saturating_sub(1))
        .or_else(|| {
            position
                .checked_sub(1)
                .and_then(|previous| matches.get(previous).copied())
        })
}

/// A list's selection navigation: which neighbours exist for the selected match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Navigation {
    selected: bool,
    previous: bool,
    next: bool,
}
fn navigation(matches: &[usize], selected: usize) -> Navigation {
    matches.binary_search(&selected).map_or(
        Navigation {
            selected: false,
            previous: false,
            next: false,
        },
        |position| Navigation {
            selected: true,
            previous: position > 0,
            next: position.saturating_add(1) < matches.len(),
        },
    )
}

/// A bookmark's display title; resources whose name is their ID show it once.
fn bookmark_title(b: &Bookmark) -> String {
    if b.name.trim().is_empty() || b.name == b.id {
        b.id.clone()
    } else {
        format!("{} · {}", b.name, b.id)
    }
}

fn matching_indices<T>(items: &[T], query: &str, haystack: impl Fn(&T) -> String) -> Vec<usize> {
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| haystack(item).to_lowercase().contains(query).then_some(i))
        .collect()
}

/// `selected` when it is still a match, else the first match (`usize::MAX`
/// marks an empty selection).
fn keep_selection(matches: &[usize], selected: usize) -> usize {
    if matches.binary_search(&selected).is_ok() {
        selected
    } else {
        matches.first().copied().unwrap_or(usize::MAX)
    }
}

fn view_matches(workspace: &Workspace, query: &str) -> Vec<usize> {
    matching_indices(&workspace.views, query, |v| {
        format!("{} {}", v.name, filter_summary(&v.filter))
    })
}

fn bookmark_matches(workspace: &Workspace, query: &str) -> Vec<usize> {
    matching_indices(&workspace.bookmarks, query, |b| {
        format!("{} {} {} {} {}", b.account, b.region, b.kind, b.id, b.name)
    })
}

impl WorkflowPanel {
    pub fn sync(&mut self, cx: &mut Cx, filter: &Filter, current: Option<&Row>) {
        // A blocked store is loaded again on each sync, so a repaired file or
        // another instance's write is picked up without restarting the app.
        if should_reload(self.initialized, &self.workspace) {
            self.workspace.reload();
            self.initialized = true;
            self.status_text.clear();
            // A reloaded workspace can share a generation with the one that was
            // matched, so force the matches to be recomputed.
            self.matches_generation = None;
        }
        self.current_filter = filter.clone();
        self.current = current.cloned();
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &mut Cx) {
        self.refresh_matches(cx);
        self.render_lists(cx);
        self.render_views(cx);
        self.render_bookmarks(cx);
        self.render_status(cx);
    }
    fn refresh_matches(&mut self, cx: &mut Cx) {
        let stale = self.matches_generation != Some(self.workspace.generation);
        self.matches_generation = Some(self.workspace.generation);
        let view_query = self.input_text(cx, ids!(saved_search)).to_lowercase();
        if view_query != self.last_view_query {
            self.view_pressed = None;
            self.last_view_query = view_query;
            self.view_matches = view_matches(&self.workspace, &self.last_view_query);
        } else if stale {
            self.view_matches = view_matches(&self.workspace, &self.last_view_query);
        }
        self.view_index = keep_selection(&self.view_matches, self.view_index);
        let bookmark_query = self.input_text(cx, ids!(bookmark_search)).to_lowercase();
        if bookmark_query != self.last_bookmark_query {
            self.bookmark_pressed = None;
            self.last_bookmark_query = bookmark_query;
            self.bookmark_matches = bookmark_matches(&self.workspace, &self.last_bookmark_query);
        } else if stale {
            self.bookmark_matches = bookmark_matches(&self.workspace, &self.last_bookmark_query);
        }
        self.bookmark_index = keep_selection(&self.bookmark_matches, self.bookmark_index);
    }
    fn input_text(&self, cx: &mut Cx, path: &[LiveId]) -> String {
        self.view.text_input(cx, path).text().trim().to_owned()
    }
    /// Sizes each list to its entries so a short list leaves no dead gap.
    fn render_lists(&mut self, cx: &mut Cx) {
        let rows = [
            visible_rows(self.view_matches.len()),
            visible_rows(self.bookmark_matches.len()),
        ];
        if self.list_rows[0] != Some(rows[0]) {
            self.list_rows[0] = Some(rows[0]);
            let height = ROW_HEIGHT * f64::from(rows[0]);
            let mut list = self.view.widget(cx, ids!(saved_rows));
            script_apply_eval!(cx, list, { height: #(height) });
        }
        if self.list_rows[1] != Some(rows[1]) {
            self.list_rows[1] = Some(rows[1]);
            let height = ROW_HEIGHT * f64::from(rows[1]);
            let mut list = self.view.widget(cx, ids!(bookmark_rows));
            script_apply_eval!(cx, list, { height: #(height) });
        }
    }
    fn render_views(&mut self, cx: &mut Cx) {
        self.view
            .label(cx, ids!(view_count))
            .set_text(cx, &self.workspace.views.len().to_string());
        let nav = navigation(&self.view_matches, self.view_index);
        let selected = self
            .workspace
            .views
            .get(self.view_index)
            .filter(|_| nav.selected);
        let caption = self.view.label(cx, ids!(selected_view));
        caption.set_visible(cx, selected.is_some());
        if let Some(v) = selected {
            caption.set_text(
                cx,
                &format!(
                    "{} · {} of {}\n{}",
                    v.name,
                    self.view_index.saturating_add(1),
                    self.workspace.views.len(),
                    filter_summary(&v.filter)
                ),
            );
        }
        let save_name = self.input_text(cx, ids!(save_name));
        let rename = self.input_text(cx, ids!(rename_name));
        // Names are unique, so a taken name includes the selected filter's own.
        let can_rename = selected.is_some()
            && !rename.is_empty()
            && !self.workspace.views.iter().any(|v| v.name == rename);
        for (path, enabled) in [
            (ids!(save_view), !save_name.is_empty()),
            (ids!(previous_view), nav.previous),
            (ids!(next_view), nav.next),
            (ids!(apply_view), nav.selected),
            (ids!(rename_view), can_rename),
            (ids!(delete_view), nav.selected),
        ] {
            self.view.button(cx, path).set_enabled(cx, enabled);
        }
    }
    fn render_bookmarks(&mut self, cx: &mut Cx) {
        self.view
            .label(cx, ids!(bookmark_count))
            .set_text(cx, &self.workspace.bookmarks.len().to_string());
        let nav = navigation(&self.bookmark_matches, self.bookmark_index);
        let selected = self
            .workspace
            .bookmarks
            .get(self.bookmark_index)
            .filter(|_| nav.selected);
        let caption = self.view.label(cx, ids!(selected_bookmark));
        caption.set_visible(cx, selected.is_some());
        if let Some(b) = selected {
            caption.set_text(
                cx,
                &format!(
                    "{} · {} of {}\n{} · {} · {}",
                    bookmark_title(b),
                    self.bookmark_index.saturating_add(1),
                    self.workspace.bookmarks.len(),
                    b.account,
                    b.region,
                    b.kind
                ),
            );
        }
        for (path, enabled) in [
            (ids!(bookmark_current), self.current.is_some()),
            (ids!(previous_bookmark), nav.previous),
            (ids!(next_bookmark), nav.next),
            (ids!(compare_bookmark), nav.selected),
            (ids!(delete_bookmark), nav.selected),
        ] {
            self.view.button(cx, path).set_enabled(cx, enabled);
        }
        let comparison = self.view.label(cx, ids!(comparison));
        comparison.set_visible(cx, !self.workspace.bookmarks.is_empty());
        comparison.set_text(cx, &comparison_text(selected, self.current.as_ref()));
    }
    fn render_status(&mut self, cx: &mut Cx) {
        let status = if self.workspace.is_blocked() {
            read_only_status(
                self.workspace
                    .storage_error
                    .as_deref()
                    .unwrap_or("reload to retry"),
            )
        } else if let Some(error) = &self.workspace.storage_error {
            format!("Could not save local workspace: {error}")
        } else if self.status_text.is_empty() {
            "Saved on this device only.".to_owned()
        } else {
            self.status_text.clone()
        };
        self.view.label(cx, ids!(status)).set_text(cx, &status);
    }
    fn draw_views(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.view_matches.is_empty() {
            let message = if self.workspace.views.is_empty() {
                "No saved filters yet. Name the current filter to save it."
            } else {
                "No matching entries"
            };
            draw_list_empty(cx, list, message);
            return;
        }
        list.set_item_range(cx, 0, self.view_matches.len());
        while let Some(position) = list.next_visible_item(cx) {
            let Some((index, entry)) = self
                .view_matches
                .get(position)
                .and_then(|&index| self.workspace.views.get(index).map(|v| (index, v)))
            else {
                continue;
            };
            let (item, existed) = list.item_with_existed(cx, position, id!(Row));
            item.label(cx, ids!(row_name)).set_text(cx, &entry.name);
            item.label(cx, ids!(row_filter))
                .set_text(cx, &filter_summary(&entry.filter));
            item.view(cx, ids!(selected_mark))
                .set_visible(cx, index == self.view_index);
            let hovered = self.view_hover == Some(index);
            if !existed || self.view_painted.get(position).copied().flatten() != Some(hovered) {
                let head = item.view(cx, ids!(row_head));
                style_row_head(cx, head, hovered);
                remember_slot(&mut self.view_painted, position, hovered);
            }
            item.draw_all_unscoped(cx);
        }
    }
    fn draw_bookmarks(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.bookmark_matches.is_empty() {
            let message = if self.workspace.bookmarks.is_empty() {
                "No bookmarks yet. Select a resource, then bookmark it."
            } else {
                "No matching entries"
            };
            draw_list_empty(cx, list, message);
            return;
        }
        list.set_item_range(cx, 0, self.bookmark_matches.len());
        while let Some(position) = list.next_visible_item(cx) {
            let Some((index, entry)) = self
                .bookmark_matches
                .get(position)
                .and_then(|&index| self.workspace.bookmarks.get(index).map(|b| (index, b)))
            else {
                continue;
            };
            let (item, existed) = list.item_with_existed(cx, position, id!(Row));
            item.label(cx, ids!(row_resource))
                .set_text(cx, &bookmark_title(entry));
            item.label(cx, ids!(row_scope)).set_text(
                cx,
                &format!("{} · {} · {}", entry.account, entry.region, entry.kind),
            );
            item.view(cx, ids!(selected_mark))
                .set_visible(cx, index == self.bookmark_index);
            let hovered = self.bookmark_hover == Some(index);
            if !existed || self.bookmark_painted.get(position).copied().flatten() != Some(hovered) {
                let head = item.view(cx, ids!(row_head));
                style_row_head(cx, head, hovered);
                remember_slot(&mut self.bookmark_painted, position, hovered);
            }
            item.draw_all_unscoped(cx);
        }
    }
    /// The list position clicked this frame, either by its Select button or by a
    /// primary press and release over the same row.
    fn clicked_position(
        &self,
        cx: &mut Cx,
        actions: &Actions,
        path: &[LiveId],
        pressed: &mut Option<usize>,
    ) -> Option<usize> {
        let list = self.view.portal_list(cx, path);
        list.items_with_actions(actions)
            .into_iter()
            .fold(None, |clicked, (position, item)| {
                let head = item.view(cx, ids!(row_head));
                if head
                    .finger_down(actions)
                    .is_some_and(|down| down.device.is_primary_hit())
                {
                    *pressed = Some(position);
                }
                let released = head.finger_up(actions).is_some_and(|up| {
                    pressed.take() == Some(position) && up.is_over && up.device.is_primary_hit()
                });
                if released || item.button(cx, ids!(select_row)).clicked(actions) {
                    Some(position)
                } else {
                    clicked
                }
            })
    }
    fn select_clicked_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        let view_hover = hovered_row(
            cx,
            &self.view,
            actions,
            ids!(saved_rows),
            &self.view_matches,
            self.view_hover,
        );
        let bookmark_hover = hovered_row(
            cx,
            &self.view,
            actions,
            ids!(bookmark_rows),
            &self.bookmark_matches,
            self.bookmark_hover,
        );
        if (view_hover, bookmark_hover) != (self.view_hover, self.bookmark_hover) {
            self.view_hover = view_hover;
            self.bookmark_hover = bookmark_hover;
            self.view.redraw(cx);
        }
        let mut pressed = self.view_pressed;
        let view_click = self.clicked_position(cx, actions, ids!(saved_rows), &mut pressed);
        self.view_pressed = pressed;
        if let Some(&index) = view_click.and_then(|p| self.view_matches.get(p)) {
            self.view_index = index;
        }
        let mut pressed = self.bookmark_pressed;
        let bookmark_click = self.clicked_position(cx, actions, ids!(bookmark_rows), &mut pressed);
        self.bookmark_pressed = pressed;
        if let Some(&index) = bookmark_click.and_then(|p| self.bookmark_matches.get(p)) {
            self.bookmark_index = index;
        }
    }
    pub fn take_action(&mut self, cx: &mut Cx, actions: &Actions) -> Option<WorkflowAction> {
        let result = self.take_action_inner(cx, actions);
        self.refresh(cx);
        result
    }
    fn take_action_inner(&mut self, cx: &mut Cx, actions: &Actions) -> Option<WorkflowAction> {
        self.select_clicked_rows(cx, actions);
        let clicked = |cx: &mut Cx, path: &[LiveId]| self.view.button(cx, path).clicked(actions);
        if clicked(cx, ids!(save_view)) {
            self.save_current_filter(cx);
        } else if clicked(cx, ids!(bookmark_current)) {
            self.bookmark_current();
        } else if clicked(cx, ids!(export_loaded)) {
            return Some(WorkflowAction::ExportLoadedRows);
        } else if clicked(cx, ids!(previous_view)) {
            self.view_index = step(&self.view_matches, self.view_index, Step::Previous);
        } else if clicked(cx, ids!(next_view)) {
            self.view_index = step(&self.view_matches, self.view_index, Step::Next);
        } else if clicked(cx, ids!(apply_view)) {
            return self.apply_saved_view(self.view_index);
        } else if clicked(cx, ids!(delete_view)) {
            self.delete_selected_view();
        } else if clicked(cx, ids!(rename_view)) {
            self.rename_selected_view(cx);
        } else if clicked(cx, ids!(previous_bookmark)) {
            self.bookmark_index = step(&self.bookmark_matches, self.bookmark_index, Step::Previous);
        } else if clicked(cx, ids!(next_bookmark)) {
            self.bookmark_index = step(&self.bookmark_matches, self.bookmark_index, Step::Next);
        } else if clicked(cx, ids!(compare_bookmark)) {
            return self
                .selected_bookmark()
                .cloned()
                .map(WorkflowAction::OpenResource);
        } else if clicked(cx, ids!(delete_bookmark)) {
            self.delete_selected_bookmark();
        }
        None
    }
    fn selected_view(&self) -> Option<&SavedView> {
        navigation(&self.view_matches, self.view_index)
            .selected
            .then(|| self.workspace.views.get(self.view_index))
            .flatten()
    }
    fn selected_bookmark(&self) -> Option<&Bookmark> {
        navigation(&self.bookmark_matches, self.bookmark_index)
            .selected
            .then(|| self.workspace.bookmarks.get(self.bookmark_index))
            .flatten()
    }
    /// Saves the current inventory filter under the typed name; the name is
    /// cleared only once the filter is stored on disk.
    fn save_current_filter(&mut self, cx: &mut Cx) {
        let name = save_name(&self.input_text(cx, ids!(save_name)));
        if name.is_empty() {
            self.status_text = EMPTY_NAME_REASON.to_owned();
            return;
        }
        let result = self
            .workspace
            .save_view(name.as_str(), self.current_filter.clone());
        self.status_text = save_outcome_status(&result, &name);
        // A failed save leaves the name typed; the status line shows the reason.
        if result.is_ok() {
            if let Some(index) = view_named(&self.workspace.views, &name) {
                self.view_index = index;
            }
            self.view.text_input(cx, ids!(save_name)).set_text(cx, "");
        }
    }
    fn bookmark_current(&mut self) {
        let Some(row) = self.current.as_ref() else {
            return;
        };
        // A failed bookmark shows its reason in the status line.
        let Ok(added) = self.workspace.bookmark(row) else {
            return;
        };
        let Some(index) = self
            .workspace
            .bookmarks
            .iter()
            .position(|b| b.is_observation_of(row))
        else {
            return;
        };
        self.bookmark_index = index;
        let title = self.workspace.bookmarks.get(index).map(bookmark_title);
        let title = title.as_deref().unwrap_or(row.id.as_str());
        self.status_text = if added {
            format!("Bookmarked {title}.")
        } else {
            format!("{title} is already bookmarked.")
        };
    }
    fn delete_selected_view(&mut self) {
        let Some(name) = self.selected_view().map(|v| v.name.clone()) else {
            return;
        };
        let Ok(position) = self.view_matches.binary_search(&self.view_index) else {
            return;
        };
        if let Ok(true) = self.workspace.delete_view(&name) {
            self.view_index =
                selection_after_delete(&self.view_matches, position).unwrap_or(usize::MAX);
            self.status_text = format!("Deleted filter “{name}”.");
        }
    }
    fn rename_selected_view(&mut self, cx: &mut Cx) {
        let Some(old) = self.selected_view().map(|v| v.name.clone()) else {
            return;
        };
        let new = self.input_text(cx, ids!(rename_name));
        match self.workspace.rename_view(&old, new.as_str()) {
            Ok(true) => {
                self.view.text_input(cx, ids!(rename_name)).set_text(cx, "");
                self.status_text = format!("Renamed “{old}” to “{new}”.");
            }
            Ok(false) => {
                self.status_text = format!("Choose a new name; “{new}” is empty or already used.");
            }
            // The storage reason is shown by the status line.
            Err(_) => {}
        }
    }
    fn delete_selected_bookmark(&mut self) {
        let Some(bookmark) = self.selected_bookmark().cloned() else {
            return;
        };
        let Ok(position) = self.bookmark_matches.binary_search(&self.bookmark_index) else {
            return;
        };
        if let Ok(true) = self.workspace.unbookmark(&bookmark) {
            self.bookmark_index =
                selection_after_delete(&self.bookmark_matches, position).unwrap_or(usize::MAX);
            self.status_text = format!("Removed bookmark {}.", bookmark_title(&bookmark));
        }
    }
    fn apply_saved_view(&self, index: usize) -> Option<WorkflowAction> {
        if self.view_matches.binary_search(&index).is_err() {
            return None;
        }
        self.workspace
            .views
            .get(index)
            .map(|v| WorkflowAction::ApplyFilter(v.filter.clone()))
    }
    pub fn set_status(&mut self, cx: &mut Cx, message: &str) {
        self.status_text = message.to_owned();
        self.view.label(cx, ids!(status)).set_text(cx, message);
    }
}

#[derive(Clone, Copy)]
enum Step {
    Previous,
    Next,
}
/// The neighbouring match of `selected`, or `selected` itself at either end.
fn step(matches: &[usize], selected: usize, direction: Step) -> usize {
    let Ok(position) = matches.binary_search(&selected) else {
        return selected;
    };
    let target = match direction {
        Step::Previous => position.checked_sub(1),
        Step::Next => position.checked_add(1),
    };
    target
        .and_then(|p| matches.get(p).copied())
        .unwrap_or(selected)
}

fn comparison_text(selected: Option<&Bookmark>, current: Option<&Row>) -> String {
    match (selected, current) {
        (Some(b), Some(r)) if b.is_observation_of(r) => {
            let c = compare(b, r);
            if c.lifecycle.is_empty() && c.properties.is_empty() {
                "No observed differences".into()
            } else {
                c.lifecycle
                    .into_iter()
                    .chain(c.properties)
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        (Some(_), Some(_)) => {
            "Select the same bookmarked resource identity to compare lifecycle and tag evidence."
                .into()
        }
        _ => "Select a bookmarked identity and a current row to compare lifecycle and tag changes."
            .into(),
    }
}

/// Status line after a filter is saved under `name`.
fn saved_status(outcome: SaveOutcome, name: &str) -> String {
    match outcome {
        SaveOutcome::Created => format!("Saved filter “{name}”."),
        SaveOutcome::Updated => format!("Updated filter “{name}”."),
    }
}

/// The name a filter is saved under: surrounding whitespace is not part of it.
fn save_name(typed: &str) -> String {
    typed.trim().to_owned()
}

/// Index of the saved view called `name`, comparing trimmed names only.
fn view_named(views: &[SavedView], name: &str) -> Option<usize> {
    views.iter().position(|v| v.name == name)
}

/// Status line for the result of a save: the saved or updated message, or the
/// reason the store gave. Every result sets a status.
fn save_outcome_status(result: &Result<SaveOutcome, String>, name: &str) -> String {
    match result {
        Ok(outcome) => saved_status(*outcome, name),
        Err(reason) => reason.clone(),
    }
}

/// Status line while the store refuses changes, with the reason it gave.
fn read_only_status(reason: &str) -> String {
    format!("Saved views are read-only · {reason}")
}

/// Whether the panel must load the workspace again: on first use, and while the
/// store is blocked, so a repaired file is picked up without a restart.
fn should_reload(initialized: bool, workspace: &Workspace) -> bool {
    !initialized || workspace.is_blocked()
}

fn filter_summary(f: &Filter) -> String {
    let mut p = Vec::new();
    if let Some(x) = &f.account {
        p.push(format!("account {x}"));
    }
    if let Some(x) = &f.region {
        p.push(format!("region {x}"));
    }
    if let Some(x) = &f.kind {
        p.push(x.clone());
    }
    if !f.query.is_empty() {
        p.push(format!("query ‘{}’", f.query));
    }
    if let Some(t) = &f.tag {
        p.push(format!(
            "tag {}={}",
            t.key,
            t.value.as_deref().unwrap_or("<present>")
        ));
    }
    if p.is_empty() {
        "All resources".into()
    } else {
        p.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ui_fixture_scope() -> Result<ScopeKey, Box<dyn std::error::Error>> {
        Ok(ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::parse("us-east-1")?,
            ServiceId::parse("s3")?,
            OperationId::parse("ListBuckets")?,
            None,
        )?)
    }

    #[test]
    fn deleting_a_middle_match_selects_the_next_match_at_its_shifted_index() {
        // Matches 1, 4, 7 of the stored entries; deleting 4 moves 7 to 6.
        assert_eq!(selection_after_delete(&[1, 4, 7], 1), Some(6));
    }

    #[test]
    fn deleting_the_last_match_selects_the_previous_match() {
        assert_eq!(selection_after_delete(&[1, 4, 7], 2), Some(4));
    }

    #[test]
    fn deleting_the_only_match_clears_the_selection() {
        assert_eq!(selection_after_delete(&[3], 0), None);
    }

    #[test]
    fn navigation_disables_previous_at_first_and_next_at_last_match() {
        let first = navigation(&[2, 5, 9], 2);
        let last = navigation(&[2, 5, 9], 9);
        assert_eq!((first.previous, first.next), (false, true));
        assert_eq!((last.previous, last.next), (true, false));
        assert!(!navigation(&[2, 5, 9], 4).selected);
        assert!(!navigation(&[], usize::MAX).selected);
    }

    #[test]
    fn stepping_past_either_end_keeps_the_selection() {
        assert_eq!(step(&[2, 5], 2, Step::Previous), 2);
        assert_eq!(step(&[2, 5], 5, Step::Next), 5);
        assert_eq!(step(&[2, 5], 2, Step::Next), 5);
    }

    #[test]
    fn list_grows_with_entries_up_to_the_scroll_limit() {
        assert_eq!(visible_rows(0), 1);
        assert_eq!(visible_rows(2), 2);
        assert_eq!(visible_rows(12_000), MAX_VISIBLE_ROWS);
    }

    fn row_with_id(id: &str) -> Row {
        Row {
            account: "123".into(),
            region: "us-east-1".into(),
            kind: "AWS::S3::Bucket".into(),
            id: id.into(),
            name: id.into(),
            key: format!("key/{}", id),
            record_bytes: None,
            content_hash: None,
            first_seen_ms: None,
            last_changed_ms: None,
            tags: vec![],
            tags_truncated: false,
            tag_observation: None,
        }
    }

    #[test]
    fn bookmark_title_pairs_a_name_with_its_id_and_falls_back_to_the_id() {
        let row = row_with_id("bucket/a");
        let mut row_named = row.clone();
        row_named.name = "my-bucket".into();
        let bookmark = Bookmark::from(&row_named);
        // The id stays in the title, so bookmarks that share a name are
        // still told apart.
        assert_eq!(bookmark_title(&bookmark), "my-bucket · bucket/a");
        let bookmark_id = Bookmark::from(&row);
        assert_eq!(bookmark_title(&bookmark_id), row.id.as_str());
    }

    #[test]
    fn matching_indices_finds_all_rows_containing_the_query() {
        let items = ["apple", "apricot", "banana"];
        assert_eq!(
            matching_indices(&items, "ap", |item| (*item).to_owned()),
            vec![0, 1]
        );
        assert_eq!(
            matching_indices(&items, "x", |item| (*item).to_owned()),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn empty_matching_query_returns_all_ordered_indices_without_formatting() {
        let items = [0, 1, 2, 3];
        assert_eq!(
            matching_indices(&items, "", |_| panic!("empty query formatted an item")),
            vec![0, 1, 2, 3]
        );
        assert_eq!(keep_selection(&[0, 1, 2, 3], 2), 2);
        assert_eq!(keep_selection(&[0, 1, 2, 3], usize::MAX), 0);
    }

    #[test]
    fn matching_indices_preserves_unicode_case_folding() {
        let items = ["Straße", "ÄPFEL", "banana"];
        assert_eq!(
            matching_indices(&items, "straße", |item| (*item).to_owned()),
            vec![0]
        );
        assert_eq!(
            matching_indices(&items, "äpfel", |item| (*item).to_owned()),
            vec![1]
        );
    }

    #[test]
    fn keep_selection_preserves_match_or_resets_to_first() {
        assert_eq!(keep_selection(&[2, 5, 8], 5), 5);
        assert_eq!(keep_selection(&[2, 5, 8], 3), 2);
        assert_eq!(keep_selection(&[2, 5, 8], usize::MAX), 2);
    }

    #[test]
    fn comparison_text_says_when_tags_could_not_be_compared_or_show_no_change(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let row = row_with_id("bucket/a");
        // Tags were never observed, so nothing can be claimed about them.
        let unobserved = comparison_text(Some(&Bookmark::from(&row)), Some(&row));
        assert_eq!(
            unobserved,
            "Tag comparison unavailable: one observation is incomplete or unobserved."
        );

        // With every tag observed on both sides, an unchanged resource says so.
        let observed = Row {
            account: "123456789012".into(),
            tag_observation: Some(inventory_read::model::StoredTagObservation {
                coverage: inventory_core::inventory::TagCoverage::Complete,
                observed_at_ms: 0,
                last_complete_at_ms: Some(0),
                sweep_id: "ui-fixture".into(),
                scope_key: Some(
                    inventory_core::inventory::page_charge::encode_scope_key(
                        &ui_fixture_scope()?,
                    )?,
                ),
            }),
            ..row.clone()
        };
        let same = comparison_text(Some(&Bookmark::from(&observed)), Some(&observed));
        assert_eq!(same, "No observed differences");

        let row2 = row_with_id("bucket/b");
        let mismatch = comparison_text(Some(&Bookmark::from(&row)), Some(&row2));
        assert!(mismatch.starts_with("Select the same bookmarked resource"));
        let nothing = comparison_text(None, None);
        assert!(nothing.starts_with("Select a bookmarked identity"));
        Ok(())
    }

    #[test]
    fn filter_summary_describes_all_filter_dimensions() {
        let all = filter_summary(&Filter::default());
        assert_eq!(all, "All resources");
        let account = filter_summary(&Filter {
            account: Some("111".into()),
            ..Filter::default()
        });
        assert_eq!(account, "account 111");
        let multi = filter_summary(&Filter {
            account: Some("222".into()),
            kind: Some("AWS::EC2::Instance".into()),
            query: "running".into(),
            ..Filter::default()
        });
        assert_eq!(multi, "account 222 · AWS::EC2::Instance · query ‘running’");
    }

    #[test]
    fn given_a_new_name_when_saved_then_the_status_says_saved() {
        assert_eq!(
            saved_status(SaveOutcome::Created, "East"),
            "Saved filter “East”."
        );
    }

    #[test]
    fn given_an_existing_name_when_saved_then_the_status_says_updated() {
        assert_eq!(
            saved_status(SaveOutcome::Updated, "East"),
            "Updated filter “East”."
        );
    }

    #[test]
    fn given_a_blocked_store_when_the_status_is_drawn_then_it_names_the_reason() {
        assert_eq!(
            read_only_status("workspace changed in another app instance; reload before saving"),
            "Saved views are read-only · workspace changed in another app instance; reload before saving"
        );
    }

    #[test]
    fn given_a_blocked_or_unloaded_panel_when_synced_then_it_reloads_and_a_healthy_one_does_not()
    -> Result<(), Box<dyn std::error::Error>> {
        let healthy = Workspace::default();
        assert!(should_reload(false, &healthy));
        assert!(!should_reload(true, &healthy));
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("workspace.tsv");
        std::fs::write(&path, "not a workspace\n")?;
        let blocked = Workspace::load_from(&path);
        assert!(should_reload(true, &blocked));
        Ok(())
    }

    #[test]
    fn given_a_whitespace_only_name_when_saved_then_it_is_treated_as_empty() {
        assert_eq!(save_name("  \t "), "");
        assert_eq!(save_name("  East  "), "East");
    }

    #[test]
    fn given_a_padded_name_when_saved_then_its_trimmed_view_is_selected() {
        let views = vec![SavedView {
            name: "East".into(),
            filter: Filter::default(),
        }];
        assert_eq!(view_named(&views, &save_name("  East  ")), Some(0));
        assert_eq!(view_named(&views, &save_name("West")), None);
    }

    #[test]
    fn given_a_failed_save_when_its_result_is_shown_then_the_reason_is_the_status() {
        let failed: Result<SaveOutcome, String> = Err("Name the filter before saving.".into());
        assert_eq!(
            save_outcome_status(&failed, "East"),
            "Name the filter before saving."
        );
        assert_eq!(
            save_outcome_status(&Ok(SaveOutcome::Created), "East"),
            "Saved filter “East”."
        );
    }
}

/// Paints a saved row's head: the hovered row takes the raised face, the others the surface.
fn style_row_head(cx: &mut Cx, mut head: ViewRef, hovered: bool) {
    if hovered {
        script_apply_eval!(cx, head, { draw_bg +: { color: mod.tokens.surface_raised } });
    } else {
        script_apply_eval!(cx, head, { draw_bg +: { color: mod.tokens.surface } });
    }
}
