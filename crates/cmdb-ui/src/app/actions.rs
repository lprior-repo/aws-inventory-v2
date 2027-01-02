use super::{App, DataWorker, Filter, ResourceTable, ViewMode, WorkerConfig};
use crate::chrome::{CHANGED_CHIPS, FACET_CONTROLS, FacetControls};
use crate::frame_time::FrameTimeRecorder;
use crate::table::{SelectionStep, SortKey, caret_pose};
use makepad_widgets::{
    Actions, AppMain, Area, ButtonRef, ButtonWidgetRefExt, CheckBoxWidgetRefExt, Cx, Event,
    KeyCode, LiveId, MatchEvent, MenuLayerWidgetRefExt, NextFrame, Scope, ScriptApply, ScriptMod,
    ScriptValue, ScriptVm, SelectWidgetRefExt, TextInputWidgetRefExt, TimerEvent, ViewWidgetRefExt,
    ids, script_apply_eval, script_eval,
};

struct FacetChip<'a> {
    controls: &'a FacetControls,
    button: &'static [LiveId],
    row: &'static [LiveId],
    index: usize,
}

const SORT_HEADS: [(&[LiveId], SortKey, &str); 5] = [
    (ids!(sort_name), SortKey::Name, "NAME"),
    (ids!(sort_id), SortKey::Id, "ID"),
    (ids!(sort_kind), SortKey::Kind, "TYPE"),
    (ids!(sort_region), SortKey::Region, "REGION"),
    (ids!(sort_account), SortKey::Account, "ACCOUNT"),
];

impl MatchEvent for App {
    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.handle_resource_menu(cx, actions) {
            return;
        }
        if self.ui.button(cx, ids!(workspace_back)).clicked(actions) {
            self.navigate_back(cx);
            return;
        }
        self.handle_tabs(cx, actions);
        self.handle_palette(cx, actions);
        self.handle_filters(cx, actions);
        self.handle_row_clicks(cx, actions);
        self.handle_sort_heads(cx, actions);
        self.handle_detail_links(cx, actions);
        self.handle_inspector_actions(cx, actions);
        self.handle_graph_controls(cx, actions);
        self.handle_explore_actions(cx, actions);
        if self.ui.button(cx, ids!(sql_toggle)).clicked(actions) {
            if self.view_mode != ViewMode::Table {
                self.set_view_mode(cx, ViewMode::Table);
            }
            self.sql_action.toggle(cx, &self.ui);
        }
        if self.ui.button(cx, ids!(sql_run)).clicked(actions) {
            let sql = self.ui.text_input(cx, ids!(sql_input)).text();
            let database = self
                .worker_config
                .as_ref()
                .and_then(|config| config.database.as_deref());
            self.sql_action.start(database, &sql);
            self.sql_action.sync(cx, &self.ui);
            if self.completion_poll.is_empty() {
                self.completion_poll = cx.start_interval(0.25);
            }
        }
        if self.view_mode == ViewMode::Graph && self.topology_graph().is_none() {
            if self.ui.button(cx, ids!(map_back)).clicked(actions) {
                self.leave_map(cx);
                return;
            }
            let direction = self.ui.select(cx, ids!(map_direction)).changed(actions);
            if let Some(index) = direction {
                self.map_direction = crate::map_filter::Direction::from_index(index);
            }
            if direction.is_some()
                || self
                    .ui
                    .text_input(cx, ids!(map_relation))
                    .changed(actions)
                    .is_some()
            {
                self.sync_view(cx);
            }
        }
        self.handle_graph_click(cx, actions);
        self.handle_workspace_actions(cx, actions);
    }

    fn handle_timer(&mut self, cx: &mut Cx, event: &TimerEvent) {
        if self.copy_feedback.is_timer(event).is_some() {
            self.reset_copy_feedback(cx);
        }
        if self.completion_poll.is_timer(event).is_some() {
            self.drain_worker(cx);
            self.poll_workspace(cx);
        }
    }
}

impl App {
    pub(super) fn reset_copy_feedback(&mut self, cx: &mut Cx) {
        if !self.copy_feedback.is_empty() {
            cx.stop_timer(std::mem::take(&mut self.copy_feedback));
            self.ui
                .button(cx, ids!(copy_resource_id))
                .set_text(cx, "Copy ID");
        }
    }

