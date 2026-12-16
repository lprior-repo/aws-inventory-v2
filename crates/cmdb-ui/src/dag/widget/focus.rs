use makepad_widgets::*;

use super::DagView;
use super::paint::{RELATIONSHIP_SAME_TIER_BEND, SAME_TIER_BEND};
use crate::dag::motion::Fade;
use crate::dag::relations::{EdgeLabel, lineage, relation_labels};
use crate::dag::view::ViewTransform;

/// Closest zoom a focus glide will use, so one isolated node is not blown up.
const FOCUS_MAX_SCALE: f32 = 1.6;
/// Opacity unrelated nodes and edges fade down to while focused.
const DIM_FLOOR: f32 = 0.16;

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
            Some([x, y, width, height]) => ViewTransform::frame(
                self.rect,
                [x, y, width + edge_room, height],
                FOCUS_MAX_SCALE,
            ),
            None => ViewTransform::fit(self.rect, self.dag.width() + edge_room, self.dag.height()),
        }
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
