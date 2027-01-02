use super::ResourceTable;
use makepad_widgets::{
    Cx, Cx2d, DrawStep, DrawStepApi, Event, LabelWidgetRefExt, LiveId, PortalList,
    PortalListWidgetRefExt, Scope, ScriptApply, ScriptMod, ViewWidgetRefExt, Walk, Widget, id, ids,
    script_apply_eval,
};

pub(super) fn item_count(visible_len: usize) -> usize {
    visible_len.max(1)
}

const KIND_HUG_MAX_CHARS: usize = 18;

pub(super) fn kind_pill_hugs(friendly: &str) -> bool {
    friendly.chars().count() <= KIND_HUG_MAX_CHARS
}

const EMPTY_BLOCK_HEIGHT: f64 = 118.0;
const LOADING_BLOCK_HEIGHT: f64 = 20.0;

pub(super) fn empty_block_top(table_height: f64, block_height: f64) -> f64 {
    ((table_height - block_height) / 2.0).max(0.0)
}

fn empty_title(inventory_failed: bool) -> &'static str {
    if inventory_failed {
        "Inventory unavailable"
    } else {
        "No matching items"
    }
}

pub(super) struct EmptyStatus<'a> {
    pub text: &'a str,
    pub loading: bool,
    pub inventory_failed: bool,
}

pub(super) fn draw_empty(
    cx: &mut Cx2d,
    list: &mut PortalList,
    status: EmptyStatus<'_>,
    table_height: f64,
) {
    let EmptyStatus {
        text,
        loading,
        inventory_failed,
    } = status;
    let block_height = if loading {
        LOADING_BLOCK_HEIGHT
    } else {
        EMPTY_BLOCK_HEIGHT
    };
    let top = empty_block_top(table_height, block_height);
    let mut drawn = false;
    while let Some(item_id) = list.next_visible_item(cx) {
        if std::mem::replace(&mut drawn, true) {
            continue;
        }
        let item = list.item(cx, item_id, id!(Empty));
        let mut loading_block = item.view(cx, ids!(loading_block));
        loading_block.set_visible(cx, loading);
        script_apply_eval!(cx, loading_block, {
            margin: mod.turtle.Inset{top: #(top) left: 0 right: 0 bottom: 0}
        });
        let mut empty_block = item.view(cx, ids!(empty_block));
        empty_block.set_visible(cx, !loading);
        script_apply_eval!(cx, empty_block, {
            margin: mod.turtle.Inset{top: #(top) left: 0 right: 0 bottom: 0}
        });
        item.label(cx, ids!(empty_text)).set_text(cx, text);
        item.label(cx, ids!(table_empty_title))
            .set_text(cx, empty_title(inventory_failed));
        item.label(cx, ids!(table_empty_detail)).set_text(cx, text);
        item.draw_all_unscoped(cx);
    }
}

impl Widget for ResourceTable {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                self.draw_list(cx, &mut list);
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if let Some(frame) = self.next_frame.is_event(event) {
            self.tick(cx, frame.time);
        }
        self.view.handle_event(cx, event, scope);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_no_matching_rows_when_item_range_is_computed_then_exactly_one_empty_item_is_drawn() {
        assert_eq!(item_count(0), 1);
    }

    #[test]
    fn given_matching_rows_when_item_range_is_computed_then_one_item_per_row_is_drawn() {
        assert_eq!(item_count(5), 5);
    }

    #[test]
    fn empty_title_distinguishes_inventory_failure_from_no_matches() {
        assert_eq!(empty_title(true), "Inventory unavailable");
        assert_eq!(empty_title(false), "No matching items");
    }

    #[test]
    fn given_a_short_kind_then_the_pill_hugs_it() {
        assert!(kind_pill_hugs("EC2 · Instance"));
    }

    #[test]
    fn given_an_over_wide_kind_then_the_pill_is_capped_and_ellipsized() {
        assert!(!kind_pill_hugs("EC2 · Network interface"));
    }

    #[test]
    fn given_a_table_height_when_the_empty_block_is_placed_then_it_is_vertically_centred() {
        assert_eq!(empty_block_top(600.0, 100.0), 250.0);
        assert_eq!(empty_block_top(40.0, 100.0), 0.0);
    }
}
