use super::TagsPanel;
use makepad_widgets::{ScriptApply, ScriptMod, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Note = mod.widgets.SymNote{}
    let TagColumn = mod.widgets.SymHead{}
    let Cell = mod.widgets.SymCell{}
    let RowLayout = mod.widgets.SymRow{
        padding: Inset{left: 20 right: 20 top: 9 bottom: 9}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: 6.0
    }
    let TagLine = RowLayout{
        tag_name := Cell{draw_text.text_style: theme.font_bold}
        mod.widgets.SymColumn{
            tag_value := Cell{draw_text.color: mod.tokens.text_bright}
            tag_blank := RoundedView{
                width: Fit height: Fit padding: Inset{left: 8 right: 8 top: 4 bottom: 4}
                draw_bg.color: mod.tokens.surface_raised
                draw_bg.border_radius: 6.0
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
        mod.widgets.SymPage{
        mod.widgets.SymHeader{
            mod.widgets.SymTitle{text: "Tags"}
            tags_summary := Note{text: ""}
            tags_show_all := mod.widgets.InspectorAction{visible: false height: 32 text: "Show all resources"}
        }
        tags_unsourced := Note{width: Fill height: Fit visible: false text: "" draw_text.color: mod.tokens.warning}
        mod.widgets.SymToolbar{
            padding: Inset{left: 0 right: 0 top: 16 bottom: 12}
            find_tag_name := mod.widgets.FilterInput{width: Fill height: 32 empty_text: "Find a tag name"}
            find_tag_value := mod.widgets.FilterInput{width: Fill height: 32 empty_text: "Find a value"}
            tags_blank := mod.widgets.RailCheck{width: Fit text: "No value"}
            tags_clear := mod.widgets.InspectorAction{height: 32 text: "Clear search"}
        }
        tags_results := Note{padding: 0}
        tags_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 100}
        tags_table := mod.widgets.SymSection{
            height: Fill
            padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
            RowLayout{
                padding: Inset{left: 0 right: 0 top: 2 bottom: 2}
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
}