    pub(super) fn open_relationships(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Table
            && !self
                .table(cx)
                .borrow::<ResourceTable>()
                .is_some_and(|table| table.can_drill())
        {
            return;
        }
        self.topology_path.invalidate_result();
        self.topology_impact.clear();
        self.topology_overlay_hidden = true;
        self.comparison_path_queued = false;
        self.set_view_mode(cx, ViewMode::Graph);
        self.sync_view(cx);
        self.explore_seed_selected(cx);
    }

    fn handle_sort_heads(&mut self, cx: &mut Cx, actions: &Actions) {
        let Some(key) = SORT_HEADS
            .iter()
            .find_map(|&(id, key, _)| self.ui.button(cx, id).clicked(actions).then_some(key))
        else {
            return;
        };
        let sort = {
            let table = self.table(cx);
            let Some(mut present_table) = table.borrow_mut::<ResourceTable>() else {
                return;
            };
            present_table.cycle_sort(cx, key);
            present_table.sort()
        };
        for &(id, column, label) in &SORT_HEADS {
            let mut head = self.ui.button(cx, id);
            head.set_text(cx, label);
            let pose = caret_pose(column, sort);
            if pose.shown {
                script_apply_eval!(cx, head, {
                    draw_icon_end +: { color: mod.tokens.accent rotation_angle: #(pose.turn) }
                });
            } else {
                script_apply_eval!(cx, head, {
                    draw_icon_end +: { color: mod.tokens.transparent }
                });
            }
        }
        self.refresh(cx);
    }

    fn handle_inspector_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        for (toggle, panel, open_text, closed_text) in [
            (
                ids!(more_filters),
                ids!(more_filters_panel),
                "Fewer filters",
                "More filters",
            ),
            (
                ids!(detail_technical_toggle),
                ids!(detail_technical),
                "Hide technical details",
                "Technical details",
            ),
        ] {
            let button = self.ui.button(cx, toggle);
            if button.clicked(actions) {
                let panel = self.ui.widget(cx, panel);
                let open = !panel.visible();
                panel.set_visible(cx, open);
                button.set_text(cx, if open { open_text } else { closed_text });
            }
        }
        if self
            .ui
            .button(cx, ids!(open_resource_graph))
            .clicked(actions)
        {
            self.open_relationships(cx);
        }
        let copy = self.ui.button(cx, ids!(copy_resource_id));
        let show_tags = self.ui.button(cx, ids!(detail_all_tags)).clicked(actions);
        let copy_id = copy.clicked(actions);
        if !show_tags && !copy_id {
            return;
        }
        let Some(row) = self
            .table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.selected_row())
        else {
            return;
        };
        if copy_id {
            cx.copy_to_clipboard(&row.id);
            copy.set_text(cx, "Copied");
            cx.stop_timer(std::mem::take(&mut self.copy_feedback));
            self.copy_feedback = cx.start_timeout(1.2);
        }
        if show_tags {
            self.expanded_tags =
                (self.expanded_tags.as_deref() != Some(row.key.as_str())).then_some(row.key);
            self.refresh(cx);
        }
    }

    pub(super) fn apply_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.scene_frame = NextFrame::default();
            self.paint_scene_accent(cx, 0.0);
            if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                table.stop_scrolling(cx);
            }
        }
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.set_reduced_motion(cx, reduced);
        }
        if let Some(mut dag) = self
            .ui
            .widget(cx, ids!(dag))
            .borrow_mut::<crate::dag::widget::DagView>()
        {
            dag.set_reduced_motion(cx, reduced);
        }
        if let Some(mut map) = self
            .ui
            .widget(cx, ids!(estate_canvas))
            .borrow_mut::<crate::dag::estate::EstateMap>()
        {
            map.set_reduced_motion(cx, reduced);
        }
        if let Some(mut operations) = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<crate::operations::OperationsPanel>()
        {
            operations.set_reduced_motion(cx, reduced);
        }
        if let Some(mut overview) = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<crate::overview::OverviewPanel>()
        {
            overview.set_reduced_motion(cx, reduced);
        }
        self.palette_fade_snaps = reduced;
        let fade_ms = if reduced { 0.0 } else { 120.0 };
        let mut palette = self.ui.widget(cx, ids!(palette));
        script_apply_eval!(cx, palette, { fade_ms: #(fade_ms) });
    }

    fn handle_graph_controls(&self, cx: &mut Cx, actions: &Actions) {
        let fit = self.ui.button(cx, ids!(fit_graph)).clicked(actions);
        let trace = self.ui.button(cx, ids!(trace_graph)).clicked(actions);
        if !fit && !trace {
            return;
        }
        let widget = self.ui.widget(cx, ids!(dag));
        let Some(mut dag) = widget.borrow_mut::<crate::dag::widget::DagView>() else {
            return;
        };
        if fit {
            dag.fit_graph(cx);
        } else if let Some(id) = dag.selected_id().map(str::to_owned) {
            dag.focus_id(cx, &id);
        }
    }

    fn handle_detail_links(&mut self, cx: &mut Cx, actions: &Actions) {
        let detail = self.ui.widget(cx, ids!(detail_body));
        let links = [ids!(detail_account), ids!(detail_region), ids!(detail_kind)];
        for (index, (id, controls)) in links.into_iter().zip(FACET_CONTROLS.iter()).enumerate() {
            if !detail.button(cx, id).clicked(actions) {
                continue;
            }
            let selected = self
                .table(cx)
                .borrow::<ResourceTable>()
                .and_then(|table| table.selected_row());
            let Some(row) = selected else {
                continue;
            };
            let value = match index {
                0 => row.account,
                1 => row.region,
                _ => row.kind,
            };
            let mut filter = self.filter(cx);
            if controls.value(&filter) == Some(value.as_str()) {
                continue;
            }
            self.remember_location(cx);
            *controls.value_mut(&mut filter) = Some(value.clone());
            self.request_filter(cx, filter.clone());
            if self.filter(cx) != filter {
                continue;
            }
            let input = self.ui.text_input(cx, controls.input);
            if input.text() != value {
                input.set_text(cx, &value);
            }
        }
    }

    fn stop_worker(&mut self, cx: &mut Cx) {
        self.shutting_down = true;
        self.sql_action.shutdown();
        self.topology_path.invalidate_result();
        self.topology_impact.invalidate_result();
        self.topology_worker.stop();
        cx.stop_timer(std::mem::take(&mut self.completion_poll));
        cx.stop_timer(std::mem::take(&mut self.copy_feedback));
        drop(self.worker.take());
        self.retry_worker = false;
    }

    pub(super) fn start_worker_with_config(&mut self, cx: &mut Cx, config: WorkerConfig) {
        if self.shutting_down {
            return;
        }
        if self
            .worker_config
            .as_ref()
            .is_none_or(|old| old.database != config.database || old.portable != config.portable)
        {
            self.sql_action.invalidate();
            self.sql_action.sync(cx, &self.ui);
            self.map_history.clear();
            self.navigation = Default::default();
            self.ontology.reset_session();
            self.topology_worker.stop();
            self.topology_worker.set_deployments(None);
            self.topology_worker.set_deployment_count(None);
            self.topology_path = Default::default();
            self.topology_impact = Default::default();
            self.comparison_path_queued = false;
            self.investigation_override = None;
            self.set_workspace_source(cx, &config);
        }
        self.reset_explorer(cx);
        self.worker_config = Some(config.clone());
        self.graph_access_error = None;
        self.worker = Some(DataWorker::start(config, self.signal.clone()));
        self.retry_worker = false;
        if self.completion_poll.is_empty() {
            self.completion_poll = cx.start_interval(0.25);
        }
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.set_loading(true);
        }
        self.refresh(cx);
    }

    fn leave_map(&mut self, cx: &mut Cx) {
        if !self.graph_back(cx) {
            self.set_view_mode(cx, ViewMode::Table);
        }
    }
    pub(super) fn handle_tabs(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_workspace_navigation(cx, actions);
        for (button, _, overview, class) in crate::chrome::RECORD_CLASSES {
            if !(self.ui.button(cx, button).clicked(actions)
                || overview.is_some_and(|id| self.ui.button(cx, id).clicked(actions)))
            {
                continue;
            }
            let mut filter = self.filter(cx);
            let inner_class =
                if class == crate::data::RecordClass::WithoutBenchmarks && filter.class == class {
                    crate::data::RecordClass::Deployed
                } else {
                    class
                };
            if filter.class != inner_class {
                self.remember_location(cx);
                filter.class = inner_class;
                self.request_filter(cx, filter);
            }
        }
        let cleared_from_empty =
            if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                table.empty_clear_clicked(cx, actions)
            } else {
                false
            };
        if self.ui.button(cx, ids!(all_button)).clicked(actions)
            || self.ui.button(cx, ids!(overview_reset)).clicked(actions)
            || cleared_from_empty
        {
            self.reset_filters(cx);
        }
        if self.ui.button(cx, ids!(refresh_button)).clicked(actions) {
            self.refresh_current_view(cx);
        }
    }

    pub(super) fn refresh_current_view(&mut self, cx: &mut Cx) {
        if self.sql_action.is_open() {
            self.sql_action.toggle(cx, &self.ui);
        }
        if crate::data::deployed_only() && self.view_mode == ViewMode::Table {
            self.estate_reload_pending = true;
            self.reset_filters(cx);
            self.refresh_ontology(cx);
            self.refresh_cost(cx);
        } else {
            self.refresh_estate(cx);
        }
    }

    pub(super) fn refresh_estate(&mut self, cx: &mut Cx) {
        self.estate_reload_pending = true;
        self.request_page(cx);
        self.refresh_ontology(cx);
        self.refresh_cost(cx);
        if let Some(mut operations) = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<crate::operations::OperationsPanel>()
        {
            operations.refresh_loaded_report(cx);
        }
    }

    pub(super) fn handle_filters(&mut self, cx: &mut Cx, actions: &Actions) {
        for controls in &FACET_CONTROLS {
            if self.ui.button(cx, controls.browse).clicked(actions) {
                self.open_command_palette(cx, Some(controls.facet));
                return;
            }
            for (index, &(button, _, row)) in controls.chips.iter().enumerate() {
                let chip = FacetChip {
                    controls,
                    button,
                    row,
                    index,
                };
                self.apply_facet_chip_if_clicked(cx, actions, &chip);
            }
        }
        if let Some(text) = self.ui.text_input(cx, ids!(search_input)).changed(actions) {
            self.set_query(cx, &text);
        }
        for &(button, _, window) in &CHANGED_CHIPS {
            if self.ui.button(cx, button).clicked(actions)
                && self
                    .table(cx)
                    .borrow::<ResourceTable>()
                    .is_some_and(|table| table.changed_within() != window)
            {
                self.remember_location(cx);
                self.set_changed_within(cx, window);
            }
        }
        for controls in &FACET_CONTROLS {
            if let Some(text) = self.ui.text_input(cx, controls.input).changed(actions) {
                let mut filter = self.filter(cx);
                *controls.value_mut(&mut filter) = exact_filter(&text);
                self.request_filter(cx, filter);
            }
        }
        self.handle_tag_filter(cx, actions);
    }

    pub(super) fn handle_tag_filter(&mut self, cx: &mut Cx, actions: &Actions) {
        let clear = self.ui.button(cx, ids!(clear_tags)).clicked(actions);
        if clear || self.ui.button(cx, ids!(remove_last_tag)).clicked(actions) {
            let mut filter = self.filter(cx);
            self.remember_location(cx);
            if clear {
                filter.required_tags.clear();
                filter.tag = None;
            } else {
                filter.remove_last_tag();
            }
            if self.request_filter(cx, filter.clone()) {
                self.sync_filter_inputs(cx, &filter);
            }
            return;
        }
        let key = self.ui.text_input(cx, ids!(tag_key_input));
        let value = self.ui.text_input(cx, ids!(tag_value_input));
        let exact = self.ui.check_box(cx, ids!(tag_value_exact));
        if key.changed(actions).is_some()
            || value.changed(actions).is_some()
            || exact.changed(actions).is_some()
        {
            let inner_value = value.text();
            let tag = tag_filter(
                &key.text(),
                exact.active(cx).then_some(inner_value.as_str()),
            );
            self.set_tag(cx, tag);
        }
    }

    fn apply_facet_chip_if_clicked(&mut self, cx: &mut Cx, actions: &Actions, chip: &FacetChip) {
        if !self.ui.button(cx, chip.button).clicked(actions)
            && !self
                .ui
                .widget(cx, chip.row)
                .button(cx, ids!(facet_count))
                .clicked(actions)
        {
            return;
        }
        let value = self
            .table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| crate::chrome::chip_value(&table, chip.controls, chip.index));
        let Some(present_value) = value else {
            return;
        };
        self.apply_facet_chip(cx, chip.controls, present_value);
    }

    fn apply_facet_chip(
        &mut self,
        cx: &mut Cx,
        controls: &crate::chrome::FacetControls,
        present_value: String,
    ) {
        let mut filter = self.filter(cx);
        self.remember_location(cx);
        let slot = controls.value_mut(&mut filter);
        *slot = (slot.as_ref() != Some(&present_value)).then_some(present_value);
        let input_value = controls.value(&filter).unwrap_or_default().to_owned();
        self.request_filter(cx, filter.clone());
        if self.filter(cx) == filter {
            let input = self.ui.text_input(cx, controls.input);
            if input.text() != input_value {
                input.set_text(cx, &input_value);
            }
        }
    }

    pub(super) fn handle_graph_click(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.frame_harness.is_some() {
            return;
        }
        let Some(id) = crate::graph_view::click_id(&self.ui, cx, actions) else {
            return;
        };
        match id {
            Some(present_id) => self.select_graph_resource(cx, &present_id),
            None if self.explore_active() => self.dismiss_explore_selection(cx),
            None if self.topology_graph().is_none() => self.clear_inventory_selection(cx),
            None => {}
        }
    }

    fn dismiss_explore_selection(&mut self, cx: &mut Cx) {
        self.explore_stack = None;
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.deselect_keeping_graph(cx));
        if changed {
            self.refresh(cx);
        }
    }

    fn clear_inventory_selection(&mut self, cx: &mut Cx) {
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.clear_selection(cx));
        if !changed {
            return;
        }
        let result = self
            .worker
            .as_ref()
            .map_or(Ok(()), crate::worker::DataWorker::invalidate_graph);
        if let Err(error) = result {
            self.apply_graph_event(cx, crate::data::Graph::default(), Some(error.to_string()));
        }
        self.refresh(cx);
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        crate::symmetry::script_mod(vm);
        crate::templates::script_mod(vm);
        crate::table::script_mod(vm);
        crate::dag::script_mod(vm);
        crate::operations::script_mod(vm);
        crate::overview::script_mod(vm);
        crate::tags::script_mod(vm);
        crate::cost::script_mod(vm);
        crate::cost_runners::script_mod(vm);
        crate::question_library::script_mod(vm);
        crate::palette::script_mod(vm);
        crate::investigate::script_mod(vm);
        crate::workflows::script_mod(vm);
        if !vm.is_reload() {
            script_eval!(vm, { mod.state = {visible_count: 0 graph_view: 0} true });
        }
        crate::ui::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        let dispatch = std::time::Instant::now();
        if matches!(event, Event::Shutdown) {
            self.shutdown_frame_harness(cx);
            self.stop_worker(cx);
            self.shutdown_frame_recorder();
            return;
        }
        if self.shutting_down {
            return;
        }
        if self.drill_event(cx, event) {
            return;
        }
        if let Event::KeyDown(key) = event
            && key.key_code == KeyCode::F10
            && key.modifiers.shift
        {
            if !self.palette_open(cx) && !self.ui.menu_layer(cx, ids!(menus)).is_open() {
                self.open_selected_menu(cx);
            }
            return;
        }
        self.prepare_event(cx, event);
        if let Event::TextInput(text) = event {
            self.buffer_palette_text(cx, &text.input);
        }
        self.animate_scene(cx, event);
        self.handle_keyboard_navigation(cx, event);
        self.step_frame_harness(cx, event);
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        if matches!(event, Event::Draw(_)) && self.focus_search_after_draw {
            self.focus_search_after_draw = false;
            self.focus_search_input(cx);
        }
        if matches!(event, Event::Draw(_)) {
            self.settle_palette_focus(cx);
        }
        self.finish_harness_event(cx, event, dispatch.elapsed());
    }
}

