//! The Overview tab: the loaded rows counted by account, region and kind, with
//! their tag coverage and two age histograms. Bars grow from zero when the tab
//! opens; they snap when the rows change and under Reduce motion.

pub(crate) mod model;
mod ui;

use cmdb_ui::naming::{grouped, write_friendly_kind};
use makepad_widgets::*;

use crate::dag::motion::ease_out_cubic;
use crate::dag::view::f32_of;
use crate::data::Row;
use crate::table::badge_colour;
use model::{
    LIST_SLOTS, NO_FIGURE, OTHER, OverviewModel, can_drill, coverage_label, is_folded_entry,
    overview_model, share,
};
pub use ui::script_mod;

/// Seconds one bar takes to grow from zero to its length.
const GROW_SECONDS: f64 = 0.5;
/// Seconds between one bar starting to grow and the next one starting.
const STAGGER_SECONDS: f64 = 0.03;
/// The accent teal, for accounts, regions and histograms.
fn accent() -> Vec4f {
    vec4(0.259, 0.839, 0.769, 1.0)
}
/// The grey of the folded `Other` entry.
fn folded() -> Vec4f {
    vec4(0.357, 0.427, 0.471, 1.0)
}

/// The drill-down the operator asked for: one value of one dimension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverviewAction {
    Account(String),
    Region(String),
    Kind(String),
}

/// The widget paths of one ranked-list row.
struct ListSlot {
    row: &'static [LiveId],
    button: &'static [LiveId],
    name: &'static [LiveId],
    count: &'static [LiveId],
    bar: &'static [LiveId],
}

const KIND_SLOTS: [ListSlot; LIST_SLOTS] = [
    ListSlot {
        row: ids!(overview_kind_0_row),
        button: ids!(overview_kind_0),
        name: ids!(overview_kind_0_name),
        count: ids!(overview_kind_0_count),
        bar: ids!(overview_kind_0_bar),
    },
    ListSlot {
        row: ids!(overview_kind_1_row),
        button: ids!(overview_kind_1),
        name: ids!(overview_kind_1_name),
        count: ids!(overview_kind_1_count),
        bar: ids!(overview_kind_1_bar),
    },
    ListSlot {
        row: ids!(overview_kind_2_row),
        button: ids!(overview_kind_2),
        name: ids!(overview_kind_2_name),
        count: ids!(overview_kind_2_count),
        bar: ids!(overview_kind_2_bar),
    },
    ListSlot {
        row: ids!(overview_kind_3_row),
        button: ids!(overview_kind_3),
        name: ids!(overview_kind_3_name),
        count: ids!(overview_kind_3_count),
        bar: ids!(overview_kind_3_bar),
    },
    ListSlot {
        row: ids!(overview_kind_4_row),
        button: ids!(overview_kind_4),
        name: ids!(overview_kind_4_name),
        count: ids!(overview_kind_4_count),
        bar: ids!(overview_kind_4_bar),
    },
    ListSlot {
        row: ids!(overview_kind_5_row),
        button: ids!(overview_kind_5),
        name: ids!(overview_kind_5_name),
        count: ids!(overview_kind_5_count),
        bar: ids!(overview_kind_5_bar),
    },
    ListSlot {
        row: ids!(overview_kind_6_row),
        button: ids!(overview_kind_6),
        name: ids!(overview_kind_6_name),
        count: ids!(overview_kind_6_count),
        bar: ids!(overview_kind_6_bar),
    },
    ListSlot {
        row: ids!(overview_kind_7_row),
        button: ids!(overview_kind_7),
        name: ids!(overview_kind_7_name),
        count: ids!(overview_kind_7_count),
        bar: ids!(overview_kind_7_bar),
    },
];

