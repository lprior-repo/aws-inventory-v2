use super::*;

/// PortalList items drawn for `visible_len` rows: one `Empty` item when nothing
/// matches, otherwise one item per row.
pub(super) fn item_count(visible_len: usize) -> usize {
    visible_len.max(1)
}

/// Longest friendly kind text, in characters, whose pill hugs it. The kind column
/// holds about 21 characters at body size once the pill's padding is taken off, so
/// 18 leaves a margin; longer kinds fill the column and truncate with an ellipsis.
const KIND_HUG_MAX_CHARS: usize = 18;

/// Whether a kind's pill hugs its friendly text (short kinds) rather than filling
/// the kind column and truncating (long kinds).
pub(super) fn kind_pill_hugs(friendly: &str) -> bool {
    friendly.chars().count() <= KIND_HUG_MAX_CHARS
}

/// Content height of the empty block: the search glyph (16), title, detail and the Clear
/// filters button, with the 10-point gaps between them.
const EMPTY_BLOCK_HEIGHT: f64 = 118.0;
/// Content height of the loading line.
const LOADING_BLOCK_HEIGHT: f64 = 20.0;

/// Top margin that centres a block of `block_height` in a table of `table_height`.
/// Never negative: a table shorter than the block puts the block at the top.
pub(super) fn empty_block_top(table_height: f64, block_height: f64) -> f64 {
    ((table_height - block_height) / 2.0).max(0.0)
}

pub(super) fn draw_empty(
    cx: &mut Cx2d,
    list: &mut PortalList,
    status: &str,
    loading: bool,
    table_height: f64,
) {
    // The list offers a slot for every visible position; only the first gets the
    // empty block, so the message is not repeated down the page.
    let mut drawn = false;
    let block_height = if loading {
        LOADING_BLOCK_HEIGHT
    } else {
        EMPTY_BLOCK_HEIGHT
    };
    let top = empty_block_top(table_height, block_height);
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
        item.label(cx, ids!(empty_text)).set_text(cx, status);
        item.label(cx, ids!(table_empty_detail))
            .set_text(cx, status);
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
