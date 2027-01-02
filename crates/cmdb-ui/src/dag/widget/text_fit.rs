use makepad_widgets::{Align, Cx2d, DVec2, DrawText, dvec2};

use crate::dag::view::f32_of;

const ELLIPSIS: &str = "…";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LabelFit {
    Whole,
    Truncated { end: usize, width: f32 },
    Hidden,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GlyphSpan {
    pub cluster: usize,
    pub left: f32,
    pub right: f32,
}

pub(super) fn fit_label(
    glyphs: impl IntoIterator<Item = GlyphSpan>,
    width: f32,
    max_width: f32,
    ellipsis: f32,
) -> LabelFit {
    if width <= max_width {
        return LabelFit::Whole;
    }
    let budget = max_width - ellipsis;
    let mut cluster: Option<(usize, f32)> = None;
    let mut first_cluster = true;
    for glyph in glyphs {
        let start = next_cluster(cluster, glyph, &mut first_cluster);
        cluster = Some(start);
        if glyph.right > budget {
            return over_budget_fit(first_cluster, start, budget);
        }
    }
    LabelFit::Hidden
}

fn next_cluster(
    cluster: Option<(usize, f32)>,
    glyph: GlyphSpan,
    first_cluster: &mut bool,
) -> (usize, f32) {
    match cluster {
        Some((byte, left)) if byte == glyph.cluster => (byte, left),
        Some(_) => {
            *first_cluster = false;
            (glyph.cluster, glyph.left)
        }
        None => (glyph.cluster, glyph.left),
    }
}

fn over_budget_fit(first_cluster: bool, start: (usize, f32), budget: f32) -> LabelFit {
    if first_cluster || !start.1.is_finite() || start.1 < 0.0 || start.1 > budget {
        return LabelFit::Hidden;
    }
    LabelFit::Truncated {
        end: start.0,
        width: start.1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FittedText {
    pub fit: LabelFit,
    pub width: f64,
    pub height: f32,
    pub ink_offset: f32,
}

pub(crate) fn measure(
    draw_text: &DrawText,
    cx: &mut Cx2d,
    text: &str,
    max_width: f64,
) -> FittedText {
    measure_with_ellipsis(draw_text, cx, text, max_width, true)
}

pub(super) fn measure_with_ellipsis(
    draw_text: &DrawText,
    cx: &mut Cx2d,
    text: &str,
    max_width: f64,
    reserve_ellipsis: bool,
) -> FittedText {
    let scale = draw_text.font_scale.max(0.0001);
    let laid = draw_text.layout(cx, 0.0, 0.0, None, false, Align::default(), text);
    let full = laid.size_in_lpxs.width;
    let height = laid.size_in_lpxs.height * scale;
    let ink_offset = laid.ink_center_offset_in_lpxs() * scale;
    let max = f32_of(max_width) / scale;
    if full <= max {
        return FittedText {
            fit: LabelFit::Whole,
            width: f64::from(full * scale),
            height,
            ink_offset,
        };
    }
    let ellipsis = if reserve_ellipsis {
        draw_text
            .layout(cx, 0.0, 0.0, None, false, Align::default(), ELLIPSIS)
            .size_in_lpxs
            .width
    } else {
        0.0
    };
    let glyphs = laid
        .rows
        .first()
        .map_or(&[][..], |row| row.glyphs.as_slice());
    let fit = fit_label(
        glyphs.iter().map(|glyph| GlyphSpan {
            cluster: glyph.cluster,
            left: glyph.origin_in_lpxs.x,
            right: glyph.origin_in_lpxs.x + glyph.advance_in_lpxs(),
        }),
        full,
        max,
        ellipsis,
    );
    let width = match fit {
        LabelFit::Whole => full,
        LabelFit::Truncated { width, .. } => width + ellipsis,
        LabelFit::Hidden => 0.0,
    };
    FittedText {
        fit,
        width: f64::from(width * scale),
        height,
        ink_offset,
    }
}

pub(super) fn title_lines(
    mut text: &str,
    limit: usize,
    mut measure: impl FnMut(&str, bool) -> FittedText,
) -> [Option<(&str, FittedText)>; 3] {
    let mut lines = [None; 3];
    let inner_limit = limit.min(lines.len());
    for (row, line) in lines.iter_mut().take(inner_limit).enumerate() {
        let final_row = row.saturating_add(1) >= inner_limit;
        let fit = measure(text, final_row);
        if fit.fit == LabelFit::Whole || final_row {
            place_line(line, text, fit);
            break;
        }
        // Intermediate rows are split probes, not ellipsized draw results.
        // If a safe split cannot be drawn whole, fall back to the normal fit.
        if let Some(tail) = split_probe(line, text, fit.fit, &mut measure) {
            text = tail;
            continue;
        }
        let fallback = measure(text, true);
        place_line(line, text, fallback);
        break;
    }
    lines
}

fn place_line<'a>(line: &mut Option<(&'a str, FittedText)>, text: &'a str, fit: FittedText) {
    if fit.fit != LabelFit::Hidden {
        *line = Some((text, fit));
    }
}

fn split_probe<'a>(
    line: &mut Option<(&'a str, FittedText)>,
    text: &'a str,
    fit: LabelFit,
    measure: &mut impl FnMut(&str, bool) -> FittedText,
) -> Option<&'a str> {
    let LabelFit::Truncated { end, .. } = fit else {
        return None;
    };
    if end == 0 {
        return None;
    }
    let prefix = text.get(..end)?;
    let cut = prefix
        .rfind(['-', '_', '/', ' '])
        .map(|position| position.saturating_add(1))
        .filter(|&position| position >= end.saturating_mul(2) / 3)
        .unwrap_or(end);
    let (head, tail) = text.split_at_checked(cut)?;
    let head_fit = measure(head, true);
    if head_fit.fit != LabelFit::Whole {
        return None;
    }
    *line = Some((head, head_fit));
    Some(tail)
}