const ACCOUNT_SLOTS: [ListSlot; LIST_SLOTS] = [
    ListSlot {
        row: ids!(overview_account_0_row),
        button: ids!(overview_account_0),
        name: ids!(overview_account_0_name),
        count: ids!(overview_account_0_count),
        bar: ids!(overview_account_0_bar),
    },
    ListSlot {
        row: ids!(overview_account_1_row),
        button: ids!(overview_account_1),
        name: ids!(overview_account_1_name),
        count: ids!(overview_account_1_count),
        bar: ids!(overview_account_1_bar),
    },
    ListSlot {
        row: ids!(overview_account_2_row),
        button: ids!(overview_account_2),
        name: ids!(overview_account_2_name),
        count: ids!(overview_account_2_count),
        bar: ids!(overview_account_2_bar),
    },
    ListSlot {
        row: ids!(overview_account_3_row),
        button: ids!(overview_account_3),
        name: ids!(overview_account_3_name),
        count: ids!(overview_account_3_count),
        bar: ids!(overview_account_3_bar),
    },
    ListSlot {
        row: ids!(overview_account_4_row),
        button: ids!(overview_account_4),
        name: ids!(overview_account_4_name),
        count: ids!(overview_account_4_count),
        bar: ids!(overview_account_4_bar),
    },
    ListSlot {
        row: ids!(overview_account_5_row),
        button: ids!(overview_account_5),
        name: ids!(overview_account_5_name),
        count: ids!(overview_account_5_count),
        bar: ids!(overview_account_5_bar),
    },
    ListSlot {
        row: ids!(overview_account_6_row),
        button: ids!(overview_account_6),
        name: ids!(overview_account_6_name),
        count: ids!(overview_account_6_count),
        bar: ids!(overview_account_6_bar),
    },
    ListSlot {
        row: ids!(overview_account_7_row),
        button: ids!(overview_account_7),
        name: ids!(overview_account_7_name),
        count: ids!(overview_account_7_count),
        bar: ids!(overview_account_7_bar),
    },
];

const REGION_SLOTS: [ListSlot; LIST_SLOTS] = [
    ListSlot {
        row: ids!(overview_region_0_row),
        button: ids!(overview_region_0),
        name: ids!(overview_region_0_name),
        count: ids!(overview_region_0_count),
        bar: ids!(overview_region_0_bar),
    },
    ListSlot {
        row: ids!(overview_region_1_row),
        button: ids!(overview_region_1),
        name: ids!(overview_region_1_name),
        count: ids!(overview_region_1_count),
        bar: ids!(overview_region_1_bar),
    },
    ListSlot {
        row: ids!(overview_region_2_row),
        button: ids!(overview_region_2),
        name: ids!(overview_region_2_name),
        count: ids!(overview_region_2_count),
        bar: ids!(overview_region_2_bar),
    },
    ListSlot {
        row: ids!(overview_region_3_row),
        button: ids!(overview_region_3),
        name: ids!(overview_region_3_name),
        count: ids!(overview_region_3_count),
        bar: ids!(overview_region_3_bar),
    },
    ListSlot {
        row: ids!(overview_region_4_row),
        button: ids!(overview_region_4),
        name: ids!(overview_region_4_name),
        count: ids!(overview_region_4_count),
        bar: ids!(overview_region_4_bar),
    },
    ListSlot {
        row: ids!(overview_region_5_row),
        button: ids!(overview_region_5),
        name: ids!(overview_region_5_name),
        count: ids!(overview_region_5_count),
        bar: ids!(overview_region_5_bar),
    },
    ListSlot {
        row: ids!(overview_region_6_row),
        button: ids!(overview_region_6),
        name: ids!(overview_region_6_name),
        count: ids!(overview_region_6_count),
        bar: ids!(overview_region_6_bar),
    },
    ListSlot {
        row: ids!(overview_region_7_row),
        button: ids!(overview_region_7),
        name: ids!(overview_region_7_name),
        count: ids!(overview_region_7_count),
        bar: ids!(overview_region_7_bar),
    },
];

const FIRST_SEEN_SLOTS: [(&[LiveId], &[LiveId]); 5] = [
    (ids!(overview_first_0), ids!(overview_first_0_count)),
    (ids!(overview_first_1), ids!(overview_first_1_count)),
    (ids!(overview_first_2), ids!(overview_first_2_count)),
    (ids!(overview_first_3), ids!(overview_first_3_count)),
    (ids!(overview_first_4), ids!(overview_first_4_count)),
];

const CHANGED_SLOTS: [(&[LiveId], &[LiveId]); 4] = [
    (ids!(overview_changed_0), ids!(overview_changed_0_count)),
    (ids!(overview_changed_1), ids!(overview_changed_1_count)),
    (ids!(overview_changed_2), ids!(overview_changed_2_count)),
    (ids!(overview_changed_3), ids!(overview_changed_3_count)),
];