impl App {
    fn handle_keyboard_navigation(&mut self, cx: &mut Cx, event: &Event) {
        let Event::KeyDown(key) = event else {
            return;
        };
        if self.ui.menu_layer(cx, ids!(menus)).is_open() {
            return;
        }
        if key.key_code == KeyCode::KeyK
            && (key.modifiers.control || key.modifiers.logo)
            && !key.modifiers.alt
        {
            self.close_command_palette(cx);
            self.focus_resource_search(cx);
            return;
        }
        if key.key_code == KeyCode::KeyP
            && (key.modifiers.control || key.modifiers.logo)
            && !key.modifiers.alt
        {
            self.toggle_command_palette(cx);
            return;
        }
        if self.palette_open(cx) {
            self.handle_palette_key(cx, key.key_code);
            return;
        }
        if (key.key_code == KeyCode::LBracket && (key.modifiers.logo || key.modifiers.control)
            || key.key_code == KeyCode::ArrowLeft
                && key.modifiers.alt
                && !cx.key_focus_takes_text())
            && !key.modifiers.shift
            && !key.is_repeat
        {
            self.navigate_back(cx);
            return;
        }
        if self.view_mode == ViewMode::Tags {
            self.handle_tag_key(
                cx,
                key.key_code,
                key.modifiers.control || key.modifiers.logo,
            );
            return;
        }
        if self.view_mode == ViewMode::Cost {
            self.handle_cost_key(
                cx,
                key.key_code,
                key.modifiers.control || key.modifiers.logo,
            );
            return;
        }
        if self.view_mode == ViewMode::Questions {
            self.handle_question_key(
                cx,
                key.key_code,
                key.modifiers.control || key.modifiers.logo,
            );
            return;
        }
        self.handle_view_key(cx, key);
    }
    fn handle_tag_key(&mut self, cx: &mut Cx, code: KeyCode, command: bool) {
        if code == KeyCode::KeyF && command {
            if let Some(mut input) = self.ui.text_input(cx, ids!(find_tag_name)).borrow_mut() {
                input.take_key_focus(cx);
                input.select_all(cx);
            }
        } else if code == KeyCode::Escape
            && let Some(mut panel) = self
                .ui
                .widget(cx, ids!(tags_panel))
                .borrow_mut::<crate::tags::TagsPanel>()
        {
            panel.clear_search(cx);
            cx.set_key_focus(Area::Empty);
        }
    }
    fn handle_view_key(&mut self, cx: &mut Cx, key: &makepad_widgets::KeyEvent) {
        if key.key_code == KeyCode::Escape {
            self.handle_escape_key(cx);
            return;
        }
        if self.graph_enter_opens_selection(cx, key) {
            return;
        }
        if key.modifiers.control || key.modifiers.logo {
            return;
        }
        if self.view_mode == ViewMode::Estate
            && !key.modifiers.alt
            && !cx.key_focus_takes_text()
            && let Some(mut map) = self
                .ui
                .widget(cx, ids!(estate_canvas))
                .borrow_mut::<crate::dag::estate::EstateMap>()
        {
            map.press_key(cx, key.key_code);
            return;
        }
        if self.view_mode != ViewMode::Table {
            return;
        }
        self.handle_table_key(cx, key.key_code, key.modifiers.alt);
    }

