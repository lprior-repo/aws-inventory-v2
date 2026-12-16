//! Hover tips for the text the window ellipsizes. One shared callout serves the rail, the
//! table and the inspector. It is shown from hover actions the app already reads and hides
//! itself on scroll, click or drag, so a tip never takes the keyboard.
//!
//! Whether a tip is due is decided from the text as laid out and the width its widget has:
//! a tip shows exactly when the full text is wider than the room left for it.

use makepad_widgets::*;

/// Space a label's text does not use, on both sides together, in points.
pub(crate) const LABEL_INSET: f64 = 6.0;

/// Space a rail chip keeps around its text (its left and right padding), in points.
pub(crate) const CHIP_INSET: f64 = 13.0;

/// What the app asks the shared callout to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TipRequest {
    /// Show `text` beside `rect`, on `side` of it.
    Show {
        rect: Rect,
        text: String,
        side: TooltipPosition,
    },
    /// Hide the tip if one is showing.
    Hide,
}

/// Whether text `full_width` wide is cut short in a column with `room` for it.
pub(crate) fn is_cut_short(full_width: f64, room: f64) -> bool {
    full_width > room
}

/// The tip for a group shown together, such as a table row's name, id and kind: every
/// non-empty line, when any one of the group is cut short. `None` when none is.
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

/// Width of `text` as the text system lays it out with this draw style, in points.
fn laid_out_width(cx: &mut Cx, draw_text: &mut DrawText, text: &str) -> f64 {
    let laidout = draw_text.layout(cx, 0.0, 0.0, None, false, Default::default(), text);
    f64::from(laidout.size_in_lpxs.width) * f64::from(draw_text.font_scale)
}

/// Whether a label's text is cut short in the width the label has.
pub(crate) fn label_is_cut_short(cx: &mut Cx, label: &LabelRef) -> bool {
    let room = label.area().rect(cx).size.x - LABEL_INSET;
    let text = label.text();
    let Some(mut inner) = label.borrow_mut() else {
        return false;
    };
    is_cut_short(laid_out_width(cx, &mut inner.draw_text, &text), room)
}

/// Whether a rail chip's text is cut short in the width the chip has.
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
        // A rail kind chip such as "EC2 · Network interface · 1": about 150 points of text in a
        // chip whose room is 149 less the chip inset.
        assert!(is_cut_short(150.0, 149.0 - CHIP_INSET));
    }

    #[test]
    fn given_text_that_fits_when_checked_then_it_is_not_cut_short() {
        // "EC2 · Instance · 1,201" is narrower than the rail chip's room.
        assert!(!is_cut_short(118.0, 149.0 - CHIP_INSET));
        // A name in the wide table column.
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
