//! Single-line labels measured against the shaped glyph run and cut with a
//! trailing ellipsis, so node and relation text always stays inside its box.

use makepad_widgets::*;

use crate::dag::view::f32_of;

const ELLIPSIS: &str = "…";

/// How a single-line label fits a width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum LabelFit {
    /// The whole label fits.
    Whole,
    /// Draw `text[..end]`, `width` wide, followed by an ellipsis.
    Truncated { end: usize, width: f32 },
    /// Not even one cluster and the ellipsis fit.
    Hidden,
}

/// One shaped glyph: the byte offset of its cluster and its pen edges.
#[derive(Clone, Copy, Debug)]
pub(super) struct GlyphSpan {
    pub cluster: usize,
    pub left: f32,
    pub right: f32,
}

/// Fits a label whose shaped run is `width` wide (glyphs in visual order)
/// into `max_width`, reserving `ellipsis` for the cut marker. A cut never
/// splits a cluster.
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
        let start = match cluster {
            Some((byte, left)) if byte == glyph.cluster => (byte, left),
            Some(_) => {
                first_cluster = false;
                (glyph.cluster, glyph.left)
            }
            None => (glyph.cluster, glyph.left),
        };
        cluster = Some(start);
        if glyph.right > budget {
            return if first_cluster {
                LabelFit::Hidden
            } else {
                LabelFit::Truncated {
                    end: start.0,
                    width: start.1,
                }
            };
        }
    }
    LabelFit::Whole
}

/// A measured label: how it fits and how wide it draws, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FittedText {
    pub fit: LabelFit,
    pub width: f64,
}

/// Measures `text` at the current `draw_text` style and fits it into
/// `max_width` screen pixels. Layouts come from the font layout cache, so a
/// steady frame does not allocate.
pub(super) fn measure(
    draw_text: &DrawText,
    cx: &mut Cx2d,
    text: &str,
    max_width: f64,
) -> FittedText {
    let scale = draw_text.font_scale.max(0.0001);
    let laid = draw_text.layout(cx, 0.0, 0.0, None, false, Align::default(), text);
    let full = laid.size_in_lpxs.width;
    let max = f32_of(max_width) / scale;
    if full <= max {
        return FittedText {
            fit: LabelFit::Whole,
            width: f64::from(full * scale),
        };
    }
    let ellipsis = draw_text
        .layout(cx, 0.0, 0.0, None, false, Align::default(), ELLIPSIS)
        .size_in_lpxs
        .width;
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
    }
}

/// Draws a label measured by [`measure`] at `pos`.
pub(super) fn draw(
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

    /// Fixed-advance glyph run for an ASCII label.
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
        // 139px leaves room for 23 whole 6px glyphs before the ellipsis.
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
        // "ab" then one cluster at byte 2 shaped as two glyphs, then "d".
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
}