    fn handle_escape_key(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Graph && self.map_focus && !cx.key_focus_takes_text() {
            self.toggle_map_focus(cx);
        } else if self.ui.widget(cx, ids!(search_input)).key_focus(cx) {
            cx.set_key_focus(Area::Empty);
        }
    }

    fn graph_enter_opens_selection(
        &mut self,
        cx: &mut Cx,
        key: &makepad_widgets::KeyEvent,
    ) -> bool {
        if self.view_mode != ViewMode::Graph
            || !matches!(key.key_code, KeyCode::ReturnKey | KeyCode::NumpadEnter)
            || key.modifiers.control
            || key.modifiers.logo
            || cx.key_focus_takes_text()
        {
            return false;
        }
        if let Some(id) = self.explore_selected_id(cx) {
            self.explore_open(cx, &id);
        }
        true
    }

    fn handle_table_key(&mut self, cx: &mut Cx, code: KeyCode, alt: bool) {
        if alt {
            self.handle_alt_table_key(cx, code);
            return;
        }
        let focus_is_empty = matches!(cx.key_focus(), Area::Empty);
        let focus_is_table = self.table(cx).key_focus(cx);
        if !plain_keys_drive_table(focus_is_empty, focus_is_table, cx.key_focus_takes_text()) {
            return;
        }
        if self.return_opens_relationships(cx, code) {
            return;
        }
        let steps = [
            (KeyCode::ArrowDown, SelectionStep::By(1)),
            (KeyCode::ArrowUp, SelectionStep::By(-1)),
            (KeyCode::PageDown, SelectionStep::By(10)),
            (KeyCode::PageUp, SelectionStep::By(-10)),
            (KeyCode::Home, SelectionStep::First),
            (KeyCode::End, SelectionStep::Last),
        ];
        if let Some((_, step)) = steps.into_iter().find(|(candidate, _)| *candidate == code) {
            self.step_table_selection(cx, step);
        }
    }

