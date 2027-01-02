pub(crate) mod model;
mod slots;
mod ui;

use cmdb_ui::naming::{grouped, write_friendly_kind};
use makepad_widgets::{
    Actions, Apply, Area, ButtonWidgetExt, Cx, Cx2d, DVec2, DrawQuad, DrawStep, DrawStepApi, Event,
    LabelWidgetExt, Layout, LiveId, NextFrame, Scope, Script, ScriptApply, ScriptDeriveMarker,
    ScriptHook, ScriptNew, ScriptObject, ScriptObjectRef, ScriptTypeId, ScriptTypeProps,
    ScriptValue, ScriptVm, ScriptVmCx, Vec2d, Vec4f, View, Walk, Widget, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c, vec4,
};

use crate::dag::motion::ease_out_cubic;
use crate::dag::view::f32_of;
use crate::data::Row;
use crate::table::badge_colour;
use model::{
    NO_FIGURE, OTHER, OverviewModel, can_drill, coverage_label, is_folded_entry, overview_model,
    share,
};
use slots::{ACCOUNT_SLOTS, CHANGED_SLOTS, FIRST_SEEN_SLOTS, KIND_SLOTS, REGION_SLOTS, TAG_SLOTS};
pub use ui::script_mod;

const GROW_SECONDS: f64 = 0.5;
const STAGGER_SECONDS: f64 = 0.03;
fn accent() -> Vec4f {
    vec4(0.259, 0.839, 0.769, 1.0)
}
fn folded() -> Vec4f {
    vec4(0.357, 0.427, 0.471, 1.0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverviewAction {
    Browse(crate::data::Facet),
    Account(String),
    Region(String),
    Kind(String),
    Tag(inventory_read::model::TagFilter),
}

struct ListView<'a> {
    entries: &'a [(String, usize)],
    folded: bool,
    slots: &'a [ListSlot],
    kinds: bool,
}

struct ListSlot {
    row: &'static [LiveId],
    button: &'static [LiveId],
    name: &'static [LiveId],
    count: &'static [LiveId],
    bar: &'static [LiveId],
}

struct BarPlan {
    path: &'static [LiveId],
    target: f32,
    tint: Vec4f,
    vertical: bool,
    delay: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Growth {
    started: Option<f64>,
    elapsed: f64,
}

impl Growth {
    fn advance(&mut self, time: f64) {
        let started = *self.started.get_or_insert(time);
        self.elapsed = (time - started).max(0.0);
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct OverviewBar {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_bar: DrawOverviewBar,
    #[rust]
    fill: f32,
    #[rust]
    tint: Vec4f,
    #[rust]
    vertical: bool,
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawOverviewBar {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub fill: f32,
    #[live]
    pub tint: Vec4f,
    #[live]
    pub vertical: f32,
}

impl OverviewBar {
    pub(crate) fn set_shape(&mut self, cx: &mut Cx, fill: f32, tint: Vec4f, vertical: bool) {
        self.fill = fill;
        self.tint = tint;
        self.vertical = vertical;
        self.redraw(cx);
    }
}

impl Widget for OverviewBar {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let rect = cx.walk_turtle(walk);
        if rect.size.x < 1.0 || rect.size.y < 1.0 {
            return DrawStep::done();
        }
        self.draw_bar.fill = self.fill;
        self.draw_bar.tint = self.tint;
        self.draw_bar.vertical = if self.vertical { 1.0 } else { 0.0 };
        self.draw_bar.draw_abs(cx, rect);
        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawCoverageRing {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub fraction: f32,
}

#[derive(Script, ScriptHook, Widget)]
pub struct OverviewRing {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_ring: DrawCoverageRing,
    #[rust]
    fraction: f32,
}

impl OverviewRing {
    pub(crate) fn set_shape(&mut self, cx: &mut Cx, fraction: f32) {
        self.fraction = fraction;
        self.redraw(cx);
    }
}

impl Widget for OverviewRing {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let rect = cx.walk_turtle(walk);
        if rect.size.x < 1.0 || rect.size.y < 1.0 {
            return DrawStep::done();
        }
        self.draw_ring.fraction = self.fraction;
        self.draw_ring.draw_abs(cx, rect);
        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct OverviewPanel {
    #[deref]
    view: View,
    #[rust]
    model: OverviewModel,
    #[rust]
    deployments: Option<model::DeploymentTotals>,
    #[rust]
    isolated: Option<u64>,
    #[rust]
    bars: Vec<BarPlan>,
    #[rust]
    coverage: f32,
    #[rust]
    growth: Option<Growth>,
    #[rust]
    reduced_motion: bool,
    #[rust]
    next_frame: NextFrame,
}

impl OverviewPanel {
    pub(crate) fn set_deployments(
        &mut self,
        cx: &mut Cx,
        totals: Option<model::DeploymentTotals>,
        table: &crate::table::ResourceTable,
    ) {
        self.deployments = totals;
        self.paint_deployments(cx, table.can_drill() && !table.more_pending());
    }

    fn paint_deployments(&self, cx: &mut Cx, ready: bool) {
        let totals = self.deployments.filter(|_| ready);
        let figures = [
            (ids!(overview_deployed_count), totals.map(|t| t.deployed)),
            (ids!(overview_metadata_count), totals.map(|t| t.excluded)),
            (
                ids!(overview_without_benchmarks),
                totals.and_then(|t| t.deployed.checked_sub(t.benchmarks)),
            ),
            (ids!(overview_benchmark_count), totals.map(|t| t.benchmarks)),
        ];
        for (id, value) in figures {
            self.view
                .label(cx, id)
                .set_text(cx, &value.map_or_else(|| NO_FIGURE.to_owned(), count_text));
        }
        let show_metadata = !crate::data::deployed_only();
        self.view
            .widget(cx, ids!(overview_metadata))
            .set_visible(cx, show_metadata);
        let details = totals.filter(|_| show_metadata);
        self.paint_unclassified(cx, details.as_ref());
        self.paint_unreadable(cx, details.as_ref());
        self.view
            .button(cx, ids!(overview_name_toggle))
            .set_enabled(cx, totals.is_some());
    }

    fn paint_unclassified(&self, cx: &mut Cx, totals: Option<&model::DeploymentTotals>) {
        let unknown = totals.filter(|totals| totals.unclassified > 0);
        self.view
            .widget(cx, ids!(overview_unknown))
            .set_visible(cx, unknown.is_some());
        let note = self.view.label(cx, ids!(overview_unverified));
        note.set_visible(cx, unknown.is_some());
        let Some(counts) = unknown else {
            return;
        };
        let what = if counts.unclassified == 1 {
            "this inventory item"
        } else {
            "these inventory items"
        };
        note.set_text(cx, &format!(
            "Unclassified: {}. CMDB couldn’t tell whether to list {what} under Resources or Metadata.",
            count_text(counts.unclassified)
        ));
    }

    fn paint_unreadable(&self, cx: &mut Cx, totals: Option<&model::DeploymentTotals>) {
        let unreadable = totals.filter(|totals| totals.unreadable > 0);
        let warning = self.view.label(cx, ids!(overview_unreadable));
        warning.set_visible(cx, unreadable.is_some());
        if let Some(counts) = unreadable {
            let records = cmdb_ui::naming::items(counts.unreadable, "record", "records");
            warning.set_text(cx, &format!("{records} couldn’t be read."));
        }
    }

    pub fn sync_table(&mut self, cx: &mut Cx, table: &crate::table::ResourceTable, animate: bool) {
        let ready = self.sync_table_status(cx, table);
        if !ready {
            self.clear_not_ready(cx);
            return;
        }
        let now = crate::table::now_ms();
        if animate {
            self.show(cx, table.loaded_rows(), now);
        } else {
            self.set_rows(cx, table.loaded_rows(), now);
        }
    }

    fn sync_table_status(&self, cx: &mut Cx, table: &crate::table::ResourceTable) -> bool {
        let filter = table.filter();
        let loaded = table.can_drill() && !table.more_pending();
        let ready = loaded && filter.class != crate::data::RecordClass::All;
        self.paint_deployments(cx, loaded);
        self.view
            .widget(cx, ids!(overview_isolated_card))
            .set_visible(cx, crate::data::deployed_only());
        self.view
            .widget(cx, ids!(overview_browse_tags))
            .set_visible(cx, filter.class.is_deployment_scope());
        self.view.label(cx, ids!(overview_empty)).set_text(
            cx,
            if filter.class.is_deployment_scope() {
                "No matching resources"
            } else {
                "No matching records"
            },
        );
        let scope = scope_text(table, &filter, ready);
        self.view
            .label(cx, ids!(overview_scope))
            .set_text(cx, &scope);
        for id in [ids!(overview_breakdown), ids!(overview_history)] {
            self.view
                .widget(cx, id)
                .set_visible(cx, ready && !table.loaded_rows().is_empty());
        }
        ready
    }

    fn clear_not_ready(&mut self, cx: &mut Cx) {
        self.growth = None;
        self.next_frame = NextFrame::default();
        self.view
            .widget(cx, ids!(overview_empty))
            .set_visible(cx, false);
        for id in [
            ids!(overview_total),
            ids!(overview_accounts),
            ids!(overview_regions),
            ids!(overview_kinds),
            ids!(overview_untagged),
            ids!(overview_isolated),
        ] {
            self.view.label(cx, id).set_text(cx, NO_FIGURE);
        }
        self.isolated = None;
    }

    pub fn show(&mut self, cx: &mut Cx, rows: &[Row], now_ms: i64) {
        self.rebuild(cx, rows, now_ms);
        if self.reduced_motion {
            self.growth = None;
            self.next_frame = NextFrame::default();
            self.paint_bars(cx, None);
        } else {
            self.growth = Some(Growth::default());
            self.next_frame = cx.new_next_frame();
            self.paint_bars(cx, Some(0.0));
        }
    }

    pub fn set_rows(&mut self, cx: &mut Cx, rows: &[Row], now_ms: i64) {
        self.rebuild(cx, rows, now_ms);
        self.paint_bars(cx, self.growth.map(|growth| growth.elapsed));
    }

    pub fn set_isolated(&mut self, cx: &mut Cx, isolated: Option<u64>) {
        if self.isolated == isolated {
            return;
        }
        self.isolated = isolated;
        self.view
            .label(cx, ids!(overview_isolated))
            .set_text(cx, &isolated.map_or_else(|| NO_FIGURE.to_owned(), grouped));
        self.view.redraw(cx);
    }

    #[cfg(test)]
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.growth = None;
            self.next_frame = NextFrame::default();
            self.paint_bars(cx, None);
        }
    }

    pub fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<OverviewAction> {
        use crate::data::Facet;
        let toggle = self.view.button(cx, ids!(overview_name_toggle));
        if toggle.clicked(actions) {
            let names = self.view.widget(cx, ids!(overview_names));
            let expanded = !names.visible();
            names.set_visible(cx, expanded);
            toggle.set_text(
                cx,
                if expanded {
                    "Hide name breakdown"
                } else {
                    "Show name breakdown"
                },
            );
            self.view.redraw(cx);
            return None;
        }
        for (facet, folded, slots) in [
            (Facet::Kind, self.model.kinds_folded, &KIND_SLOTS),
            (Facet::Region, self.model.regions_folded, &REGION_SLOTS),
            (Facet::Account, self.model.accounts_folded, &ACCOUNT_SLOTS),
        ] {
            if folded
                && slots
                    .last()
                    .is_some_and(|slot| self.view.button(cx, slot.button).clicked(actions))
            {
                return Some(OverviewAction::Browse(facet));
            }
        }
        for (slot, tag) in TAG_SLOTS.iter().zip(&self.model.tag_filters) {
            if self.view.button(cx, slot.button).clicked(actions) {
                return Some(OverviewAction::Tag(tag.clone()));
            }
        }
        let kinds = ListView {
            entries: &self.model.kinds,
            folded: self.model.kinds_folded,
            slots: &KIND_SLOTS,
            kinds: true,
        };
        if let Some(name) = self.clicked(cx, actions, &kinds) {
            return Some(OverviewAction::Kind(name));
        }
        let accounts = ListView {
            entries: &self.model.accounts,
            folded: self.model.accounts_folded,
            slots: &ACCOUNT_SLOTS,
            kinds: false,
        };
        if let Some(name) = self.clicked(cx, actions, &accounts) {
            return Some(OverviewAction::Account(name));
        }
        let regions = ListView {
            entries: &self.model.regions,
            folded: self.model.regions_folded,
            slots: &REGION_SLOTS,
            kinds: false,
        };
        self.clicked(cx, actions, &regions)
            .map(OverviewAction::Region)
    }

    fn clicked(&self, cx: &mut Cx, actions: &Actions, list: &ListView<'_>) -> Option<String> {
        let len = list.entries.len();
        list.entries
            .iter()
            .zip(list.slots)
            .enumerate()
            .find_map(|(index, ((value, _), slot))| {
                let clickable = can_drill(value, is_folded_entry(list.folded, index, len));
                (clickable && self.view.button(cx, slot.button).clicked(actions))
                    .then(|| value.clone())
            })
    }

    fn rebuild(&mut self, cx: &mut Cx, rows: &[Row], now_ms: i64) {
        self.model = overview_model(rows, now_ms);
        self.bars = plan_bars(&self.model);
        self.coverage = self.model.tagged_fraction;
        self.paint_text(cx);
    }

    fn tick(&mut self, cx: &mut Cx, time: f64) {
        let Some(mut growth) = self.growth else {
            return;
        };
        growth.advance(time);
        self.paint_bars(cx, Some(growth.elapsed));
        if growth.elapsed >= self.span() {
            self.growth = None;
            self.next_frame = NextFrame::default();
        } else {
            self.growth = Some(growth);
            self.next_frame = cx.new_next_frame();
        }
    }

    fn span(&self) -> f64 {
        self.bars
            .iter()
            .fold(0.0_f64, |latest, bar| latest.max(bar.delay))
            + GROW_SECONDS
    }

    fn paint_bars(&self, cx: &mut Cx, elapsed: Option<f64>) {
        for bar in &self.bars {
            if let Some(mut widget) = self.view.widget(cx, bar.path).borrow_mut::<OverviewBar>() {
                let fill = grown(bar.target, bar.delay, elapsed);
                widget.set_shape(cx, fill, bar.tint, bar.vertical);
            }
        }
        if let Some(mut ring) = self
            .view
            .widget(cx, ids!(overview_coverage))
            .borrow_mut::<OverviewRing>()
        {
            ring.set_shape(cx, grown(self.coverage, 0.0, elapsed));
        }
    }

    fn paint_text(&self, cx: &mut Cx) {
        self.paint_counts(cx);
        self.paint_coverage(cx);
        self.paint_lists(cx);
        self.paint_history(cx);
    }

    fn paint_counts(&self, cx: &mut Cx) {
        let model = &self.model;
        for (id, count) in [
            (ids!(overview_total), model.total),
            (ids!(overview_accounts), model.accounts_seen),
            (ids!(overview_regions), model.regions_seen),
            (ids!(overview_kinds), model.kinds_seen),
            (ids!(overview_untagged), model.untagged),
        ] {
            self.view.label(cx, id).set_text(cx, &count_text(count));
        }
        self.view.label(cx, ids!(overview_isolated)).set_text(
            cx,
            &self.isolated.map_or_else(|| NO_FIGURE.to_owned(), grouped),
        );
        self.view
            .widget(cx, ids!(overview_empty))
            .set_visible(cx, model.total == 0);
    }

    fn paint_coverage(&self, cx: &mut Cx) {
        let model = &self.model;
        let total = model.total;
        let tagged = total
            .saturating_sub(model.untagged)
            .saturating_sub(model.unknown_tags);
        let (percent, note) = coverage_text(model, tagged);
        self.view
            .label(cx, ids!(overview_coverage_label))
            .set_text(cx, &percent);
        self.view
            .label(cx, ids!(overview_coverage_note))
            .set_text(cx, &note);
        self.view
            .widget(cx, ids!(overview_no_tags))
            .set_visible(cx, model.tags.is_empty());
    }

    fn paint_lists(&self, cx: &mut Cx) {
        let model = &self.model;
        for list in [
            ListView {
                entries: &model.tags,
                folded: false,
                slots: &TAG_SLOTS,
                kinds: false,
            },
            ListView {
                entries: &model.kinds,
                folded: model.kinds_folded,
                slots: &KIND_SLOTS,
                kinds: true,
            },
            ListView {
                entries: &model.accounts,
                folded: model.accounts_folded,
                slots: &ACCOUNT_SLOTS,
                kinds: false,
            },
            ListView {
                entries: &model.regions,
                folded: model.regions_folded,
                slots: &REGION_SLOTS,
                kinds: false,
            },
        ] {
            self.paint_list(cx, &list);
        }
    }

    fn paint_history(&self, cx: &mut Cx) {
        let model = &self.model;
        self.paint_histogram(cx, &model.first_seen, &FIRST_SEEN_SLOTS);
        self.view
            .label(cx, ids!(overview_first_coverage))
            .set_text(cx, &history_coverage_label(&model.first_seen, model.total));
        self.paint_histogram(cx, &model.changed, &CHANGED_SLOTS);
        self.view
            .label(cx, ids!(overview_changed_coverage))
            .set_text(cx, &history_coverage_label(&model.changed, model.total));
    }

    fn paint_list(&self, cx: &mut Cx, list: &ListView<'_>) {
        for (index, slot) in list.slots.iter().enumerate() {
            let entry = list.entries.get(index);
            self.view
                .widget(cx, slot.row)
                .set_visible(cx, entry.is_some());
            let Some((value, count)) = entry else {
                continue;
            };
            let folded = is_folded_entry(list.folded, index, list.entries.len());
            let name = entry_name(value, folded, list.kinds);
            self.view.label(cx, slot.name).set_text(cx, &name);
            self.view
                .label(cx, slot.count)
                .set_text(cx, &count_text(*count));
            self.view
                .button(cx, slot.button)
                .set_enabled(cx, folded || can_drill(value, folded));
        }
    }

    fn paint_histogram<const N: usize>(
        &self,
        cx: &mut Cx,
        counts: &[usize; N],
        slots: &[(&'static [LiveId], &'static [LiveId]); N],
    ) {
        for (count, (_, label)) in counts.iter().zip(slots) {
            self.view.label(cx, label).set_text(cx, &count_text(*count));
        }
    }
}

impl Widget for OverviewPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if let Some(frame) = self.next_frame.is_event(event) {
            self.tick(cx, frame.time);
        }
    }
}

pub(crate) fn tag_label(tag: &inventory_read::model::TagFilter) -> String {
    // These labels are for people, not serialized filter keys. Quote
    // ambiguous parts so "A=B" = "C" and "A" = "B=C" remain distinct.
    let key = &tag.key;
    let quote = |s: &str| s.contains(['=', '"', '\n', '\r', '\t']) || s.trim() != s;
    match tag.value.as_deref() {
        Some(value) if quote(key) || quote(value) => format!("{key:?} = {value:?}"),
        Some("") => format!("{key}=\"\""),
        Some(value) => format!("{key}={value}"),
        None if quote(key) => format!("{key:?}"),
        None => key.clone(),
    }
}

fn scope_text(
    table: &crate::table::ResourceTable,
    filter: &crate::data::Filter,
    ready: bool,
) -> String {
    if let Some(error) = table
        .inventory_error()
        .or_else(|| (!table.can_drill()).then(|| table.estate_error()).flatten())
    {
        return format!("Inventory unavailable · {error}");
    }
    if filter.class == crate::data::RecordClass::All {
        return "Choose Resources or Metadata. The combined count is in Collection status → Technical details.".to_owned();
    }
    if !ready {
        return loading_text(table, filter);
    }
    scope_label(filter, crate::data::RecordClass::Deployed)
}

fn loading_text(table: &crate::table::ResourceTable, filter: &crate::data::Filter) -> String {
    if !table.more_pending() {
        return "Loading inventory…".to_owned();
    }
    let (one, many) = if filter.class.is_deployment_scope() {
        ("resource", "resources")
    } else {
        ("record", "records")
    };
    let read = cmdb_ui::naming::items(table.loaded_rows().len(), one, many);
    format!("Loading inventory…  {read} read")
}

fn scope_label(filter: &crate::data::Filter, initial_class: crate::data::RecordClass) -> String {
    let mut parts = Vec::new();
    if filter.class != initial_class {
        use crate::data::RecordClass;
        let label = match filter.class {
            RecordClass::WithoutBenchmarks => "awsi-bench- hidden",
            RecordClass::All
            | RecordClass::Deployed
            | RecordClass::Excluded
            | RecordClass::Unknown => filter.class.label(),
        };
        parts.push(String::from(label));
    }
    if let Some(account) = &filter.account {
        parts.push(account.clone());
    }
    if let Some(region) = &filter.region {
        parts.push(region.clone());
    }
    if let Some(kind) = &filter.kind {
        parts.push(friendly_kind(kind));
    }
    if !filter.query.is_empty() {
        parts.push(format!("Search “{}”", filter.query));
    }
    parts.extend(filter.tags().map(tag_label));
    if parts.is_empty() {
        "Select a kind, account, region or tag to open Inventory.".to_owned()
    } else {
        format!("Filtered inventory  ·  {}", parts.join("  ·  "))
    }
}

fn plan_bars(model: &OverviewModel) -> Vec<BarPlan> {
    let mut bars = Vec::new();
    plan_list(
        &mut bars,
        &model.kinds,
        model.kinds_folded,
        &KIND_SLOTS,
        badge_colour,
    );
    plan_list(
        &mut bars,
        &model.accounts,
        model.accounts_folded,
        &ACCOUNT_SLOTS,
        |_| accent(),
    );
    plan_list(
        &mut bars,
        &model.regions,
        model.regions_folded,
        &REGION_SLOTS,
        |_| accent(),
    );
    plan_list(&mut bars, &model.tags, false, &TAG_SLOTS, |_| {
        vec4(0.47, 0.68, 0.98, 1.0)
    });
    plan_histogram(&mut bars, &model.first_seen, &FIRST_SEEN_SLOTS);
    plan_histogram(&mut bars, &model.changed, &CHANGED_SLOTS);
    bars
}

fn plan_list(
    bars: &mut Vec<BarPlan>,
    entries: &[(String, usize)],
    list_folded: bool,
    slots: &[ListSlot],
    tint: impl Fn(&str) -> Vec4f,
) {
    let largest = entries.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let len = entries.len();
    for (index, (slot, (value, count))) in slots.iter().zip(entries).enumerate() {
        bars.push(BarPlan {
            path: slot.bar,
            target: share(*count, largest),
            tint: if is_folded_entry(list_folded, index, len) {
                folded()
            } else {
                tint(value)
            },
            vertical: false,
            delay: stagger(index),
        });
    }
}

fn plan_histogram<const N: usize>(
    bars: &mut Vec<BarPlan>,
    counts: &[usize; N],
    slots: &[(&'static [LiveId], &'static [LiveId]); N],
) {
    let largest = counts.iter().copied().max().unwrap_or(0);
    for (index, (count, (bar, _))) in counts.iter().zip(slots).enumerate() {
        bars.push(BarPlan {
            path: bar,
            target: share(*count, largest),
            tint: accent(),
            vertical: true,
            delay: stagger(index),
        });
    }
}

fn grown(target: f32, delay: f64, elapsed: Option<f64>) -> f32 {
    let Some(present_elapsed) = elapsed else {
        return target;
    };
    let progress = ((present_elapsed - delay) / GROW_SECONDS).clamp(0.0, 1.0);
    target * f32_of(ease_out_cubic(progress))
}

fn stagger(index: usize) -> f64 {
    f64::from(u32::try_from(index).unwrap_or(u32::MAX)) * STAGGER_SECONDS
}

fn coverage_text(model: &OverviewModel, tagged: usize) -> (String, String) {
    if model.total == 0 {
        return (NO_FIGURE.to_owned(), "No records to count yet".to_owned());
    }
    (
        coverage_label(tagged, model.total),
        format!(
            "{} tagged · {} untagged · {} unknown",
            count_text(tagged),
            count_text(model.untagged),
            count_text(model.unknown_tags)
        ),
    )
}

fn history_coverage_label<const N: usize>(counts: &[usize; N], total: usize) -> String {
    let known = counts.iter().copied().fold(0_usize, usize::saturating_add);
    format!(
        "{} of {} timestamped · {} unknown",
        count_text(known),
        count_text(total),
        count_text(total.saturating_sub(known))
    )
}

fn entry_name(value: &str, folded: bool, kinds: bool) -> String {
    let name = if folded {
        format!("{OTHER}  ·  Browse ›")
    } else if kinds {
        friendly_kind(value)
    } else {
        value.to_owned()
    };
    if name.is_empty() {
        NO_FIGURE.to_owned()
    } else {
        name
    }
}

fn count_text(count: usize) -> String {
    grouped(u64::try_from(count).unwrap_or(u64::MAX))
}

fn friendly_kind(kind: &str) -> String {
    let mut text = String::new();
    write_friendly_kind(kind, &mut text);
    if text.is_empty() {
        NO_FIGURE.to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests;
