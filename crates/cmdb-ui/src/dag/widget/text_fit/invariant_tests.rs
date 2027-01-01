use super::{GlyphSpan, LabelFit, fit_label};

#[test]
fn width_equal_to_max_is_whole_but_epsilon_above_can_hide() {
    let glyphs = [
        GlyphSpan {
            cluster: 0,
            left: 0.0,
            right: 5.0,
        },
        GlyphSpan {
            cluster: 1,
            left: 10.0,
            right: 20.0,
        },
    ];
    assert_eq!(fit_label(glyphs, 20.0, 20.0, 12.0), LabelFit::Whole);
    assert_eq!(
        fit_label(glyphs, 20.0_f32.next_up(), 20.0, 12.0),
        LabelFit::Hidden
    );
}

#[test]
fn cut_uses_cluster_start_when_second_glyph_crosses_budget() {
    let glyphs = [
        GlyphSpan {
            cluster: 0,
            left: 0.0,
            right: 5.0,
        },
        GlyphSpan {
            cluster: 1,
            left: 5.0,
            right: 10.0,
        },
        GlyphSpan {
            cluster: 1,
            left: 10.0,
            right: 15.0,
        },
    ];
    assert_eq!(
        fit_label(glyphs, 15.0, 14.0, 4.0),
        LabelFit::Truncated { end: 1, width: 5.0 }
    );
}

#[test]
fn exact_budget_retains_a_multibyte_prefix_but_not_a_gap_beyond_it() {
    for (left, expected) in [
        (8.0, LabelFit::Truncated { end: 3, width: 8.0 }),
        (8.0_f32.next_up(), LabelFit::Hidden),
    ] {
        let glyphs = [
            GlyphSpan {
                cluster: 0,
                left: 0.0,
                right: 8.0,
            },
            GlyphSpan {
                cluster: 3,
                left,
                right: 16.0,
            },
        ];
        assert_eq!(fit_label(glyphs, 16.0, 12.0, 4.0), expected, "{left}");
    }
}

#[test]
fn negative_or_nonfinite_cluster_start_hides_instead_of_truncating() {
    for left in [-2.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
        let glyphs = [
            GlyphSpan {
                cluster: 0,
                left: 0.0,
                right: 5.0,
            },
            GlyphSpan {
                cluster: 1,
                left,
                right: 20.0,
            },
        ];
        assert_eq!(
            fit_label(glyphs, 20.0, 19.0, 4.0),
            LabelFit::Hidden,
            "{left}"
        );
    }
}
