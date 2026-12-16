//! Hover tips for the text the window ellipsizes. One shared callout serves the rail, the
//! table and the inspector. It is shown from hover actions the app already reads and hides
//! itself on scroll, click or drag, so a tip never takes the keyboard.

use makepad_widgets::*;

/// Text at least this many characters long may be cut short by its column, so its full value
/// gets a tip. A character count stands in for measuring the laid-out width.
pub(crate) const TIP_MIN_CHARS: usize = 24;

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

/// Whether `text` is long enough that a column may cut it short. Counts characters rather
/// than bytes, so a non-ASCII name is never sliced in the middle of a character.
pub(crate) fn needs_tip(text: &str) -> bool {
    text.chars().count() >= TIP_MIN_CHARS
}

/// The tip for a group of values shown together, such as a table row's name, id and kind:
/// every non-empty value on its own line, when any one of them may be cut short. `None` when
/// all of them fit.
pub(crate) fn group_tip(values: &[&str]) -> Option<String> {
    if !values.iter().any(|value| needs_tip(value)) {
        return None;
    }
    let lines: Vec<&str> = values
        .iter()
        .copied()
        .filter(|value| !value.is_empty())
        .collect();
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_text_under_the_limit_when_checked_then_it_needs_no_tip() {
        assert!(!needs_tip("Checkout worker 6"));
        assert!(!needs_tip(&"x".repeat(TIP_MIN_CHARS - 1)));
    }

    #[test]
    fn given_text_at_the_limit_when_checked_then_it_needs_a_tip() {
        assert!(needs_tip(&"x".repeat(TIP_MIN_CHARS)));
    }

    #[test]
    fn given_non_ascii_names_when_checked_then_characters_are_counted_not_bytes() {
        // Each of these is two bytes, so 23 of them are 46 bytes but still under the limit.
        let short = "é".repeat(TIP_MIN_CHARS - 1);
        assert!(short.len() > TIP_MIN_CHARS);
        assert!(!needs_tip(&short));
        assert!(needs_tip(&"é".repeat(TIP_MIN_CHARS)));
    }

    #[test]
    fn given_a_row_with_one_long_value_when_tipped_then_every_value_is_listed_on_its_own_line() {
        let tip = group_tip(&[
            "Checkout worker 6",
            "i-000006",
            "EC2 · Network interface · long",
        ]);
        assert_eq!(
            tip.as_deref(),
            Some("Checkout worker 6\ni-000006\nEC2 · Network interface · long")
        );
    }

    #[test]
    fn given_values_that_all_fit_when_tipped_then_there_is_no_tip() {
        assert_eq!(group_tip(&["Checkout worker 6", "i-000006"]), None);
    }

    #[test]
    fn given_an_empty_value_beside_a_long_one_when_tipped_then_the_empty_line_is_dropped() {
        let long = "y".repeat(TIP_MIN_CHARS);
        assert_eq!(group_tip(&["", &long]), Some(long));
    }
}
