use std::cmp::Ordering;
use std::ops::Range;

use makepad_widgets::*;

use super::EstateMap;
use super::layout::{EstateEdge, EstateLayout};
use super::model::HUB_DEGREE;
use crate::dag::view::f32_of;
use crate::dag::widget::paint_style::{
    ACCENT, RECENT_RING, RECENT_RING_GAP, RECENT_RING_WIDTH, flow_strength, rgb,
};
use crate::dag::widget::text_fit::{FittedText, LabelFit};
use crate::dag::widget::{segment, text_fit};

const HALO_REACH: f32 = 14.0;
const HALO_HOVER: f32 = 0.55;
const HALO_SELECTED: f32 = 0.9;

const LINE: u32 = 0x6a7a92;
const LINE_ALPHA: f32 = 0.50;
const DIM: f32 = 0.14;
const TEXT: u32 = 0xdfe4ec;
const TEXT_META: u32 = 0x8a95a8;
const BACKGROUND: u32 = 0x071522;
const LABEL_SCALE: f32 = 1.15;
const HOME_LABELS: f64 = 10.0;
const MAX_LABELS: usize = 260;
const HUB_LABEL_WIDTH: f64 = 320.0;
const LABEL_WIDTH: f64 = 160.0;
const LABEL_FONT: f32 = 9.5;
const META_FONT: f32 = 8.5;
const CAPTION_SCALE: f32 = 0.35;
const LABEL_GAP: f64 = 6.0;
const PLATE_PAD: f64 = 3.0;

fn color(hex: u32, alpha: f32) -> Vec4f {
    let [r, g, b] = rgb(hex);
    vec4(r, g, b, alpha)
}

fn count(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

#[allow(clippy::arithmetic_side_effects)]
fn visible_world(map: &EstateMap) -> [f32; 4] {
    let (rect, all) = (map.map_rect, map.rect);
    let (x0, y0) = map.view.to_world(rect, all.pos);
    let (x1, y1) = map.view.to_world(rect, all.pos + all.size);
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
}

#[allow(clippy::arithmetic_side_effects)]
fn inside(bounds: [f32; 4], point: [f32; 2], margin: f32) -> bool {
    margin.is_finite()
        && point.into_iter().all(f32::is_finite)
        && bounds.into_iter().all(f32::is_finite)
        && point[0] >= bounds[0] - margin
        && point[0] <= bounds[2] + margin
        && point[1] >= bounds[1] - margin
        && point[1] <= bounds[3] + margin
}

#[allow(clippy::arithmetic_side_effects)]
fn segment_visible(bounds: [f32; 4], a: [f32; 2], b: [f32; 2]) -> bool {
    if !bounds.into_iter().chain(a).chain(b).all(f32::is_finite) {
        return false;
    }
    let contains =
        |[x, y]: [f32; 2]| x >= bounds[0] && x <= bounds[2] && y >= bounds[1] && y <= bounds[3];
    if contains(a) || contains(b) {
        return true;
    }
    if a[0].max(b[0]) < bounds[0]
        || a[0].min(b[0]) > bounds[2]
        || a[1].max(b[1]) < bounds[1]
        || a[1].min(b[1]) > bounds[3]
    {
        return false;
    }
    // Finite coordinates at opposite extremes can overflow an f32 difference.
    let [a, b] = [a, b].map(|point| point.map(f64::from));
    let bounds = bounds.map(f64::from);
    let delta = [b[0] - a[0], b[1] - a[1]];
    let mut enter = 0.0_f64;
    let mut leave = 1.0_f64;
    for (p, q) in [
        (-delta[0], a[0] - bounds[0]),
        (delta[0], bounds[2] - a[0]),
        (-delta[1], a[1] - bounds[1]),
        (delta[1], bounds[3] - a[1]),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let ratio = q / p;
            if p < 0.0 {
                enter = enter.max(ratio);
            } else {
                leave = leave.min(ratio);
            }
            if enter > leave {
                return false;
            }
        }
    }
    true
}

