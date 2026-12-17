use makepad_widgets::*;

use super::DagView;
use super::paint::{RELATIONSHIP_SAME_TIER_BEND, SAME_TIER_BEND};
use crate::dag::motion::Fade;
use crate::dag::relations::{EdgeLabel, lineage, relation_labels};
use crate::dag::view::{LABEL_FIT_SCALE, LARGE_LABEL_FIT_SCALE, MIN_SCALE, ViewTransform};

/// Relationship graphs up to this many nodes fit with labels readable.
const LABEL_FIT_NODES: usize = 40;
/// Closest zoom a focus glide will use, so one isolated node is not blown up.
const FOCUS_MAX_SCALE: f32 = 1.6;
/// Opacity unrelated nodes and edges fade down to while focused.
const DIM_FLOOR: f32 = 0.45;

/// Relationship focus: the node it centres on, its directed lineage and the
/// relation text of every edge inside that lineage.
#[derive(Clone, Debug, Default)]
pub(super) struct Focus {
    id: String,
    node: usize,
    related: Vec<bool>,
    labels: Vec<EdgeLabel>,
}

impl Focus {
    fn new(graph: &crate::dag::graph::DagGraph, id: String, node: usize) -> Self {
        let related = lineage(graph, node);
        let labels = relation_labels(graph, &related);
        Self {
            id,
            node,
            related,
            labels,
        }
    }

    pub(super) fn labels(&self) -> &[EdgeLabel] {
        &self.labels
    }
}

impl DagView {
    pub fn fit_graph(&mut self, cx: &mut Cx) {
        self.focus_fade.target = 0.0;
        self.glide_home(cx);
    }

    /// Frames the whole graph as Fit does, centred on `id` when it overflows.
    pub fn fit_around(&mut self, cx: &mut Cx, id: &str) {
        self.framing_anchor = self.graph.index_of(id);
        self.fit_graph(cx);
    }

    /// Focus the relationships of the node with `id`. Returns `false` when
    /// the node is not in the current graph.
    pub fn focus_id(&mut self, cx: &mut Cx, id: &str) -> bool {
        let Some(node) = self.graph.index_of(id) else {
            return false;
        };
        self.focus = Some(Focus::new(&self.graph, id.to_owned(), node));
        self.focus_fade.target = 1.0;
        self.flow_changed(cx);
        self.start_pulse(cx, node);
        self.glide_home(cx);
        true
    }

    /// Snaps the camera so the node with `id` sits at the centre of the canvas, keeping
    /// the zoom. Returns `false` when the node is not in the graph or nothing is drawn.
    pub fn centre_id(&mut self, cx: &mut Cx, id: &str) -> bool {
        let Some(index) = self.graph.index_of(id) else {
            return false;
        };
        let Some(rect) = self.dag.rect(index) else {
            return false;
        };
        if self.rect.size.x < 1.0 || self.rect.size.y < 1.0 {
            return false;
        }
        let here = self.view.to_screen(
            self.rect,
            rect.x + rect.width * 0.5,
            rect.y + rect.height * 0.5,
        );
        let centre = makepad_widgets::dvec2(
            self.rect.pos.x + self.rect.size.x * 0.5,
            self.rect.pos.y + self.rect.size.y * 0.5,
        );
        self.camera.stop();
        let (dx, dy) = (centre.x - here.x, centre.y - here.y);
        let moved = self.view.panned(makepad_widgets::dvec2(dx, dy));
        self.view = self.bounded(moved);
        self.redraw(cx);
        true
    }

    pub fn clear_focus(&mut self, cx: &mut Cx) {
        if self.focused_id().is_none() {
            return;
        }
        self.focus_fade.target = 0.0;
        self.flow_changed(cx);
        self.glide_home(cx);
    }

    /// The focused node id; `None` while unfocused or fading out.
    pub fn focused_id(&self) -> Option<&str> {
        self.focus
            .as_ref()
            .filter(|_| self.focus_fade.target > 0.0)
            .map(|focus| focus.id.as_str())
    }

    /// Double-click: focus a node, or leave focus when it is already focused
    /// or the click landed on empty canvas.
    pub(super) fn toggle_focus(&mut self, cx: &mut Cx, id: Option<String>) {
        match id {
            Some(id) if self.focused_id() != Some(id.as_str()) => {
                self.focus_id(cx, &id);
            }
            _ => self.clear_focus(cx),
        }
    }

    /// Re-resolve focus after the graph was replaced; drop it when its node
    /// left the graph.
    pub(super) fn resolve_focus(&mut self) {
        let Some(focus) = self.focus.take() else {
            return;
        };
        match self.graph.index_of(&focus.id) {
            Some(node) => self.focus = Some(Focus::new(&self.graph, focus.id, node)),
            None => self.focus_fade = Fade::default(),
        }
    }

    pub(super) fn focus_node(&self) -> Option<usize> {
        self.focused_id()
            .and(self.focus.as_ref())
            .map(|focus| focus.node)
    }

    /// Opacity multiplier for a node: 1 when unfocused or related.
    pub(super) fn emphasis(&self, index: usize) -> f32 {
        if self.is_related(index) {
            return 1.0;
        }
        let mix = self.focus_fade.value;
        1.0 - (1.0 - DIM_FLOOR) * crate::dag::view::f32_of(mix)
    }

