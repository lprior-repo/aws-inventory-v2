use makepad_widgets::{ScriptMod, ScriptValue, ScriptVm};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.PaletteRow = mod.widgets.InspectorAction{
        width: Fill height: 34
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 38 right: 84 top: 0 bottom: 0}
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

    let PaletteSlot = View{
        width: Fill height: 34
        flow: Overlay
        align: Align{x: 0.0 y: 0.5}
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
        palette_heading := Label{width: Fill height: Fit text: "Commands and resources" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
        palette_input := mod.widgets.FilterInput{width: Fill height: 36 empty_text: "Type to search"}

        palette_slot_0 := PaletteSlot{
            palette_row_0 := mod.widgets.PaletteRow{}
            palette_row_0_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_0_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_0_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_1 := PaletteSlot{
            palette_row_1 := mod.widgets.PaletteRow{}
            palette_row_1_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_1_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_1_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_2 := PaletteSlot{
            palette_row_2 := mod.widgets.PaletteRow{}
            palette_row_2_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_2_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_2_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_3 := PaletteSlot{
            palette_row_3 := mod.widgets.PaletteRow{}
            palette_row_3_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_3_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_3_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_4 := PaletteSlot{
            palette_row_4 := mod.widgets.PaletteRow{}
            palette_row_4_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_4_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_4_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_5 := PaletteSlot{
            palette_row_5 := mod.widgets.PaletteRow{}
            palette_row_5_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_5_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_5_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_6 := PaletteSlot{
            palette_row_6 := mod.widgets.PaletteRow{}
            palette_row_6_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_6_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_6_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        palette_slot_7 := PaletteSlot{
            palette_row_7 := mod.widgets.PaletteRow{}
            palette_row_7_action := mod.widgets.IconBolt{margin: Inset{left: 13}}
            palette_row_7_resource := mod.widgets.IconCube{margin: Inset{left: 13}}
            View{
                width: Fill height: Fill flow: Right align: Align{x: 1.0 y: 0.5} padding: Inset{right: 13}
                palette_row_7_category := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y:0.5}
            palette_hint := Label{
                width: Fill height: Fit
                padding: Inset{left: 4 right: 4 top: 2 bottom: 0}
                draw_text.color: mod.tokens.text_subtle
                draw_text.text_style: theme.font_body_s
            }
            palette_prev := ViewTab{visible:false text:"Previous"}
            palette_next := ViewTab{visible:false text:"Next"}
        }
    }

    mod.widgets.CommandPalette = mod.widgets.Modal{
        fade_ms: 120
        bg_view +: {draw_bg +: {color: mod.tokens.scrim}}
        content: PaletteCard
    }
}