    fn handle_alt_table_key(&mut self, cx: &mut Cx, code: KeyCode) {
        if cx.key_focus_takes_text() && !self.ui.widget(cx, ids!(search_input)).key_focus(cx) {
            return;
        }
        if code == KeyCode::ArrowDown {
            self.step_table_selection(cx, SelectionStep::By(1));
        } else if code == KeyCode::ArrowUp {
            self.step_table_selection(cx, SelectionStep::By(-1));
        }
    }

    fn return_opens_relationships(&mut self, cx: &mut Cx, code: KeyCode) -> bool {
        if !matches!(code, KeyCode::ReturnKey | KeyCode::NumpadEnter) {
            return false;
        }
        let selected = self
            .table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.selected_row())
            .is_some();
        if selected {
            self.open_relationships(cx);
        }
        true
    }

    fn step_table_selection(&mut self, cx: &mut Cx, step: SelectionStep) {
        let target = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .and_then(|mut table| table.move_selection(step));
        if let Some((position, row)) = target
            && self.request_selection(cx, row)
            && let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>()
        {
            table.record_selected_visible_index(position);
            table.scroll_selection_into_view(cx, position, self.reduced_motion);
        }
    }

    fn prepare_event(&mut self, cx: &mut Cx, event: &Event) {
        if let Event::WindowGeomChange(change) = event {
            self.apply_window_geometry(
                cx,
                change.new_geom.inner_size.x,
                change.new_geom.inner_size.y,
            );
        }
        if matches!(event, Event::Startup) {
            self.start_up(cx);
        }
        if matches!(event, Event::Signal) {
            self.drain_worker(cx);
            self.poll_workspace(cx);
            self.show_finished_map(cx);
        }
        if matches!(event, Event::Draw(_)) {
            self.record_frame(cx);
        }
    }

    fn apply_window_geometry(&mut self, cx: &mut Cx, width: f64, height: f64) {
        let old_width = self.window_width;
        self.window_width = width;
        self.window_height = height;
        self.resize_explore_panel(cx, old_width);
        let mut search = self.ui.view(cx, ids!(search_box));
        let search_width = (self.window_width - 1170.0).clamp(144.0, 310.0);
        script_apply_eval!(cx, search, {width: #(search_width)});
        let mut input = self.ui.text_input(cx, ids!(search_input));
        let hint = if search_width < 192.0 {
            "Name or ID"
        } else if cfg!(target_os = "macos") {
            "Find name or ID · Cmd K"
        } else {
            "Find name or ID · Ctrl K"
        };
        script_apply_eval!(cx, input, {empty_text: #(hint)});
        let mut panel = self.ui.view(cx, ids!(ontology_panel));
        let panel_width = (self.window_width * 0.265).clamp(300.0, 378.0);
        script_apply_eval!(cx, panel, {width: #(panel_width)});
        self.hold_pane_widths(cx);
        let compact = width < crate::app::workspace::COMPACT_INSPECTOR_BREAKPOINT;
        if compact != self.compact_layout {
            self.compact_layout = compact;
            self.workspace_chrome_state = None;
            self.sync_workspace(cx);
        }
    }

    fn start_up(&mut self, cx: &mut Cx) {
        self.start_frame_recorder();
        self.start_frame_harness(cx);
        self.start_worker(cx);
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.apply_filter_result(cx, Filter::initial(), Ok(()));
        }
        match crate::data::start_view() {
            crate::data::StartView::Overview => self.show_mode(cx, ViewMode::Overview),
            crate::data::StartView::Estate => self.show_mode(cx, ViewMode::Estate),
            crate::data::StartView::EstateSample => {
                self.estate_sample = true;
                self.show_mode(cx, ViewMode::Estate);
            }
            crate::data::StartView::Inventory => {}
        }
    }

    fn start_frame_recorder(&mut self) {
        self.frame_time_recorder = match FrameTimeRecorder::from_env() {
            Ok(recorder) => Some(recorder),
            Err(error) => {
                crate::output::stderr(format_args!("{error}\n"));
                None
            }
        };
    }

    fn shutdown_frame_recorder(&mut self) {
        if let Some(mut recorder) = self.frame_time_recorder.take() {
            recorder.shutdown();
        }
    }

    fn record_frame(&mut self, cx: &mut Cx) {
        let node_count = self
            .table(cx)
            .borrow::<ResourceTable>()
            .map_or(0, |table| table.graph_node_count());
        if let Some(recorder) = self.frame_time_recorder.as_mut() {
            recorder.frame(node_count);
        }
    }
}

pub(super) fn exact_filter(value: &str) -> Option<String> {
    let trimmed_value = value.trim();
    (!trimmed_value.is_empty()).then(|| trimmed_value.to_owned())
}

pub(super) fn tag_filter(
    key: &str,
    value: Option<&str>,
) -> Option<inventory_read::model::TagFilter> {
    (!key.is_empty()).then(|| inventory_read::model::TagFilter {
        key: key.to_owned(),
        value: value.map(str::to_owned),
    })
}

pub(super) fn highlight_tab(cx: &mut Cx, mut button: ButtonRef) {
    script_apply_eval!(cx, button, {
        draw_text +: {color: mod.tokens.text_strong, color_focus: mod.tokens.text_strong}
        draw_bg +: {
            color: mod.tokens.surface_selected
            color_hover: mod.tokens.surface_selected
            color_focus: mod.tokens.surface_selected
            color_down: mod.tokens.surface_selected
            color_disabled: mod.tokens.surface_selected
            border_size: 0.0
            border_color: mod.tokens.transparent
            border_color_hover: mod.tokens.transparent
            border_color_down: mod.tokens.transparent
            border_color_disabled: mod.tokens.transparent
            border_color_focus: mod.tokens.selection
        }
    });
}

pub(super) fn dim_tab(cx: &mut Cx, mut button: ButtonRef) {
    script_apply_eval!(cx, button, {
        draw_text +: {color: mod.tokens.text_muted, color_focus: mod.tokens.text_muted}
        draw_bg +: {
            color: mod.tokens.transparent
            color_hover: mod.tokens.surface_hover
            color_focus: mod.tokens.surface_hover
            color_down: mod.tokens.surface_hover
            color_disabled: mod.tokens.transparent
            border_size: 0.0
            border_color: mod.tokens.transparent
            border_color_hover: mod.tokens.transparent
            border_color_down: mod.tokens.transparent
            border_color_disabled: mod.tokens.transparent
            border_color_focus: mod.tokens.selection
        }
    });
}

pub(crate) fn plain_keys_drive_table(
    focus_is_empty: bool,
    focus_is_table: bool,
    takes_text: bool,
) -> bool {
    !takes_text && (focus_is_empty || focus_is_table)
}

#[cfg(test)]
mod tests {
    use super::{plain_keys_drive_table, tag_filter};
    use inventory_read::model::TagFilter;

    #[test]
    fn given_empty_key_focus_when_a_plain_key_arrives_then_the_table_takes_it() {
        assert!(plain_keys_drive_table(true, false, false));
    }

    #[test]
    fn given_the_table_holds_key_focus_when_a_plain_key_arrives_then_the_table_takes_it() {
        assert!(plain_keys_drive_table(false, true, false));
    }

    #[test]
    fn given_a_focused_sort_header_or_chip_when_enter_arrives_then_the_table_ignores_it() {
        assert!(!plain_keys_drive_table(false, false, false));
    }

    #[test]
    fn given_a_text_input_with_focus_when_a_plain_key_arrives_then_the_table_ignores_it() {
        assert!(!plain_keys_drive_table(true, false, true));
        assert!(!plain_keys_drive_table(false, true, true));
    }

    #[test]
    fn given_tag_value_mode_when_filtering_then_empty_exact_values_and_key_only_are_distinct() {
        assert_eq!(
            tag_filter("Environment", None),
            Some(TagFilter {
                key: "Environment".to_owned(),
                value: None,
            })
        );
        assert_eq!(
            tag_filter("Environment", Some("")),
            Some(TagFilter {
                key: "Environment".to_owned(),
                value: Some(String::new()),
            })
        );
        assert_eq!(tag_filter("", Some("production")), None);
    }

    #[test]
    fn given_significant_tag_whitespace_when_filtering_then_exact_identity_is_preserved() {
        let filter = tag_filter(" owner ", Some(" équipe "));
        assert_eq!(
            filter,
            Some(TagFilter {
                key: " owner ".to_owned(),
                value: Some(" équipe ".to_owned()),
            })
        );
    }
}

#[cfg(test)]
#[path = "integration_tests.rs"]
mod integration_tests;
