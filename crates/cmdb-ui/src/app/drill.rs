use super::{App, Filter, ResourceTable, ViewMode};
use inventory_read::model::TagFilter;
use makepad_widgets::{
    Actions, ButtonWidgetRefExt, Cx, Event, LiveId, MenuAction, MenuLayerWidgetRefExt, MenuPlace,
    MenuRow, MouseButton, MouseDownEvent, MouseUpEvent, Rect, Scope, TextInputWidgetRefExt, Vec2d,
    WindowId, dvec2, ids, live_id, menu_actions, menu_picked,
};

pub(super) fn hub_filter(id: &str) -> Option<TagFilter> {
    let inventory_relationships::tags::TagPair { key, value } =
        inventory_relationships::tags::TagPair::from_hub_id(id)?;
    Some(TagFilter {
        key: key.into(),
        value: Some(value.into()),
    })
}

#[derive(PartialEq)]
enum Target {
    Kind(String),
    Resource(String),
}

struct Press {
    target: Target,
    position: Vec2d,
    window: WindowId,
    button: MouseButton,
    time: f64,
}

impl Press {
    fn contains(&self, window: WindowId, position: Vec2d) -> bool {
        let dx = self.position.x - position.x;
        let dy = self.position.y - position.y;
        self.window == window && dx.hypot(dy) <= 4.0
    }

    fn follows(&self, old: &Self) -> bool {
        self.target == old.target
            && old.contains(self.window, self.position)
            && (0.0..=0.5).contains(&(self.time - old.time))
    }
}

enum Intent {
    Select,
    Explore,
    Inspect,
    RetargetMenu,
}

#[derive(Default)]
pub(super) struct Gesture {
    state: State,
}

pub(super) struct ResourceMenu {
    key: String,
    mode: ViewMode,
    class: crate::data::RecordClass,
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Down(Press, Intent),
    Clicked(Press),
}

fn drill_intent(retarget: bool, inspect: bool, previous: &State, press: &Press) -> Intent {
    if retarget {
        return Intent::RetargetMenu;
    }
    if inspect {
        return Intent::Inspect;
    }
    if matches!(previous, State::Clicked(old) if press.follows(old)) {
        return Intent::Explore;
    }
    Intent::Select
}

impl App {
    pub(super) fn handle_tag_controls(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        estate: bool,
    ) -> bool {
        let (toggle, field) = if estate {
            (ids!(estate_tags), ids!(estate_tag_search))
        } else {
            (ids!(ontology_tags), ids!(ontology_tag_search))
        };
        if self.ui.button(cx, toggle).clicked(actions) {
            self.remember_location(cx);
            self.tag_mode = !self.tag_mode;
            if self.tag_mode {
                self.tag_key = self.table(cx).borrow::<ResourceTable>().and_then(|table| crate::app::tag_map::pick_grouping_key(table.estate())).unwrap_or_default();
            }
            self.tag_query.clear();
            for id in [ids!(estate_tag_search), ids!(ontology_tag_search)] {
                self.ui.text_input(cx, id).set_text(cx, "");
            }
            return true;
        }
        if let Some(q) = self.ui.text_input(cx, field).changed(actions) {
            self.tag_query = q;
            let other = if estate {
                ids!(ontology_tag_search)
            } else {
                ids!(estate_tag_search)
            };
            self.ui.text_input(cx, other).set_text(cx, &self.tag_query);
            return true;
        }
        false
    }

    pub(super) fn open_tag(&mut self, cx: &mut Cx, tag: TagFilter) {
        let class = self.filter(cx).class;
        self.open_inventory_filter(
            cx,
            Filter {
                class,
                tag: Some(tag),
                ..Default::default()
            },
        );
    }

