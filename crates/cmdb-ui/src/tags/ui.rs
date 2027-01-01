use super::TagsPanel;
use makepad_widgets::{ScriptApply, ScriptMod, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Note = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_body_s
    }
    let TagColumn = ButtonFlatter{
        width: Fill height: 32 margin: 0 padding: 0
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_bold
    }
    let Cell = Label{
        width: Fill height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_m
    }
    let RowLayout = RoundedView{
        width: Fill height: Fit flow: Right spacing: 18
        padding: Inset{left: 16 right: 20 top: 9 bottom: 9}
        align: Align{y: 0.5}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: theme.radius_s
    }
    let TagLine = RowLayout{
        tag_name := Cell{draw_text.text_style: theme.font_bold}
        View{
            width: Fill height: Fit flow: Down
            tag_value := Cell{draw_text.color: mod.tokens.text_bright}
            tag_blank := RoundedView{
                width: Fit height: Fit padding: Inset{left: 8 right: 8 top: 4 bottom: 4}
                draw_bg.color: mod.tokens.surface_raised
                draw_bg.border_radius: theme.radius_s
                Note{width: Fit text: "No value"}
            }
        }
        View{width: 110 height: Fit align: Align{x: 1.0 y: 0.5}
            tag_count := Cell{width: Fit draw_text.color: mod.tokens.accent draw_text.text_style: theme.font_bold}
        }
        view_tag_resources := mod.widgets.InspectorAction{width: 132 height: 30 margin: 0 text: "View resources"}
    }

    mod.widgets.TagsPanelBase = #(TagsPanel::register_widget(vm))
    mod.widgets.TagsPanel = set_type_default() do mod.widgets.TagsPanelBase{
        width: Fill height: Fill flow: Down spacing: 12
        padding: Inset{left: 24 right: 24 top: 16 bottom: 16}
        draw_bg.color: mod.tokens.bg
        View{
            width: Fill height: Fit flow: Right spacing: 16 align: Align{y: 0.5}
            Label{width: Fit height: Fit text: "Tags" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_title_m}
            tags_summary := Note{text: ""}
            tags_show_all := mod.widgets.InspectorAction{visible: false height: 30 text: "Show all resources"}
        }
        Note{text: "Tags are labels on resources. Search by name, value or both. Choose View resources to see each match in Inventory."}
        View{
            width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
            find_tag_name := mod.widgets.FilterInput{width: Fill height: 36 empty_text: "Find a tag name"}
            find_tag_value := mod.widgets.FilterInput{width: Fill height: 36 empty_text: "Find a value"}
            tags_blank := mod.widgets.RailCheck{width: Fit text: "No value"}
            tags_clear := mod.widgets.InspectorAction{height: 34 text: "Clear search"}
        }
        View{
            width: Fill height: Fit flow: Right align: Align{y: 0.5} spacing: 10
            tags_results := Note{draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
            tags_enter_hint := Note{width: Fit text: "Enter opens the first match"}
        }
        tags_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 100}
        tags_table := View{
            width: Fill height: Fill flow: Down spacing: 10
            RowLayout{
                padding: Inset{left: 16 right: 20 top: 2 bottom: 2}
                draw_bg.color: mod.tokens.surface_raised
                tags_by_name := TagColumn{text: "Tag name"}
                tags_by_value := TagColumn{text: "Value"}
                tags_by_count := TagColumn{width: 110 label_align: Align{x: 1.0 y: 0.5} text: "Resources"}
                View{width: 132 height: 1}
            }
            tag_list := PortalList{
                width: Fill height: Fill spacing: 4
                scroll_bar: ScrollBar{}
                TagRow := CachedView{TagLine{}}
            }
        }
    }
}