fn for_each_visible_edge(
    layout: &EstateLayout,
    bounds: [f32; 4],
    mut draw: impl FnMut(EstateEdge, [f32; 2], [f32; 2]),
) {
    let mut visit = |edges: &[EstateEdge]| {
        for &edge in edges {
            let (Some(a), Some(b)) = (layout.point(edge.from), layout.point(edge.to)) else {
                continue;
            };
            if segment_visible(bounds, a, b) {
                draw(edge, a, b);
            }
        }
    };
    let [left, top, right, bottom] = bounds;
    let broad = right - left >= layout.width() * 0.75 && bottom - top >= layout.height() * 0.75;
    if broad {
        visit(layout.edges());
    } else {
        for edges in layout.edge_candidates(bounds) {
            visit(edges);
        }
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn overlaps(a: Rect, b: Rect) -> bool {
    a.pos.x < b.pos.x + b.size.x
        && b.pos.x < a.pos.x + a.size.x
        && a.pos.y < b.pos.y + b.size.y
        && b.pos.y < a.pos.y + a.size.y
}

#[derive(Default)]
pub(super) struct LabelBands {
    rows: [Vec<Rect>; 32],
    top: f64,
    height: f64,
}

impl LabelBands {
    fn indexes(&self, area: Rect) -> std::ops::RangeInclusive<usize> {
        let row = |y: f64| {
            super::layout::whole((y - self.top) / self.height)
                .min(self.rows.len().saturating_sub(1))
        };
        row(area.pos.y)..=row(area.pos.y + area.size.y)
    }

    fn clear(&mut self, canvas: Rect) {
        self.top = canvas.pos.y;
        self.height = (canvas.size.y / count(self.rows.len())).max(24.0);
        for row in &mut self.rows {
            row.clear();
        }
    }

    fn insert(&mut self, area: Rect) {
        for index in self.indexes(area) {
            if let Some(row) = self.rows.get_mut(index) {
                row.push(area);
            }
        }
    }

    fn available(&self, area: Rect) -> bool {
        self.indexes(area).all(|index| {
            self.rows
                .get(index)
                .is_none_or(|row| row.iter().all(|&other| !overlaps(other, area)))
        })
    }
}

fn label_clear(placed: &[Rect], area: Rect, skip: &Range<usize>) -> bool {
    placed
        .iter()
        .take(skip.start)
        .chain(placed.get(skip.end..).unwrap_or_default())
        .all(|seen| !overlaps(*seen, area))
}

fn finite_point(point: DVec2) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn valid_canvas(canvas: Rect) -> bool {
    finite_point(canvas.pos)
        && finite_point(dvec2(
            canvas.pos.x + canvas.size.x,
            canvas.pos.y + canvas.size.y,
        ))
        && canvas.size.x > 0.0
        && canvas.size.y > 0.0
}

fn label_limit(canvas: Rect, anchor: DVec2, size: DVec2) -> Option<DVec2> {
    if !valid_canvas(canvas)
        || !finite_point(anchor)
        || !(size.x > 0.0 && size.x <= canvas.size.x && size.y > 0.0 && size.y <= canvas.size.y)
    {
        return None;
    }
    // Subtract sizes before adding the origin so an exact fit never inverts the bounds.
    Some(dvec2(
        canvas.pos.x + (canvas.size.x - size.x),
        canvas.pos.y + (canvas.size.y - size.y),
    ))
}

fn caption_area(canvas: Rect, anchor: DVec2, size: DVec2) -> Option<Rect> {
    let limit = label_limit(canvas, anchor, size)?;
    if !canvas.contains(anchor) {
        return None;
    }
    let left = (anchor.x - size.x * 0.5).clamp(canvas.pos.x, limit.x);
    let top = anchor.y.min(limit.y);
    Some(Rect {
        pos: dvec2(left, top),
        size,
    })
}

fn recent_ring(scale: f64) -> (f64, f64) {
    let gap = RECENT_RING_GAP * scale.min(1.0);
    let width = (RECENT_RING_WIDTH * scale).clamp(0.8, RECENT_RING_WIDTH);
    (gap, gap + width)
}

fn dot_visible(
    bounds: [f32; 4],
    point: [f32; 2],
    scale: f64,
    screen: f64,
    selected: bool,
    recent_outer: Option<f64>,
) -> bool {
    let outer = screen
        .max(if selected { screen + 4.0 } else { screen })
        .max(recent_outer.unwrap_or(screen));
    inside(bounds, point, f32_of(outer / scale))
}

#[allow(clippy::arithmetic_side_effects)]
fn label_plate(
    canvas: Rect,
    centre: DVec2,
    radius: f64,
    size: DVec2,
    allow_vertical: bool,
    clear: impl Fn(Rect) -> bool,
) -> Option<Rect> {
    if !radius.is_finite() || radius < 0.0 {
        return None;
    }
    let limit = label_limit(canvas, centre, size)?;
    let (right, bottom) = (limit.x, limit.y);
    let top = (centre.y - size.y * 0.5).clamp(canvas.pos.y, bottom);
    let side = radius + LABEL_GAP - PLATE_PAD;
    let x = (centre.x - size.x * 0.5).clamp(canvas.pos.x, right);
    let vertical = side.max(size.y * 0.5 + PLATE_PAD);
    [
        dvec2(centre.x + side, top),
        dvec2(centre.x - side - size.x, top),
        dvec2(x, centre.y - vertical - size.y),
        dvec2(x, centre.y + vertical),
    ]
    .into_iter()
    .take(if allow_vertical { 4 } else { 2 })
    .filter(|pos| {
        pos.x >= canvas.pos.x && pos.x <= right && pos.y >= canvas.pos.y && pos.y <= bottom
    })
    .map(|pos| Rect { pos, size })
    .find(|plate| clear(*plate))
}

#[allow(clippy::arithmetic_side_effects)]
fn text_line(font: f32) -> f64 {
    f64::from(font) * 1.45
}

#[derive(Clone, Copy, Debug)]
pub(super) struct LabelSlot {
    node: usize,
    measured: Option<(f64, f32, FittedText)>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    node: usize,
    plate: Rect,
    fit: FittedText,
    lit: bool,
}

#[derive(Clone, Copy, Debug)]
struct Featured {
    plate: Rect,
    name_at: DVec2,
    name: FittedText,
    kind: FittedText,
}

impl EstateMap {
    pub(super) fn paint(&mut self, cx: &mut Cx2d) {
        self.label_hits.clear();
        if !valid_canvas(self.rect)
            || !valid_canvas(self.map_rect)
            || !finite_point(self.view.offset)
            || !self.view.scale.is_finite()
            || self.view.scale <= 0.0
        {
            return;
        }
        self.paint_background(cx);
        let moving = self.camera.is_active()
            || self
                .drag
                .is_some_and(|drag| drag.moved > super::input::CLICK_SLOP);
        if !self.hover_fade.settled() {
            self.kick(cx);
        }
        cx.begin_turtle(
            Walk {
                abs_pos: Some(self.rect.pos),
                width: Size::Fixed(self.rect.size.x),
                height: Size::Fixed(self.rect.size.y),
                ..Default::default()
            },
            Layout {
                clip_x: true,
                clip_y: true,
                ..Layout::default()
            },
        );
        if self.message.is_empty() {
            let bounds = visible_world(self);
            let featured = self.reserve_featured(cx, bounds);
            self.paint_lines(cx, bounds);
            self.paint_halos(cx);
            let dots = self.paint_dots(cx, bounds, !moving);
            if !moving {
                self.paint_captions(cx, bounds);
            }
            let dense_overview = self.model.layout().node_count() > 5_000
                && self.view.scale < self.home_view().scale * 1.4;
            let hubs_only = moving || (dense_overview && !self.focus_active());
            self.place_labels(cx, bounds, dots, hubs_only);
            self.paint_labels(cx);
            self.paint_featured(cx, featured);
        } else {
            self.paint_message(cx);
        }
        cx.end_turtle();
    }

    fn paint_background(&mut self, cx: &mut Cx2d) {
        let origin_x = self.map_rect.pos.x - self.rect.pos.x;
        let origin_y = self.map_rect.pos.y - self.rect.pos.y;
        self.draw_bg.offset = vec2(
            f32_of(self.view.offset.x + origin_x),
            f32_of(self.view.offset.y + origin_y),
        );
        self.draw_bg.scale = self.view.scale;
        self.draw_bg.draw_abs(cx, self.rect);
    }

    fn paint_halos(&mut self, cx: &mut Cx2d) {
        let scale = f64::from(self.view.scale);
        let selected = self.selected.map(|node| (node, HALO_SELECTED));
        let hover = self
            .hover
            .filter(|node| self.selected != Some(*node))
            .map(|node| (node, HALO_HOVER * f32_of(self.hover_fade.value)));
        self.draw_dot.begin_many_instances(cx);
        for (node, strength) in selected.into_iter().chain(hover) {
            if strength <= 0.0 {
                continue;
            }
            let Some(point) = self.model.layout().point(node) else {
                continue;
            };
            let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
            let screen = (f64::from(self.model.layout().radius(node)) * scale).max(2.0);
            let outer = if self.selected == Some(node) {
                screen + 4.0
            } else {
                screen
            };
            let reach = outer + f64::from(HALO_REACH);
            self.draw_dot.fill = color(self.model.color(node), 1.0);
            self.draw_dot.border = vec4(0.0, 0.0, 0.0, 0.0);
            self.draw_dot.border_size = 0.0;
            self.draw_dot.radius = f32_of(outer);
            self.draw_dot.halo = strength;
            self.draw_dot.halo_reach = HALO_REACH;
            self.draw_dot.draw_abs(
                cx,
                Rect {
                    pos: dvec2(centre.x - reach, centre.y - reach),
                    size: dvec2(reach * 2.0, reach * 2.0),
                },
            );
            self.draw_dot.halo = 0.0;
        }
        self.draw_dot.end_many_instances(cx);
    }

    fn focus_active(&self) -> bool {
        self.hover.is_some()
    }

    fn reserve_featured(
        &mut self,
        cx: &mut Cx2d,
        bounds: [f32; 4],
    ) -> [Option<(usize, Featured)>; 2] {
        self.placed.clear();
        let hover = self.hover.filter(|node| Some(*node) != self.selected);
        [self.selected, hover].map(|node| {
            let node = node?;
            let label = self.featured_box(cx, node, bounds)?;
            self.placed.push(label.plate);
            Some((node, label))
        })
    }

    fn paint_lines(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        let width = (1.1 * self.view.scale).clamp(1.0, 1.6);
        let hovering = self.focus_active();
        let scope = self.scope_rank();
        self.draw_line.begin_many_instances(cx);
        for_each_visible_edge(self.model.layout(), bounds, |edge, a, b| {
            let touches =
                |node: Option<usize>| node.is_some_and(|node| node == edge.from || node == edge.to);
            let out_of_scope = scope.is_some_and(|rank| {
                self.model.rank(edge.from) != rank && self.model.rank(edge.to) != rank
            });
            let (hex, alpha, line_width) = if touches(self.selected) {
                (ACCENT, 0.85, width + 0.6)
            } else if touches(self.hover) {
                (TEXT, 0.7, width + 0.4)
            } else if hovering || out_of_scope {
                (LINE, LINE_ALPHA * DIM, width)
            } else {
                (LINE, LINE_ALPHA, width)
            };
            let start = self.view.to_screen(self.map_rect, a[0], a[1]);
            let end = self.view.to_screen(self.map_rect, b[0], b[1]);
            self.draw_line.along = 0.0;
            self.draw_line.span = 1.0;
            self.draw_line.phase = self.flow_phase;
            self.draw_line.flow = flow_strength(
                touches(self.hover),
                false,
                touches(self.selected),
                self.selection_age,
                self.reduced_motion,
            );
            segment::draw_segment(
                &mut self.draw_line,
                cx,
                self.rect,
                (start, end),
                line_width,
                color(hex, alpha),
            );
        });
        self.draw_line.end_many_instances(cx);
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_dots(&mut self, cx: &mut Cx2d, bounds: [f32; 4], reserve: bool) -> Range<usize> {
        let scale = f64::from(self.view.scale);
        let (gap, ring) = recent_ring(scale);
        let dense = super::input::is_dense(self.model.layout(), self.view);
        let minimum = super::input::minimum_dot(self.model.layout(), self.view);
        let hovering = self.focus_active();
        let scope = self.scope_rank();
        let first = self.placed.len();
        self.draw_dot.begin_many_instances(cx);
        for node in 0..self.model.layout().node_count() {
            let Some(point) = self.model.layout().point(node) else {
                continue;
            };
            let radius = self.model.layout().radius(node);
            let screen = (f64::from(radius) * scale).max(minimum);
            let selected = self.selected == Some(node);
            let recent = !dense && self.model.recently_changed(node);
            if !dot_visible(
                bounds,
                point,
                scale,
                screen,
                selected,
                recent.then_some(screen + ring),
            ) {
                continue;
            }
            let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
            let out_of_scope = scope.is_some_and(|rank| self.model.rank(node) != rank);
            let alpha = if (hovering && !self.is_lit(node)) || out_of_scope {
                DIM
            } else {
                0.95
            };
            if recent {
                self.circle(cx, centre, screen + ring, color(RECENT_RING, alpha));
                self.circle(cx, centre, screen + gap, color(BACKGROUND, 1.0));
            }
            let outer = if selected {
                self.circle(cx, centre, screen + 4.0, color(ACCENT, 1.0));
                self.circle(cx, centre, screen + 2.0, color(BACKGROUND, 1.0));
                screen + 4.0
            } else {
                screen
            };
            self.circle(cx, centre, screen, color(self.model.color(node), alpha));
            if reserve {
                self.placed.push(Rect {
                    pos: dvec2(centre.x - outer, centre.y - outer),
                    size: dvec2(outer * 2.0, outer * 2.0),
                });
            }
        }
        self.draw_dot.end_many_instances(cx);
        first..self.placed.len()
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn circle(&mut self, cx: &mut Cx2d, centre: DVec2, radius: f64, fill: Vec4f) {
        self.rounded(
            cx,
            Rect {
                pos: dvec2(centre.x - radius, centre.y - radius),
                size: dvec2(radius * 2.0, radius * 2.0),
            },
            radius,
            fill,
        );
    }

    fn rounded(&mut self, cx: &mut Cx2d, rect: Rect, radius: f64, fill: Vec4f) {
        self.draw_dot.fill = fill;
        self.draw_dot.border = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_dot.border_size = 0.0;
        self.draw_dot.radius = f32_of(radius);
        self.draw_dot.draw_abs(cx, rect);
    }

    fn label_width(&self, node: usize) -> f64 {
        if self.model.layout().degree(node) >= HUB_DEGREE {
            HUB_LABEL_WIDTH.min((self.rect.size.x * 0.45 - LABEL_GAP).max(0.0))
        } else {
            LABEL_WIDTH
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_captions(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        if self.view.scale < CAPTION_SCALE {
            return;
        }
        let base = if self.focus_active() { 0.35 } else { 0.9 };
        let scope = self.scope_rank();
        self.draw_text.text_style.font_size = META_FONT;
        for caption in self.model.captions() {
            if !inside(bounds, [caption.x, caption.y], 40.0) {
                continue;
            }
            let alpha = if scope.is_some_and(|rank| caption.rank != rank) {
                DIM
            } else {
                base
            };
            self.draw_text.color = color(TEXT_META, alpha);
            let anchor = self.view.to_screen(self.map_rect, caption.x, caption.y);
            let fitted = text_fit::measure(
                &self.draw_text,
                cx,
                &caption.text,
                LABEL_WIDTH.min(self.rect.size.x),
            );
            if fitted.fit == LabelFit::Hidden {
                continue;
            }
            let Some(area) =
                caption_area(self.rect, anchor, dvec2(fitted.width, text_line(META_FONT)))
            else {
                continue;
            };
            if self.placed.iter().any(|seen| overlaps(*seen, area)) {
                continue;
            }
            self.placed.push(area);
            self.label_hits.push(super::input::LabelHit::Caption(area));
            text_fit::draw(&mut self.draw_text, cx, area.pos, &caption.text, fitted);
        }
    }

    fn order_labels(&mut self) {
        let layout = self.model.layout();
        let nodes = layout.node_count();
        if self.labels.len() == nodes {
            return;
        }
        self.labels.clear();
        self.labels.extend((0..nodes).map(|node| LabelSlot {
            node,
            measured: None,
        }));
        let rank = |a: &LabelSlot, b: &LabelSlot| -> Ordering {
            layout
                .degree(b.node)
                .cmp(&layout.degree(a.node))
                .then(a.node.cmp(&b.node))
        };
        if !self
            .labels
            .is_sorted_by(|a, b| rank(a, b) != Ordering::Greater)
        {
            self.labels.sort_unstable_by(rank);
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn place_labels(
        &mut self,
        cx: &mut Cx2d,
        bounds: [f32; 4],
        dots: Range<usize>,
        hubs_only: bool,
    ) {
        self.order_labels();
        self.label_bands.clear(self.rect);
        self.drawn_labels.clear();
        let home = self.home_view().scale.max(f32::EPSILON);
        let zoom = f64::from((self.view.scale / home).max(1.0));
        let allowance = if hubs_only || (self.model.layout().node_count() > 5_000 && zoom < 1.4) {
            HOME_LABELS
        } else {
            HOME_LABELS * zoom * zoom
        };
        let everyone = self.view.scale >= LABEL_SCALE;
        let focus = self.focus_active();
        let featured = [self.selected, self.hover];
        let scope = self.scope_rank();
        let none = 0..0;

        for slot in 0..self.labels.len() {
            let Some(node) = self.labels.get(slot).map(|slot| slot.node) else {
                continue;
            };
            let hub = count(self.drawn_labels.len()) < allowance;
            if self.drawn_labels.len() >= MAX_LABELS
                || (hubs_only && (!hub || self.model.layout().degree(node) < HUB_DEGREE))
                || (!hub && !focus && !everyone)
            {
                break;
            }
            let lit = focus && self.is_lit(node);
            let in_scope = scope.is_none_or(|rank| self.model.rank(node) == rank);
            let wanted = !featured.contains(&Some(node)) && (in_scope || lit);
            let fits = if wanted && (hub || lit || everyone) {
                let skip = if hub || lit { &dots } else { &none };
                self.place_name(cx, slot, bounds, skip, lit || !focus)
            } else {
                None
            };
            if let Some(placed) = fits {
                self.label_bands.insert(placed.plate);
                self.drawn_labels.push(placed);
            }
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn place_name(
        &mut self,
        cx: &mut Cx2d,
        slot: usize,
        bounds: [f32; 4],
        skip: &Range<usize>,
        lit: bool,
    ) -> Option<Placed> {
        let node = self.labels.get(slot)?.node;
        let point = self.model.layout().point(node)?;
        if !inside(bounds, point, 0.0) {
            return None;
        }
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius =
            (f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale)).max(2.0);
        self.draw_text.text_style.font_size = LABEL_FONT;
        let width = self.label_width(node);
        let scale = self.draw_text.font_scale;
        let measured = &mut self.labels.get_mut(slot)?.measured;
        let fit = match *measured {
            Some((w, s, fit)) if w == width && s == scale => fit,
            _ => {
                let fit = text_fit::measure(&self.draw_text, cx, self.model.map_label(node), width);
                *measured = Some((width, scale, fit));
                fit
            }
        };
        if fit.fit == LabelFit::Hidden {
            return None;
        }
        let size = dvec2(
            fit.width + PLATE_PAD * 2.0,
            text_line(LABEL_FONT) + PLATE_PAD,
        );
        let hub = self.model.layout().degree(node) >= HUB_DEGREE;
        let plate = label_plate(self.rect, centre, radius, size, hub, |plate| {
            self.label_bands.available(plate) && label_clear(&self.placed, plate, skip)
        })?;
        Some(Placed {
            node,
            plate,
            fit,
            lit,
        })
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_labels(&mut self, cx: &mut Cx2d) {
        if self.drawn_labels.is_empty() {
            return;
        }
        self.draw_dot.begin_many_instances(cx);
        for slot in 0..self.drawn_labels.len() {
            let Some(&placed) = self.drawn_labels.get(slot) else {
                continue;
            };
            let alpha = if placed.lit { 0.95 } else { 0.3 };
            self.rounded(cx, placed.plate, 4.0, color(BACKGROUND, alpha));
        }
        self.draw_dot.end_many_instances(cx);
        self.draw_text.text_style.font_size = LABEL_FONT;
        for placed in &self.drawn_labels {
            let node = placed.node;
            self.label_hits
                .push(super::input::LabelHit::Node(placed.plate, node));
            self.draw_text.color = color(TEXT, if placed.lit { 0.88 } else { 0.3 });
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(
                    placed.plate.pos.x + PLATE_PAD,
                    placed.plate.pos.y + PLATE_PAD * 0.5,
                ),
                self.model.map_label(node),
                placed.fit,
            );
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn featured_box(&mut self, cx: &mut Cx2d, node: usize, bounds: [f32; 4]) -> Option<Featured> {
        let point = self.model.layout().point(node)?;
        if !inside(bounds, point, 0.0) {
            return None;
        }
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius =
            (f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale)).max(2.0);
        self.draw_text.text_style.font_size = LABEL_FONT;
        let name = text_fit::measure(
            &self.draw_text,
            cx,
            self.model.map_label(node),
            self.label_width(node),
        );
        self.draw_text.text_style.font_size = META_FONT;
        let kind = text_fit::measure(&self.draw_text, cx, self.model.kind(node), LABEL_WIDTH);
        let pad = 6.0;
        let line = text_line(LABEL_FONT);
        let size = dvec2(name.width.max(kind.width) + pad * 2.0, line * 2.0 + pad);
        let plate = label_plate(self.rect, centre, radius, size, true, |plate| {
            self.placed.iter().all(|other| !overlaps(*other, plate))
        })?;
        Some(Featured {
            plate,
            name_at: dvec2(plate.pos.x + pad, plate.pos.y + pad * 0.5),
            name,
            kind,
        })
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_featured(&mut self, cx: &mut Cx2d, featured: [Option<(usize, Featured)>; 2]) {
        for (node, label) in featured.into_iter().flatten() {
            self.label_hits
                .push(super::input::LabelHit::Node(label.plate, node));
            self.draw_dot.begin_many_instances(cx);
            self.rounded(cx, label.plate, 6.0, color(BACKGROUND, 0.92));
            self.draw_dot.end_many_instances(cx);
            self.draw_text.text_style.font_size = LABEL_FONT;
            self.draw_text.color = color(TEXT, 1.0);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                label.name_at,
                self.model.map_label(node),
                label.name,
            );
            self.draw_text.text_style.font_size = META_FONT;
            self.draw_text.color = color(TEXT_META, 1.0);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(
                    label.name_at.x,
                    label.name_at.y + text_line(LABEL_FONT) + 1.0,
                ),
                self.model.kind(node),
                label.kind,
            );
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_message(&mut self, cx: &mut Cx2d) {
        self.draw_text.text_style.font_size = 11.0;
        self.draw_text.color = color(TEXT_META, 1.0);
        let max = (self.rect.size.x - 48.0).max(0.0);
        let fitted = text_fit::measure(&self.draw_text, cx, &self.message, max);
        let pos = dvec2(
            self.rect.pos.x + (self.rect.size.x - fitted.width) * 0.5,
            self.rect.pos.y + self.rect.size.y * 0.5 - 8.0,
        );
        text_fit::draw(&mut self.draw_text, cx, pos, &self.message, fitted);
    }
}

#[cfg(test)]
mod segment_visibility_tests {
    use super::segment_visible;

    #[test]
    fn diagonal_segment_with_overlapping_bounds_but_no_viewport_crossing_is_culled() {
        assert!(!segment_visible(
            [0.0, 0.0, 5.0, 5.0],
            [-10.0, 1.0],
            [1.0, 10.0]
        ));
    }

    #[test]
    fn crossing_segment_remains_visible() {
        assert!(segment_visible(
            [0.0, 0.0, 5.0, 5.0],
            [-10.0, -10.0],
            [10.0, 10.0]
        ));
    }

    #[test]
    fn a_large_hub_keeps_every_spoke_even_in_a_tiny_viewport() -> Result<(), &'static str> {
        let keys = vec!["node"; 4_144];
        let edges: Vec<_> = (1..keys.len()).map(|node| (0, node)).collect();
        let layout = super::EstateLayout::compute(&keys, &[], &edges);
        let [x, y] = layout.point(0).ok_or("missing hub")?;
        let bounds = [x - 1.0, y - 1.0, x + 1.0, y + 1.0];
        let count = |bounds| {
            let mut count = 0;
            super::for_each_visible_edge(&layout, bounds, |_, _, _| count += 1);
            count
        };
        assert_eq!(count(bounds), 4_143);
        assert_eq!(count([-2.0; 4]), 0);
        Ok(())
    }

    #[test]
    fn hub_label_skips_dot_collisions_but_respects_featured_and_placed_text() {
        use makepad_widgets::{Rect, dvec2};
        let plate = |x| Rect {
            pos: dvec2(x, 10.0),
            size: dvec2(10.0, 10.0),
        };
        let placed = [plate(0.0), plate(20.0), plate(40.0), plate(60.0)];
        assert!(!super::label_clear(&placed, plate(0.0), &(1..3)));
        assert!(super::label_clear(&placed, plate(20.0), &(1..3)));
        assert!(!super::label_clear(&placed, plate(40.0), &(0..0)));
        assert!(!super::label_clear(&placed, plate(60.0), &(1..3)));
    }

    #[test]
    fn edge_blocks_keep_the_exact_order_of_visible_edges() -> Result<(), &'static str> {
        let keys = vec!["node"; 407];
        let edges: Vec<_> = (1..keys.len())
            .filter(|node| node % 19 != 0)
            .map(|node| (node / 19 * 19, node))
            .collect();
        let layout = super::EstateLayout::compute(&keys, &[], &edges);
        for &[x, y] in layout.points().iter().step_by(7) {
            for radius in [0.0, 2.0, 35.0, 200.0, layout.width().max(layout.height())] {
                let bounds = [x - radius, y - radius, x + radius, y + radius];
                let mut expected = Vec::new();
                for &edge in layout.edges() {
                    let a = layout.point(edge.from).ok_or("missing edge start")?;
                    let b = layout.point(edge.to).ok_or("missing edge end")?;
                    if segment_visible(bounds, a, b) {
                        expected.push((edge, a, b));
                    }
                }
                let mut actual = Vec::new();
                super::for_each_visible_edge(&layout, bounds, |edge, a, b| {
                    actual.push((edge, a, b))
                });
                assert_eq!(actual, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn visible_service_captions_stay_inside_the_canvas_and_offscreen_anchors_are_skipped() {
        use makepad_widgets::{Rect, dvec2};
        let canvas = Rect {
            pos: dvec2(80.0, 200.0),
            size: dvec2(320.0, 150.0),
        };
        let size = dvec2(160.0, 12.0);
        for (anchor, expected) in [
            (dvec2(100.0, 210.0), dvec2(80.0, 210.0)),
            (dvec2(240.0, 250.0), dvec2(160.0, 250.0)),
            (dvec2(399.0, 349.0), dvec2(240.0, 338.0)),
        ] {
            assert_eq!(
                super::caption_area(canvas, anchor, size),
                Some(Rect {
                    pos: expected,
                    size
                })
            );
        }
        assert!(super::caption_area(canvas, dvec2(79.0, 220.0), size).is_none());
        assert!(super::caption_area(canvas, dvec2(100.0, 220.0), dvec2(321.0, 12.0)).is_none());
    }

    #[test]
    fn nonfinite_positions_and_bounds_cannot_leave_a_visible_edge() {
        let bounds = [0.0, 0.0, 100.0, 100.0];
        let centre = [50.0, 50.0];
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for point in [[bad, 10.0], [10.0, bad]] {
                assert!(!segment_visible(bounds, centre, point));
                assert!(!segment_visible(bounds, point, centre));
                assert!(!super::inside(bounds, point, 1.0));
            }
            for i in 0..4 {
                let mut invalid = bounds;
                invalid[i] = bad;
                assert!(!segment_visible(invalid, centre, [90.0, 90.0]));
                assert!(!super::inside(invalid, centre, 1.0));
            }
            assert!(!super::inside(bounds, centre, bad));
        }
        assert!(segment_visible(bounds, [f32::MIN, 50.0], [f32::MAX, 50.0]));
    }

    #[test]
    fn invalid_label_geometry_is_discarded_before_clamping_or_collision_checks() {
        use makepad_widgets::{Rect, dvec2};
        let canvas = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(300.0, 200.0),
        };
        let anchor = dvec2(100.0, 100.0);
        let size = dvec2(60.0, 20.0);
        let rejected = |rect, point, size| {
            assert!(super::caption_area(rect, point, size).is_none());
            assert!(super::label_plate(rect, point, 3.0, size, true, |_| true).is_none());
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for xy in [dvec2(bad, 10.0), dvec2(10.0, bad)] {
                rejected(Rect { pos: xy, ..canvas }, anchor, size);
                rejected(Rect { size: xy, ..canvas }, anchor, size);
                rejected(canvas, xy, size);
                rejected(canvas, anchor, xy);
            }
            assert!(super::label_plate(canvas, anchor, bad, size, true, |_| true).is_none());
        }
        rejected(
            Rect {
                pos: dvec2(f64::MAX, 0.0),
                size: dvec2(f64::MAX, 200.0),
            },
            anchor,
            size,
        );
    }

    #[test]
    fn exact_width_label_fits_at_fractional_canvas_origin() {
        use makepad_widgets::{Rect, dvec2};
        let canvas = Rect {
            pos: dvec2(0.1, 0.0),
            size: dvec2(100.0, 200.0),
        };
        let centre = dvec2(50.1, 100.0);
        let size = dvec2(100.0, 20.0);
        assert_eq!(
            super::label_plate(canvas, centre, 5.0, size, true, |_| true),
            Some(Rect {
                pos: dvec2(0.1, 67.0),
                size,
            })
        );
        assert!(
            super::label_plate(canvas, centre, 5.0, dvec2(100.01, 20.0), true, |_| true).is_none()
        );
    }

    #[test]
    fn label_bands_match_full_collision_scan_after_resizes_and_at_boundaries() {
        use makepad_widgets::{Rect, dvec2};
        let mut bands = super::LabelBands::default();
        let plate = |x, y| Rect {
            pos: dvec2(x, y),
            size: dvec2(80.0, 20.0),
        };
        for (top, height) in [(-200.0, 560.0), (180.0, 1024.0), (0.0, 2160.0)] {
            bands.clear(Rect {
                pos: dvec2(0.0, top),
                size: dvec2(1440.0, height),
            });
            let mut placed = Vec::new();
            for index in 0..260 {
                let x = f64::from(index * 71 % 1300);
                let y = top + height * f64::from(index * 13 % 32) / 32.0;
                for delta in [-20.0, -19.9, 0.0, 19.9, 20.0] {
                    let area = plate(x, y + delta);
                    assert_eq!(
                        bands.available(area),
                        super::label_clear(&placed, area, &(0..0))
                    );
                }
                let area = plate(x, y);
                bands.insert(area);
                placed.push(area);
            }
        }
    }

    #[test]
    fn dot_culling_uses_painted_minimum_and_ring_extents() {
        let bounds = [0.0, 0.0, 100.0, 100.0];
        assert!(super::dot_visible(
            bounds,
            [-7.0, 50.0],
            0.15,
            2.0,
            false,
            None
        ));
        assert!(super::dot_visible(
            bounds,
            [-8.0, 50.0],
            1.0,
            6.0,
            true,
            None
        ));
        assert!(super::dot_visible(
            bounds,
            [-8.0, 50.0],
            1.0,
            6.0,
            false,
            Some(9.5)
        ));
        assert!(!super::dot_visible(
            bounds,
            [-8.0, 50.0],
            1.0,
            6.0,
            false,
            None
        ));
    }

    #[test]
    fn recent_ring_leaves_room_between_dots_when_zoomed_out() {
        let (gap, outer) = super::recent_ring(0.35);
        assert!(gap > 0.0 && outer > gap && outer < 1.6);
        assert_eq!(super::recent_ring(1.0), (2.0, 3.5));
        assert_eq!(super::recent_ring(3.0), (2.0, 3.5));
    }

    #[test]
    fn crowded_hubs_get_a_vertical_label_inside_either_edge() -> Result<(), &'static str> {
        use makepad_widgets::{Rect, dvec2};
        let canvas = Rect {
            pos: dvec2(30.0, 220.0),
            size: dvec2(600.0, 400.0),
        };
        let blocker = Rect {
            pos: dvec2(185.0, 410.0),
            size: dvec2(290.0, 20.0),
        };
        for x in [35.0, 625.0] {
            let centre = dvec2(x, 420.0);
            let size = dvec2(260.0, 20.0);
            let clear = |plate| !super::overlaps(plate, blocker);
            assert!(super::label_plate(canvas, centre, 5.0, size, false, clear).is_none());
            let plate = super::label_plate(canvas, centre, 5.0, size, true, clear)
                .ok_or("hub title was lost")?;
            assert!(plate.pos.x >= canvas.pos.x && plate.pos.x + size.x <= 630.0);
            assert!(clear(plate) && !plate.contains(centre));
        }
        Ok(())
    }

    #[test]
    fn hub_label_at_a_corner_stays_inside_the_canvas() -> Result<(), &'static str> {
        use makepad_widgets::{Rect, dvec2};
        let canvas = Rect {
            pos: dvec2(30.0, 220.0),
            size: dvec2(600.0, 400.0),
        };
        let size = dvec2(260.0, 20.0);
        for centre in [dvec2(31.0, 221.0), dvec2(629.0, 619.0)] {
            let plate = super::label_plate(canvas, centre, 5.0, size, true, |_| true)
                .ok_or("missing corner label")?;
            assert!(plate.pos.x >= canvas.pos.x && plate.pos.x + size.x <= 630.0);
            assert!(plate.pos.y >= canvas.pos.y && plate.pos.y + size.y <= 620.0);
            assert!(!plate.contains(centre));
        }
        Ok(())
    }
}
