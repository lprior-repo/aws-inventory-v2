use makepad_widgets::{ButtonRef, Cx, DrawText, LabelRef, Rect, TooltipPosition};

pub(crate) const LABEL_INSET: f64 = 6.0;

pub(crate) const CHIP_INSET: f64 = 13.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TipRequest {
    Show {
        rect: Rect,
        text: String,
        side: TooltipPosition,
    },
    Hide,
}

pub(crate) fn is_cut_short(full_width: f64, room: f64) -> bool {
    full_width > room
}

pub(crate) fn group_tip(any_cut: bool, lines: &[&str]) -> Option<String> {
    if !any_cut {
        return None;
    }
    let shown: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !line.is_empty())
        .collect();
    Some(shown.join("\n"))
}

pub(crate) fn row_group_tip(cells: &[(&str, bool)]) -> Option<String> {
    let any_cut = cells.iter().any(|(text, cut)| !text.is_empty() && *cut);
    let lines: Vec<&str> = cells.iter().map(|(text, _)| *text).collect();
    group_tip(any_cut, &lines)
}

fn laid_out_width(cx: &mut Cx, draw_text: &mut DrawText, text: &str) -> f64 {
    let laidout = draw_text.layout(cx, 0.0, 0.0, None, false, Default::default(), text);
    f64::from(laidout.size_in_lpxs.width) * f64::from(draw_text.font_scale)
}

pub(crate) fn label_is_cut_short(cx: &mut Cx, label: &LabelRef) -> bool {
    let room = label.area().rect(cx).size.x - LABEL_INSET;
    let text = label.text();
    let Some(mut inner) = label.borrow_mut() else {
        return false;
    };
    is_cut_short(laid_out_width(cx, &mut inner.draw_text, &text), room)
}

pub(crate) fn chip_is_cut_short(cx: &mut Cx, chip: &ButtonRef) -> bool {
    let room = chip.area().rect(cx).size.x - CHIP_INSET;
    let text = chip.text();
    let Some(mut inner) = chip.borrow_mut() else {
        return false;
    };
    is_cut_short(laid_out_width(cx, &mut inner.draw_text, &text), room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_text_wider_than_its_room_when_checked_then_it_is_cut_short() {
        assert!(is_cut_short(150.0, 149.0 - CHIP_INSET));
    }

    #[test]
    fn given_text_that_fits_when_checked_then_it_is_not_cut_short() {
        assert!(!is_cut_short(118.0, 149.0 - CHIP_INSET));
        assert!(!is_cut_short(120.0, 260.0 - LABEL_INSET));
    }

    #[test]
    fn given_text_exactly_as_wide_as_its_room_when_checked_then_it_is_not_cut_short() {
        assert!(!is_cut_short(136.0, 136.0));
    }

    #[test]
    fn given_a_cut_value_in_a_row_when_tipped_then_every_value_is_listed_on_its_own_line() {
        let tip = group_tip(
            true,
            &["Checkout worker 6", "i-000006", "EC2 · Network interface"],
        );
        assert_eq!(
            tip.as_deref(),
            Some("Checkout worker 6\ni-000006\nEC2 · Network interface")
        );
    }

    #[test]
    fn row_group_tip_preserves_region_and_only_rendered_account() {
        let name = "worker";
        let id = "id";
        let kind = "kind";
        let region = "ap-southeast-7";
        let account = "123456789012";
        assert_eq!(
            row_group_tip(&[
                (name, false),
                (id, false),
                (kind, false),
                (region, true),
                ("", false),
            ])
            .as_deref(),
            Some("worker\nid\nkind\nap-southeast-7")
        );
        assert_eq!(
            row_group_tip(&[
                (name, false),
                (id, false),
                (kind, false),
                (region, false),
                (account, true),
            ])
            .as_deref(),
            Some("worker\nid\nkind\nap-southeast-7\n123456789012")
        );
        assert_eq!(
            row_group_tip(&[
                (name, false),
                (id, false),
                (kind, false),
                (region, false),
                ("", true),
            ]),
            None
        );
        assert_eq!(
            row_group_tip(&[
                (name, false),
                (id, false),
                (kind, false),
                (region, false),
                (account, false),
            ]),
            None
        );
    }

    #[test]
    fn given_no_cut_value_in_a_row_when_tipped_then_there_is_no_tip() {
        assert_eq!(group_tip(false, &["Checkout worker 6", "i-000006"]), None);
    }

    #[test]
    fn given_an_empty_value_in_a_cut_row_when_tipped_then_the_empty_line_is_dropped() {
        assert_eq!(
            group_tip(true, &["", "i-000006"]),
            Some("i-000006".to_owned())
        );
    }
}
