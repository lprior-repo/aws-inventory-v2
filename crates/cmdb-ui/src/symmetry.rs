use makepad_widgets::{ScriptMod, ScriptValue, ScriptVm};

pub const BASE: f64 = 4.0;
pub const PAGE_PADDING: f64 = 24.0;
pub const SECTION_GAP: f64 = 16.0;
pub const HEADER_HEIGHT: f64 = 40.0;
pub const ROW_HEIGHT: f64 = 32.0;
pub const CARD_PADDING: f64 = 20.0;
pub const CARD_GAP: f64 = 16.0;
pub const FIGURE_HEIGHT: f64 = 88.0;
pub const FIGURE_VALUE_SIZE: f64 = 19.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Space {
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
    Xxxl,
}

impl Space {
    #[must_use]
    pub fn value(self) -> f64 {
        match self {
            Self::Xs => 4.0,
            Self::Sm => 8.0,
            Self::Md => 12.0,
            Self::Lg => 16.0,
            Self::Xl => 24.0,
            Self::Xxl => 32.0,
            Self::Xxxl => 48.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TypeScale {
    Display,
    Title,
    Headline,
    Body,
    BodySmall,
    Label,
    Caption,
}

impl TypeScale {
    #[must_use]
    pub fn size(self) -> f64 {
        match self {
            Self::Display => 26.0,
            Self::Title => 20.0,
            Self::Headline => 17.0,
            Self::Body => 16.0,
            Self::BodySmall => 14.0,
            Self::Label => 13.0,
            Self::Caption => 12.0,
        }
    }
}

pub struct SymLayout;

impl SymLayout {
    #[must_use]
    pub fn page_padding() -> f64 {
        PAGE_PADDING
    }

    #[must_use]
    pub fn section_gap() -> f64 {
        SECTION_GAP
    }

    #[must_use]
    pub fn header_height() -> f64 {
        HEADER_HEIGHT
    }

    #[must_use]
    pub fn row_height() -> f64 {
        ROW_HEIGHT
    }

    #[must_use]
    pub fn card_padding() -> f64 {
        CARD_PADDING
    }

    #[must_use]
    pub fn card_gap() -> f64 {
        CARD_GAP
    }

    #[must_use]
    pub fn figure_height() -> f64 {
        FIGURE_HEIGHT
    }

    #[must_use]
    pub fn figure_value_size() -> f64 {
        FIGURE_VALUE_SIZE
    }

    #[must_use]
    pub fn on_grid(value: f64) -> bool {
        (value / BASE).fract() == 0.0
    }

    #[must_use]
    pub fn page_inset() -> (f64, f64) {
        (PAGE_PADDING, PAGE_PADDING)
    }

    #[must_use]
    pub fn symmetric(left: f64, right: f64) -> bool {
        left == right
    }

    #[must_use]
    pub fn stack_gap() -> f64 {
        SECTION_GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_scale_is_on_the_four_point_grid_and_grows() {
        let mut previous = 0.0;
        for space in [
            Space::Xs,
            Space::Sm,
            Space::Md,
            Space::Lg,
            Space::Xl,
            Space::Xxl,
            Space::Xxxl,
        ] {
            assert!(space.value() > previous);
            assert!(SymLayout::on_grid(space.value()));
            previous = space.value();
        }
    }

    #[test]
    fn type_scale_shrinks_from_display_to_caption() {
        let mut previous = f64::MAX;
        for scale in [
            TypeScale::Display,
            TypeScale::Title,
            TypeScale::Headline,
            TypeScale::Body,
            TypeScale::BodySmall,
            TypeScale::Label,
            TypeScale::Caption,
        ] {
            assert!(scale.size() < previous);
            previous = scale.size();
        }
    }

    #[test]
    fn page_and_section_layout_use_the_shared_scale() {
        assert_eq!(SymLayout::page_padding(), 24.0);
        assert_eq!(SymLayout::section_gap(), 16.0);
        assert_eq!(SymLayout::header_height(), 40.0);
        assert_eq!(SymLayout::row_height(), 32.0);
        assert_eq!(SymLayout::card_padding(), 20.0);
        assert_eq!(SymLayout::card_gap(), 16.0);
        assert_eq!(SymLayout::figure_height(), 88.0);
        assert_eq!(SymLayout::figure_value_size(), 19.0);
    }

    #[test]
    fn page_inset_is_symmetric() {
        let (left, right) = SymLayout::page_inset();
        assert!(SymLayout::symmetric(left, right));
        assert_eq!(left, PAGE_PADDING);
    }
}

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.tokens = {
        bg: #071522
        surface: #0b1d2b
        surface_raised: #122e3d
        surface_hover: #244150
        surface_selected: #245d69
        surface_muted: #56717d
        scrim: #0000008c
        transparent: #00000000
        border: #25414d
        border_strong: #315968
        border_subtle: #0b1d29
        border_hover: #9fc3cb
        text_strong: #ffffff
        text: #eaf5f5
        text_secondary: #c1d0dc
        text_muted: #a6b8c8
        text_subtle: #8ca4ad
        text_faint: #78919a
        text_link: #67d7c9
        text_bright: #d8e3e8
        radius_s: 6.0
        radius_m: 10.0
        radius_l: 12.0
        accent: #55d9cb
        accent_strong: #71dcdb
        selection: #42d6c4
        warning: #e6c48f
        info: #9acaff
        success: #a4e3dc
        danger: #ff7a90
        hue_1: #55d9cb
        hue_2: #f0b429
        hue_3: #c792ea
        hue_4: #ff7a90
        hue_5: #7bd88f
        hue_6: #ffa261
        hue_7: #9aa7ff
        hue_neutral: #7d8696
    }

    mod.widgets.SymPage = View{
        width: Fill height: Fill
        flow: Down spacing: 16
        padding: Inset{left: 24 right: 24 top: 16 bottom: 24}
        draw_bg.color: mod.tokens.bg
    }

    mod.widgets.SymToolbar = View{
        width: Fill height: Fit
        flow: Right spacing: 16
        align: Align{y: 0.5}
        padding: Inset{left: 24 right: 24 top: 16 bottom: 12}
    }

    mod.widgets.SymHeader = View{
        width: Fill height: 40
        flow: Right spacing: 16
        align: Align{y: 0.5}
    }

    mod.widgets.SymTitle = Label{
        width: Fit height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_title_m
    }

    mod.widgets.SymSection = View{
        width: Fill height: Fit
        flow: Down spacing: 16
    }

    mod.widgets.SymStack = View{
        width: Fill height: Fill
        flow: Down spacing: 16
        padding: Inset{left: 24 right: 24 top: 16 bottom: 24}
        draw_bg.color: mod.tokens.bg
    }

    mod.widgets.SymCard = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 16
        padding: Inset{left: 20 right: 20 top: 18 bottom: 18}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: mod.tokens.radius_m
    }

    mod.widgets.SymRow = View{
        width: Fill height: Fit
        flow: Right spacing: 16
        align: Align{y: 0.5}
    }

    mod.widgets.SymColumn = View{
        width: Fill height: Fit
        flow: Down spacing: 8
    }

    mod.widgets.SymFigure = RoundedView{
        width: Fill height: 88
        flow: Down spacing: 8
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 20 right: 20 top: 0 bottom: 0}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: mod.tokens.radius_m
    }

    mod.widgets.SymFigureValue = Label{
        width: Fill height: Fit padding: 0 max_lines: 1
        text: "—"
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold{font_size: 19}
    }

    mod.widgets.SymLabel = Label{
        height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.SymBody = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_m
    }

    mod.widgets.SymCaption = Label{
        width: Fit height: Fit padding: 0 max_lines: 1
        draw_text.color: mod.tokens.text_subtle
        draw_text.text_style: theme.font_body_s
    }

    mod.widgets.SymFieldKey = Label{
        height: Fit padding: 0
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.SymFieldValue = Label{
        width: Fill height: Fit padding: 0
        max_lines: 1
        text_overflow: Ellipsis
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_s
    }

    mod.widgets.SymFieldCode = mod.widgets.SymFieldValue{
        draw_text.text_style: theme.font_code
    }

    mod.widgets.SymFieldText = Label{
        width: Fill height: Fit padding: 0
        max_lines: 1
        text_overflow: Ellipsis
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_s
    }

    mod.widgets.SymTab = ButtonFlatter{
        height: 32
        margin: 0
        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
    }

    mod.widgets.SymButton = ButtonFlatter{
        height: 32
        margin: 0
        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
        draw_bg +: {
            color: mod.tokens.surface_raised
            color_hover: mod.tokens.surface_hover
            color_down: mod.tokens.surface_selected
            border_color: mod.tokens.border
            border_color_hover: mod.tokens.border_strong
            border_color_down: mod.tokens.accent
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.text_secondary
            color_hover: mod.tokens.text
            color_down: mod.tokens.text_strong
            text_style: theme.font_body_m
        }
    }

    mod.widgets.SymNote = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_body_s
    }

    mod.widgets.SymCell = Label{
        width: Fill height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_m
    }

    mod.widgets.SymHead = ButtonFlatter{
        width: Fill height: 32 margin: 0 padding: 0
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_bold
    }

    mod.widgets.SymGrid = View{
        width: Fill height: Fit
        flow: Right spacing: 16
        align: Align{y: 0.5}
    }

    mod.widgets.SymFigureKey = Label{
        height: Fit padding: 0
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }
}
