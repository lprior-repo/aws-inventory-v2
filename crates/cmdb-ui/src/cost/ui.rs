use super::CostPanel;
use makepad_widgets::{ScriptApply, ScriptMod, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Note = mod.widgets.SymNote{}
    let Cell = mod.widgets.SymCell{}
    let CostTab = mod.widgets.ViewTab{height: 32 margin: 0 padding: Inset{left: 14 right: 14 top: 0 bottom: 0} text: ""}
    let CostLine = mod.widgets.SymRow{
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
        cost_finding_tail := mod.widgets.SymRow{
            width: Fit height: 32
            cost_amount := Cell{width: 150 align: Align{x: 1.0} draw_text.color: mod.tokens.accent}
            View{
                width: 122 height: 32
                view_cost_resource := mod.widgets.InspectorAction{visible: false width: 122 height: 32 margin: 0 text: "View resource"}
            }
        }
    }

    mod.widgets.CostPanelBase = #(CostPanel::register_widget(vm))
    mod.widgets.CostPanel = set_type_default() do mod.widgets.CostPanelBase{
        mod.widgets.SymPage{
        mod.widgets.SymHeader{mod.widgets.SymTitle{text: "Cost"}}
        mod.widgets.SymGrid{
            mod.widgets.SymFigure{mod.widgets.SymFigureKey{text: "POSSIBLE SAVINGS"} cost_savings := mod.widgets.SymFigureValue{draw_text.color: mod.tokens.accent}}
            mod.widgets.SymFigure{mod.widgets.SymFigureKey{text: "FINDINGS"} cost_finding_count := mod.widgets.SymFigureValue{}}
            mod.widgets.SymFigure{mod.widgets.SymFigureKey{text: "CHECKS RUN"} cost_checks_run := mod.widgets.SymFigureValue{}}
        }
        View{
            width: Fill height: 32 flow: Right spacing: 8 align: Align{y: 0.5}
            cost_findings := CostTab{}
            cost_passed := CostTab{}
            cost_not_assessed := CostTab{}
            Filler{}
            find_cost_check := mod.widgets.FilterInput{width: 320 height: 32 empty_text: "Search checks"}
        }
        cost_empty_box := View{
            width: Fill height: 160 visible: false flow: Down spacing: 12 align: Align{x: 0.5 y: 0.5}
            cost_empty := Note{width: Fill height: Fit align: Align{x: 0.5 y: 0.5}}
            cost_empty_action := mod.widgets.InspectorAction{visible: false height: 32 text: "Open Not checked"}
        }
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
}