/// Where a bar's fill is set and how it is drawn, with its growth delay.
struct BarPlan {
    path: &'static [LiveId],
    target: f32,
    tint: Vec4f,
    vertical: bool,
    delay: f64,
}

/// How far the current growth has run, in seconds from its first frame.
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

/// One bar: a track with its fill drawn over it, from the left or, for a
/// histogram column, from the bottom. The fill is set from Rust.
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

/// The bar's drawing inputs, one instance per draw.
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
    /// Sets how much of the bar is drawn (0 to 1), its colour and orientation.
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

/// The tag-coverage donut: the tagged share of the rows, from the top clockwise.
#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawCoverageRing {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub fraction: f32,
}

/// The coverage donut. It draws the share it was last given.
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
    /// Sets the share drawn, 0 to 1.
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
    /// The stored-record isolated count, from the Collection status report.
    #[rust]
    isolated: Option<u64>,
    #[rust]
    bars: Vec<BarPlan>,
    #[rust]
    coverage: f32,
    /// The growth running now; `None` once the bars sit at their targets.
    #[rust]
    growth: Option<Growth>,
    #[rust]
    reduced_motion: bool,
    #[rust]
    next_frame: NextFrame,
}

impl OverviewPanel {
    /// Shows `rows` as the Overview of the moment and grows the bars from zero,
    /// or snaps them when Reduce motion is on.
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

    /// Takes new loaded rows. The figures update at once; no bar grows.
    pub fn set_rows(&mut self, cx: &mut Cx, rows: &[Row], now_ms: i64) {
        self.rebuild(cx, rows, now_ms);
        self.paint_bars(cx, self.growth.map(|growth| growth.elapsed));
    }

    /// Sets the stored-record isolated count shown on its card, `None` for a dash.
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