    /// Opacity multiplier and focus membership for an edge.
    pub(super) fn edge_emphasis(&self, from: usize, to: usize) -> (f32, bool) {
        let on_path = self.focus.is_some() && self.is_related(from) && self.is_related(to);
        if on_path || self.focus.is_none() {
            return (1.0, on_path);
        }
        (self.emphasis(from).min(self.emphasis(to)), false)
    }

    fn is_related(&self, index: usize) -> bool {
        self.focus
            .as_ref()
            .is_none_or(|focus| focus.related.get(index).copied().unwrap_or(false))
    }

    /// Where the camera rests: the focused lineage, else the whole graph.
    pub(super) fn home_view(&self) -> ViewTransform {
        let bounds = self
            .focused_id()
            .and(self.focus.as_ref())
            .and_then(|focus| self.lineage_bounds(&focus.related));
        let edge_room = if self.graph.edges().is_empty()
            || (self.presentation == super::Presentation::Evidence
                && !self.dag.edges().iter().any(|edge| {
                    self.dag
                        .rect(edge.from)
                        .zip(self.dag.rect(edge.to))
                        .is_some_and(|(from, to)| from.x == to.x)
                })) {
            0.0
        } else if self.presentation.relationships() {
            RELATIONSHIP_SAME_TIER_BEND
        } else {
            SAME_TIER_BEND
        };
        match bounds {
            Some([x, y, width, height]) if self.presentation.relationships() => {
                ViewTransform::frame_floored(
                    self.rect,
                    [x, y, width + edge_room, height],
                    FOCUS_MAX_SCALE,
                    self.label_floor(),
                )
            }
            Some([x, y, width, height]) => ViewTransform::frame(
                self.rect,
                [x, y, width + edge_room, height],
                FOCUS_MAX_SCALE,
            ),
            None => self.fit_home(edge_room),
        }
    }

    /// Framing of the whole graph. Relationship graphs never frame below a label-fit
    /// zoom (0.7 when small, 0.6 when large); when they overflow, the view centres on
    /// the selected node.
    fn fit_home(&self, edge_room: f32) -> ViewTransform {
        let width = self.dag.width() + edge_room;
        let height = self.dag.height();
        if self.graph.grid_layout() {
            // A grid has no edge loops to leave room for, so it fits its own extent.
            return ViewTransform::fit_capped(
                self.rect,
                self.dag.width(),
                self.dag.height(),
                crate::dag::view::GRID_FIT_MAX_SCALE,
            );
        }
        if !self.presentation.relationships() {
            return ViewTransform::fit_within(self.rect, width, height, MIN_SCALE);
        }
        let floor = self.label_floor();
        let focus = self
            .selection
            .or(self.framing_anchor)
            .and_then(|index| self.dag.rect(index))
            .map(|rect| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5));
        let extent = self.drawn_extent().unwrap_or([0.0, 0.0, width, height]);
        ViewTransform::label_fit_extent(self.rect, width, height, extent, focus, floor)
    }

    /// The lowest zoom a relationship framing uses: labels stay readable.
    fn label_floor(&self) -> f32 {
        if self.node_count() <= LABEL_FIT_NODES {
            LABEL_FIT_SCALE
        } else {
            LARGE_LABEL_FIT_SCALE
        }
    }

    /// `[min x, min y, max x, max y]` over the drawn node boxes, in layout space.
    fn drawn_extent(&self) -> Option<[f32; 4]> {
        self.dag
            .order()
            .iter()
            .filter_map(|&node| self.dag.rect(node))
            .fold(None, |extent, rect| {
                let [min_x, min_y, max_x, max_y] =
                    extent.unwrap_or([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                Some([
                    min_x.min(rect.x),
                    min_y.min(rect.y),
                    max_x.max(rect.x + rect.width),
                    max_y.max(rect.y + rect.height),
                ])
            })
    }

    pub(super) fn glide_home(&mut self, cx: &mut Cx) {
        if self.rect.size.x < 1.0 || self.rect.size.y < 1.0 {
            self.needs_fit = true;
        } else if self.reduced_motion {
            self.view = self.home_view();
        } else {
            let home = self.home_view();
            self.camera.glide_to(self.view, home);
        }
        if self.reduced_motion {
            self.focus_fade.value = self.focus_fade.target;
            if self.focus_fade.target == 0.0 {
                self.focus = None;
            }
        } else {
            self.kick(cx);
        }
        self.redraw(cx);
    }

    fn lineage_bounds(&self, related: &[bool]) -> Option<[f32; 4]> {
        let mut bounds: Option<[f32; 4]> = None;
        for (index, _) in related.iter().enumerate().filter(|(_, mark)| **mark) {
            let Some(rect) = self.dag.rect(index) else {
                continue;
            };
            let (right, bottom) = (rect.right(), rect.y + rect.height);
            bounds = Some(match bounds {
                None => [rect.x, rect.y, right, bottom],
                Some([l, t, r, b]) => [l.min(rect.x), t.min(rect.y), r.max(right), b.max(bottom)],
            });
        }
        bounds.map(|[l, t, r, b]| [l, t, r - l, b - t])
    }
}
