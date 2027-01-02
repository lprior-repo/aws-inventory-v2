use super::CostPanel;
use makepad_widgets::{ScriptApply, ScriptMod, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Note = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_body_s
    }
    let Cell = Label{
        width: Fill height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_body_m
    }
    let CostTab = mod.widgets.ViewTab{height: 32 margin: 0 padding: Inset{left: 14 right: 14 top: 0 bottom: 0} text: ""}
    let CostLine = RoundedView{
        width: Fill height: Fit flow: Right spacing: 18
        padding: Inset{left: 20 right: 20 top: 11 bottom: 11}
        align: Align{y: 0.5}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: theme.radius_s
        View{
            width: 320 height: Fit flow: Down spacing: 3
            cost_title := Cell{draw_text.text_style: theme.font_bold}
            cost_area := Note{padding: 0}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 3
            cost_resource := Cell{visible: false draw_text.color: mod.tokens.text_bright}
            cost_detail := Note{padding: 0}
        }
        cost_finding_tail := View{
            width: Fit height: 32 flow: Right spacing: 18 align: Align{y: 0.5}
            cost_amount := Cell{width: 150 align: Align{x: 1.0} draw_text.color: mod.tokens.accent}
            View{
                width: 122 height: 32
                view_cost_resource := mod.widgets.InspectorAction{visible: false width: 122 height: 32 margin: 0 text: "View resource"}
            }
        }
    }

    mod.widgets.CostPanelBase = #(CostPanel::register_widget(vm))
    mod.widgets.CostPanel = set_type_default() do mod.widgets.CostPanelBase{
        width: Fill height: Fill flow: Down spacing: 16
        padding: Inset{left: 24 right: 24 top: 16 bottom: 24}
        draw_bg.color: mod.tokens.bg
        mod.widgets.ScreenHeader{mod.widgets.ScreenTitle{text: "Cost"}}
        View{
            width: Fill height: Fit flow: Right spacing: 16
            mod.widgets.Figure{mod.widgets.FieldKey{text: "POSSIBLE SAVINGS"} cost_savings := mod.widgets.FigureValue{draw_text.color: mod.tokens.accent}}
            mod.widgets.Figure{mod.widgets.FieldKey{text: "FINDINGS"} cost_finding_count := mod.widgets.FigureValue{}}
            mod.widgets.Figure{mod.widgets.FieldKey{text: "CHECKS RUN"} cost_checks_run := mod.widgets.FigureValue{}}
        }
        View{
            width: Fill height: 32 flow: Right spacing: 8 align: Align{y: 0.5}
            cost_findings := CostTab{}
            cost_passed := CostTab{}
            cost_not_assessed := CostTab{}
            Filler{}
            find_cost_check := mod.widgets.FilterInput{width: 320 height: 32 empty_text: "Search checks"}
        }
        cost_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 160}
        cost_table := View{
            width: Fill height: Fill flow: Down
            cost_list := PortalList{
                width: Fill height: Fill spacing: 4
                scroll_bar: ScrollBar{}
                CostRow := CachedView{CostLine{}}
            }
        }
    }
}
