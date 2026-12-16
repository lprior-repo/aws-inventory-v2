use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // One result row: a flat, left-aligned button. The app paints the highlighted
    // row and hides the rows past the end of the results.
    mod.widgets.PaletteRow = mod.widgets.InspectorAction{
        width: Fill height: 34
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
        draw_bg +: {
            color: mod.tokens.surface
            color_hover: mod.tokens.surface_hover
            color_down: mod.tokens.surface_selected
            border_color: mod.tokens.border_subtle
            border_color_hover: mod.tokens.selection
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.text_secondary
            color_hover: mod.tokens.text
            max_lines: 1
            text_overflow: Ellipsis
        }
    }

    let PaletteCard = RoundedView{
        width: 560 height: Fit
        flow: Down spacing: 6
        padding: Inset{left: 12 right: 12 top: 12 bottom: 10}
        draw_bg +: {
            color: mod.tokens.surface
            border_color: mod.tokens.border_strong
            border_size: 1.0
            border_radius: 12.0
        }
        palette_input := mod.widgets.FilterInput{width: Fill height: 36 empty_text: "Run a command or find a resource"}
        palette_row_0 := mod.widgets.PaletteRow{}
        palette_row_1 := mod.widgets.PaletteRow{}
        palette_row_2 := mod.widgets.PaletteRow{}
        palette_row_3 := mod.widgets.PaletteRow{}
        palette_row_4 := mod.widgets.PaletteRow{}
        palette_row_5 := mod.widgets.PaletteRow{}
        palette_row_6 := mod.widgets.PaletteRow{}
        palette_row_7 := mod.widgets.PaletteRow{}
        palette_hint := Label{
            width: Fill height: Fit
            padding: Inset{left: 4 right: 4 top: 2 bottom: 0}
            draw_text.color: mod.tokens.text_subtle
            draw_text.text_style: theme.font_body_s
        }
    }

    // A modal over the whole window, so the palette floats above every view and
    // takes no room in the layout. Escape and a press on the dimmed ground close it.
    mod.widgets.CommandPalette = mod.widgets.Modal{
        fade_ms: 120
        bg_view +: {draw_bg +: {color: mod.tokens.scrim}}
        content: PaletteCard
    }
}