    pub(super) fn drill_event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if let Event::MouseDown(m) = event {
            return self.begin_drill(cx, m);
        }
        if let Event::MouseUp(m) = event {
            if matches!(
                self.drill_gesture.state,
                State::Down(_, Intent::RetargetMenu)
            ) && !self.ui.menu_layer(cx, ids!(menus)).is_open()
            {
                // Let the dismissed menu release its grab before opening the next one.
                self.ui
                    .widget(cx, ids!(menus))
                    .handle_event(cx, event, &mut Scope::empty());
                self.finish_drill(cx, m);
                return true;
            }
            return self.finish_drill(cx, m);
        }
        if let Event::MouseMove(m) = event {
            if let State::Down(press, _) = &self.drill_gesture.state
                && !press.contains(m.window_id, m.abs)
            {
                self.drill_gesture.state = State::Idle;
            }
        } else if matches!(
            event,
            Event::Scroll(_)
                | Event::WindowLostFocus(_)
                | Event::MouseLeave(_)
                | Event::KeyDown(_)
                | Event::Pause
        ) {
            self.drill_gesture.state = State::Idle;
        }
        false
    }

    fn begin_drill(&mut self, cx: &mut Cx, m: &MouseDownEvent) -> bool {
        let previous = std::mem::take(&mut self.drill_gesture.state);
        let menu = self.ui.menu_layer(cx, ids!(menus)).open_owner();
        let retarget = menu == Some(live_id!(resource_actions))
            && self.view_mode == ViewMode::Table
            && m.button == MouseButton::SECONDARY;
        if menu.is_some() && !retarget {
            return false;
        }
        let inspect = m.button == MouseButton::SECONDARY
            || (m.button == MouseButton::PRIMARY && m.modifiers.control);
        if !inspect && (self.view_mode != ViewMode::Table || m.button != MouseButton::PRIMARY) {
            return false;
        }
        let Some(target) = self.drill_target(cx, m.abs) else {
            return false;
        };
        let press = Press {
            target,
            position: m.abs,
            window: m.window_id,
            button: m.button,
            time: m.time,
        };
        let intent = drill_intent(retarget, inspect, &previous, &press);
        let capture = !matches!(intent, Intent::Select | Intent::RetargetMenu);
        self.drill_gesture.state = State::Down(press, intent);
        capture
    }

    fn finish_drill(&mut self, cx: &mut Cx, m: &MouseUpEvent) -> bool {
        let State::Down(press, intent) = std::mem::take(&mut self.drill_gesture.state) else {
            return false;
        };
        if self.ui.menu_layer(cx, ids!(menus)).is_open()
            || press.button != m.button
            || !press.contains(m.window_id, m.abs)
            || self.drill_target(cx, m.abs).as_ref() != Some(&press.target)
        {
            return false;
        }
        if matches!(intent, Intent::Select) {
            self.drill_gesture.state = State::Clicked(press);
            return false;
        }
        match press.target {
            Target::Kind(kind) => self.open_ontology_kind(cx, kind),
            Target::Resource(key) => self.open_drill_target(cx, key, intent, m.abs),
        }
        true
    }

    fn drill_target(&self, cx: &mut Cx, abs: Vec2d) -> Option<Target> {
        if self.palette_open(cx) {
            return None;
        }
        {
            let widget = self.table(cx);
            let table = widget.borrow::<ResourceTable>()?;
            let class = table.record_class();
            if !class.is_deployment_scope()
                && !(self.view_mode == ViewMode::Table && class == crate::data::RecordClass::All)
            {
                return None;
            }
            // A rendered row takes precedence over a previously selected inspector target.
            if self.view_mode == ViewMode::Table
                && !self.sql_action.is_open()
                && table.can_drill()
                && let Some(key) = table.resource_at(cx, abs)
            {
                return Some(Target::Resource(key));
            }
        }
        if matches!(
            self.view_mode,
            ViewMode::Table | ViewMode::Graph | ViewMode::Estate
        ) && !self.sql_action.is_open()
            && self.ui.widget(cx, ids!(inspector_rail)).visible()
            && [ids!(detail_name_block), ids!(detail_id)]
                .into_iter()
                .any(|id| {
                    let area = self.ui.widget(cx, id).area();
                    area.is_valid(cx) && area.clipped_rect(cx).contains(abs)
                })
        {
            return self.selected_row(cx).map(|row| Target::Resource(row.key));
        }
        if self.view_mode == ViewMode::Ontology
            && let Some(kind) = self
                .ui
                .widget(cx, ids!(ontology_canvas))
                .borrow::<crate::dag::widget::DagView>()
                .and_then(|dag| dag.node_id_at(cx, abs).map(str::to_owned))
        {
            return Some(Target::Kind(kind));
        }
        let key = match self.view_mode {
            ViewMode::Estate => self
                .ui
                .widget(cx, ids!(estate_canvas))
                .borrow::<crate::dag::estate::EstateMap>()
                .and_then(|map| map.resource_at(cx, abs)),
            ViewMode::Graph => self
                .ui
                .widget(cx, ids!(dag))
                .borrow::<crate::dag::widget::DagView>()
                .and_then(|map| map.resource_at(cx, abs)),
            ViewMode::Ontology => self.ontology_target(cx, abs),
            ViewMode::Table
            | ViewMode::Fleet
            | ViewMode::Investigation
            | ViewMode::Saved
            | ViewMode::Overview
            | ViewMode::Tags
            | ViewMode::Cost
            | ViewMode::Questions => None,
        };
        key.map(Target::Resource)
    }

    fn deployed_target(&self, cx: &mut Cx, key: &str) -> Option<crate::data::Row> {
        use crate::data::RecordClass;
        let table = self.table(cx);
        let resolved_table = table.borrow::<ResourceTable>()?;
        let class = resolved_table.record_class();
        if self.view_mode == ViewMode::Table {
            if !resolved_table.can_drill() {
                return None;
            }
            let row = resolved_table.display_rows().find(|row| row.key == key)?;
            // All mixes deployments with metadata. Match the full identity, not
            // the selected row, a display index, or an ID shared across regions.
            let deployed = class.is_deployment_scope()
                || (class == RecordClass::All
                    && resolved_table.estate().records.iter().any(|record| {
                        record.id == row.id
                            && record.kind == row.kind
                            && record.region == row.region
                            && record.account == row.account
                            && RecordClass::Deployed.includes(record.disposition, &record.id)
                    }));
            return deployed.then(|| row.clone());
        }
        if !class.is_deployment_scope() {
            return None;
        }
        resolved_table
            .estate()
            .nodes
            .iter()
            .find(|row| row.key == key)
            .cloned()
    }

    fn open_drill_target(&mut self, cx: &mut Cx, key: String, intent: Intent, point: Vec2d) {
        if let Some(tag) = hub_filter(&key) {
            self.open_tag(cx, tag);
            return;
        }
        let Some(row) = self.deployed_target(cx, &key) else {
            return;
        };
        if matches!(intent, Intent::Inspect | Intent::RetargetMenu) {
            self.show_resource_menu(cx, &row, point);
        } else {
            self.explore_target(cx, row);
        }
    }

    pub(super) fn open_selected_menu(&mut self, cx: &mut Cx) {
        if !matches!(self.view_mode, ViewMode::Table | ViewMode::Graph) || self.sql_action.is_open()
        {
            return;
        }
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let point = self
            .table(cx)
            .borrow::<ResourceTable>()
            .filter(|_| self.view_mode == ViewMode::Table)
            .and_then(|table| table.selected_anchor(cx))
            .unwrap_or_else(|| dvec2(self.window_width / 2.0, self.window_height / 2.0));
        self.open_drill_target(cx, row.key, Intent::Inspect, point);
    }

    fn show_resource_menu(&mut self, cx: &mut Cx, row: &crate::data::Row, point: Vec2d) {
        let name = cmdb_ui::naming::short_name(&row.name, &row.id);
        let kind = crate::explore::panel::kind_label(&row.kind);
        let heading = crate::ontology::ui::ellipsize(&format!("{kind} · {name}"), 36);
        let items = vec![
            MenuRow::section(&heading),
            MenuRow::new(live_id!(inspect_resource), "Open in Inventory"),
            MenuRow::new(live_id!(explore_resource), "Show relationships"),
            MenuRow::new(live_id!(configure_resource), "View configuration"),
            MenuRow::separator(),
            MenuRow::new(live_id!(copy_identifier), "Copy resource ID"),
        ];
        self.apply_tip(cx, crate::tips::TipRequest::Hide);
        self.resource_menu = Some(ResourceMenu {
            key: row.key.clone(),
            mode: self.view_mode,
            class: self.filter(cx).class,
        });
        self.ui.menu_layer(cx, ids!(menus)).open(
            cx,
            live_id!(resource_actions),
            items,
            Rect {
                pos: point,
                size: dvec2(0.0, 0.0),
            },
            MenuPlace::At,
        );
    }

    pub(super) fn handle_resource_menu(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let owner = live_id!(resource_actions);
        let Some(action) = menu_picked(actions, owner) else {
            if menu_actions(actions)
                .any(|a| matches!(a, MenuAction::Closed { owner: id } if *id == owner))
            {
                self.resource_menu = None;
            }
            return false;
        };
        let Some(menu) = self.resource_menu.take() else {
            return true;
        };
        if self.view_mode != menu.mode || self.filter(cx).class != menu.class {
            return true;
        }
        let Some(row) = self.deployed_target(cx, &menu.key) else {
            return true;
        };
        self.run_resource_menu_action(cx, action, menu, row);
        true
    }

    fn run_resource_menu_action(
        &mut self,
        cx: &mut Cx,
        action: LiveId,
        menu: ResourceMenu,
        row: crate::data::Row,
    ) {
        if action == live_id!(inspect_resource) {
            self.open_inventory_filter(
                cx,
                Filter {
                    class: menu.class,
                    account: Some(row.account),
                    region: Some(row.region),
                    kind: Some(row.kind),
                    query: format!("id={}", row.id),
                    ..Default::default()
                },
            );
            return;
        }
        if action == live_id!(explore_resource) {
            self.explore_target(cx, row);
            return;
        }
        if action == live_id!(configure_resource) {
            self.configure_investigation(cx, row);
            return;
        }
        if action == live_id!(copy_identifier) {
            cx.copy_to_clipboard(&row.id);
        }
    }

    fn configure_investigation(&mut self, cx: &mut Cx, row: crate::data::Row) {
        if self.select_target(cx, row) {
            self.investigation_override = None;
            self.set_view_mode(cx, ViewMode::Investigation);
        }
    }

    fn select_target(&mut self, cx: &mut Cx, row: crate::data::Row) -> bool {
        self.selected_row(cx)
            .is_some_and(|selected| selected.key == row.key)
            || self.request_selection(cx, row)
    }

    pub(super) fn explore_target(&mut self, cx: &mut Cx, row: crate::data::Row) {
        if self.select_target(cx, row) {
            self.open_relationships(cx);
        }
    }
}