    /// Read back by the integration tests to prove the toggle reached this panel.
    #[cfg(test)]
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Reduce motion snaps every bar to its target and stops the frames.
    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.growth = None;
            self.next_frame = NextFrame::default();
            self.paint_bars(cx, None);
        }
    }

    /// The drill-down the operator clicked this frame, if any. The `Other`
    /// entries have no single value to open and are not clickable.
    pub fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<OverviewAction> {
        if let Some(name) = self.clicked(
            cx,
            actions,
            &self.model.kinds,
            self.model.kinds_folded,
            &KIND_SLOTS,
        ) {
            return Some(OverviewAction::Kind(name));
        }
        if let Some(name) = self.clicked(
            cx,
            actions,
            &self.model.accounts,
            self.model.accounts_folded,
            &ACCOUNT_SLOTS,
        ) {
            return Some(OverviewAction::Account(name));
        }
        self.clicked(
            cx,
            actions,
            &self.model.regions,
            self.model.regions_folded,
            &REGION_SLOTS,
        )
        .map(OverviewAction::Region)
    }

    fn clicked(
        &self,
        cx: &mut Cx,
        actions: &Actions,
        entries: &[(String, usize)],
        folded: bool,
        slots: &[ListSlot],
    ) -> Option<String> {
        let len = entries.len();
        entries
            .iter()
            .zip(slots)
            .enumerate()
            .find_map(|(index, ((value, _), slot))| {
                let clickable = can_drill(value, is_folded_entry(folded, index, len));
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

    /// Ticks the growth forward to the frame at `time`. A frame is requested
    /// only while a bar is still short of its target.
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

    /// Seconds from the first frame until the last bar reaches its target.
    fn span(&self) -> f64 {
        self.bars
            .iter()
            .fold(0.0_f64, |latest, bar| latest.max(bar.delay))
            + GROW_SECONDS
    }

    /// Sets every bar and the coverage donut to their share of their targets at
    /// `elapsed` seconds into the growth; `None` means fully grown.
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

    /// Writes every figure and label from the model.
    fn paint_text(&self, cx: &mut Cx) {
        let model = &self.model;
        let total = model.total;
        self.view
            .label(cx, ids!(overview_total))
            .set_text(cx, &count_text(total));
        self.view
            .label(cx, ids!(overview_accounts))
            .set_text(cx, &count_text(model.accounts_seen));
        self.view
            .label(cx, ids!(overview_regions))
            .set_text(cx, &count_text(model.regions_seen));
        self.view
            .label(cx, ids!(overview_kinds))
            .set_text(cx, &count_text(model.kinds_seen));
        self.view
            .label(cx, ids!(overview_untagged))
            .set_text(cx, &count_text(model.untagged));
        self.view.label(cx, ids!(overview_isolated)).set_text(
            cx,
            &self.isolated.map_or_else(|| NO_FIGURE.to_owned(), grouped),
        );
        self.view
            .widget(cx, ids!(overview_empty))
            .set_visible(cx, total == 0);
        let tagged = total
            .saturating_sub(model.untagged)
            .saturating_sub(model.unknown_tags);
        let (percent, note) = if total == 0 {
            (NO_FIGURE.to_owned(), "No resources to count yet".to_owned())
        } else {
            (
                coverage_label(tagged, total),
                format!(
                    "{} tagged · {} untagged · {} unknown",
                    count_text(tagged),
                    count_text(model.untagged),
                    count_text(model.unknown_tags)
                ),
            )
        };
        self.view
            .label(cx, ids!(overview_coverage_label))
            .set_text(cx, &percent);
        self.view
            .label(cx, ids!(overview_coverage_note))
            .set_text(cx, &note);
        self.paint_list(cx, &model.kinds, model.kinds_folded, &KIND_SLOTS, true);
        self.paint_list(
            cx,
            &model.accounts,
            model.accounts_folded,
            &ACCOUNT_SLOTS,
            false,
        );
        self.paint_list(
            cx,
            &model.regions,
            model.regions_folded,
            &REGION_SLOTS,
            false,
        );
        self.paint_histogram(cx, &model.first_seen, &FIRST_SEEN_SLOTS);
        self.paint_histogram(cx, &model.changed, &CHANGED_SLOTS);
    }

    fn paint_list(
        &self,
        cx: &mut Cx,
        entries: &[(String, usize)],
        list_folded: bool,
        slots: &[ListSlot],
        kinds: bool,
    ) {
        for (index, slot) in slots.iter().enumerate() {
            let entry = entries.get(index);
            self.view
                .widget(cx, slot.row)
                .set_visible(cx, entry.is_some());
            let Some((value, count)) = entry else {
                continue;
            };
            let folded = is_folded_entry(list_folded, index, entries.len());
            let name = if folded {
                OTHER.to_owned()
            } else if kinds {
                friendly_kind(value)
            } else {
                value.clone()
            };
            let name = if name.is_empty() {
                NO_FIGURE.to_owned()
            } else {
                name
            };
            self.view.label(cx, slot.name).set_text(cx, &name);
            self.view
                .label(cx, slot.count)
                .set_text(cx, &count_text(*count));
            self.view
                .button(cx, slot.button)
                .set_enabled(cx, can_drill(value, folded));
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

/// The bars of the three ranked lists and the two histograms, each scaled so
/// its largest value is full. A list's bars stagger in order.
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

/// How much of a bar with `target` is drawn `elapsed` seconds in, eased out
/// over `GROW_SECONDS` once its `delay` has passed. `None` is fully grown.
fn grown(target: f32, delay: f64, elapsed: Option<f64>) -> f32 {
    let Some(elapsed) = elapsed else {
        return target;
    };
    let progress = ((elapsed - delay) / GROW_SECONDS).clamp(0.0, 1.0);
    target * f32_of(ease_out_cubic(progress))
}

fn stagger(index: usize) -> f64 {
    f64::from(u32::try_from(index).unwrap_or(u32::MAX)) * STAGGER_SECONDS
}

fn count_text(count: usize) -> String {
    grouped(u64::try_from(count).unwrap_or(u64::MAX))
}

/// The readable kind (`EC2 · Instance`) for a raw kind, or a dash when empty.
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
mod tests {
    use super::*;

    #[test]
    fn given_no_growth_running_then_a_bar_sits_at_its_target() {
        assert_eq!(grown(0.6, 0.12, None), 0.6);
    }

    #[test]
    fn given_a_bar_before_its_delay_then_it_has_not_grown() {
        assert_eq!(grown(0.6, 0.5, Some(0.2)), 0.0);
    }

    #[test]
    fn given_a_bar_past_its_growth_then_it_reaches_its_target() {
        assert_eq!(grown(0.6, 0.03, Some(0.03 + GROW_SECONDS + 1.0)), 0.6);
    }
}