pub(crate) fn draw(
    draw_text: &mut DrawText,
    cx: &mut Cx2d,
    pos: DVec2,
    text: &str,
    fitted: FittedText,
) {
    match fitted.fit {
        LabelFit::Whole => draw_text.draw_abs(cx, pos, text),
        LabelFit::Truncated { end, width } => {
            let Some(prefix) = text.get(..end) else {
                return;
            };
            draw_text.draw_abs(cx, pos, prefix);
            let advance = f64::from(width * draw_text.font_scale);
            draw_text.draw_abs(cx, dvec2(pos.x + advance, pos.y), ELLIPSIS);
        }
        LabelFit::Hidden => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{GlyphSpan, LabelFit, fit_label};

    fn run(text: &str, advance: f32) -> (Vec<GlyphSpan>, f32) {
        let glyphs: Vec<GlyphSpan> = text
            .char_indices()
            .zip(0_u16..)
            .map(|((cluster, _), slot)| GlyphSpan {
                cluster,
                left: f32::from(slot) * advance,
                right: f32::from(slot) * advance + advance,
            })
            .collect();
        let width = glyphs.last().map_or(0.0, |glyph| glyph.right);
        (glyphs, width)
    }

    #[test]
    fn oversized_label_with_incomplete_glyph_spans_is_hidden() {
        assert_eq!(fit_label([], 100.0, 20.0, 4.0), LabelFit::Hidden);
        assert_eq!(
            fit_label(
                [GlyphSpan {
                    cluster: 0,
                    left: 0.0,
                    right: 5.0,
                }],
                100.0,
                20.0,
                4.0,
            ),
            LabelFit::Hidden
        );
        assert_eq!(fit_label([], 5.0, 20.0, 4.0), LabelFit::Whole);
    }

    #[test]
    fn a_gap_before_the_cut_cannot_exceed_the_ellipsis_budget() {
        let glyphs = [
            GlyphSpan {
                cluster: 0,
                left: 0.0,
                right: 5.0,
            },
            GlyphSpan {
                cluster: 1,
                left: 10.0,
                right: 15.0,
            },
        ];
        assert_eq!(fit_label(glyphs, 15.0, 12.0, 4.0), LabelFit::Hidden);
    }

    #[test]
    fn short_label_is_drawn_whole() {
        let (glyphs, width) = run("us-east-1", 6.0);
        assert_eq!(fit_label(glyphs, width, 146.0, 6.0), LabelFit::Whole);
    }

    #[test]
    fn label_exactly_filling_the_box_is_not_cut() {
        let (glyphs, width) = run("vpc-064bd2491f61f83ed", 5.0);
        assert_eq!(fit_label(glyphs, width, 105.0, 6.0), LabelFit::Whole);
    }

    #[test]
    fn long_label_is_cut_so_text_and_ellipsis_fit_the_box() {
        let label = "AWS::ApiOnly::Ec2ClassicLinkDnsSupport";
        let (glyphs, width) = run(label, 6.0);
        let (max_width, ellipsis) = (146.0, 7.0);
        let fit = fit_label(glyphs, width, max_width, ellipsis);
        assert_eq!(
            fit,
            LabelFit::Truncated {
                end: 23,
                width: 138.0
            }
        );
        assert_eq!(label.get(..23), Some("AWS::ApiOnly::Ec2Classi"));
        assert!(138.0 + ellipsis <= max_width);
    }

    #[test]
    fn cut_never_splits_a_multi_glyph_cluster() {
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
                cluster: 2,
                left: 10.0,
                right: 15.0,
            },
            GlyphSpan {
                cluster: 2,
                left: 15.0,
                right: 20.0,
            },
            GlyphSpan {
                cluster: 4,
                left: 20.0,
                right: 25.0,
            },
        ];
        assert_eq!(
            fit_label(glyphs, 25.0, 22.0, 4.0),
            LabelFit::Truncated {
                end: 2,
                width: 10.0
            }
        );
    }

    #[test]
    fn box_too_narrow_for_one_glyph_and_ellipsis_hides_the_label() {
        let (glyphs, width) = run("subnet-0bb002", 6.0);
        assert_eq!(fit_label(glyphs, width, 10.0, 6.0), LabelFit::Hidden);
    }

    #[test]
    fn wrapping_preserves_the_complete_policy_name_and_breaks_at_separators() {
        let title = "backstage-provisioner-load-balancing";
        let measure = |part: &str, reserve_ellipsis: bool| {
            let (glyphs, width) = run(part, 6.0);
            let ellipsis = if reserve_ellipsis { 6.0 } else { 0.0 };
            super::FittedText {
                fit: fit_label(glyphs, width, 144.0, ellipsis),
                width: f64::from(width.min(144.0)),
                height: 14.0,
                ink_offset: 0.0,
            }
        };
        let lines = super::title_lines(title, 3, measure);
        let parts = lines
            .into_iter()
            .flatten()
            .map(|(part, fit)| {
                assert_eq!(fit.fit, LabelFit::Whole);
                part
            })
            .collect::<Vec<_>>();
        assert_eq!(parts, ["backstage-provisioner-", "load-balancing"]);
        assert_eq!(parts.concat(), title);
        let single = super::title_lines(title, 1, measure);
        assert_eq!(single.into_iter().flatten().count(), 1);
        assert_eq!(
            single.first().copied().flatten(),
            Some((title, measure(title, true)))
        );
    }

    fn fixed_width_measure(text: &str, reserve_ellipsis: bool) -> super::FittedText {
        let (glyphs, width) = run(text, 6.0);
        let ellipsis = if reserve_ellipsis { 6.0 } else { 0.0 };
        let fit = fit_label(glyphs, width, 60.0, ellipsis);
        let fitted_width = match fit {
            LabelFit::Whole => width,
            LabelFit::Truncated {
                width: matched_width,
                ..
            } => matched_width + ellipsis,
            LabelFit::Hidden => 0.0,
        };
        super::FittedText {
            fit,
            width: f64::from(fitted_width),
            height: 14.0,
            ink_offset: 0.0,
        }
    }

    #[test]
    fn hidden_split_probe_recovers_with_normal_ellipsis_fit() {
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
        ];
        let measure = |_: &str, reserve_ellipsis: bool| {
            let ellipsis = if reserve_ellipsis { 4.0 } else { 0.0 };
            let fit = fit_label(glyphs, 15.0, 12.0, ellipsis);
            let width = match fit {
                LabelFit::Whole => 15.0,
                LabelFit::Truncated { width, .. } => width + ellipsis,
                LabelFit::Hidden => 0.0,
            };
            super::FittedText {
                fit,
                width: f64::from(width),
                height: 14.0,
                ink_offset: 0.0,
            }
        };
        assert_eq!(measure("ab", false).fit, LabelFit::Hidden);
        assert_eq!(
            measure("ab", true).fit,
            LabelFit::Truncated { end: 1, width: 5.0 }
        );
        let lines = super::title_lines("ab", 2, measure);
        assert_eq!(lines, [Some(("ab", measure("ab", true))), None, None]);
    }

    #[test]
    fn intermediate_title_rows_use_full_width_before_ellipsizing() {
        for title in ["abcdefghijklmnopqrst", "éééééééééééééééééééé"] {
            let lines = super::title_lines(title, 2, fixed_width_measure);
            let parts = lines
                .into_iter()
                .flatten()
                .map(|(part, fit)| {
                    assert_eq!(fit.fit, LabelFit::Whole);
                    assert_eq!(fit.width, 60.0);
                    part
                })
                .collect::<Vec<_>>();
            assert_eq!(parts.len(), 2);
            assert_eq!(parts.concat(), title);
        }

        let overflow = "abcdefghijklmnopqrstu";
        let lines = super::title_lines(overflow, 2, fixed_width_measure);
        let first = lines.first().copied().flatten();
        assert_eq!(
            first.map(|(part, fit)| (part, fit.fit)),
            Some(("abcdefghij", LabelFit::Whole))
        );
        let last = lines.get(1).copied().flatten();
        assert_eq!(
            last.map(|(part, fit)| (part, fit.fit)),
            Some((
                "klmnopqrstu",
                LabelFit::Truncated {
                    end: 9,
                    width: 54.0,
                },
            ))
        );

        let single = super::title_lines(overflow, 1, fixed_width_measure);
        assert_eq!(
            single.first().copied().flatten(),
            Some((overflow, fixed_width_measure(overflow, true)))
        );
    }
}

#[cfg(test)]
mod invariant_tests;
