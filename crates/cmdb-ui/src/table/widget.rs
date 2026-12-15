use super::*;

/// PortalList items drawn for `visible_len` rows: one `Empty` item when nothing
/// matches, otherwise one item per row.
pub(super) fn item_count(visible_len: usize) -> usize {
    visible_len.max(1)
}

pub(super) fn draw_empty(cx: &mut Cx2d, list: &mut PortalList, status: &str, loading: bool) {
    // The list offers a slot for every visible position; only the first gets the
    // empty block, so the message is not repeated down the page.
    let mut drawn = false;
    while let Some(item_id) = list.next_visible_item(cx) {
        if std::mem::replace(&mut drawn, true) {
            continue;
        }
        let item = list.item(cx, item_id, id!(Empty));
        item.view(cx, ids!(loading_block)).set_visible(cx, loading);
        item.view(cx, ids!(empty_block)).set_visible(cx, !loading);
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
}
