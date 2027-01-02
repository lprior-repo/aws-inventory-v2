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
    let Status = Label{
        width: Fit height: Fit padding: 0 visible: false
        draw_text.text_style: theme.font_bold
    }
    let CostLine = RoundedView{
        width: Fill height: Fit flow: Right spacing: 18
        padding: Inset{left: 16 right: 20 top: 9 bottom: 9}
        align: Align{y: 0.5}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: theme.radius_s
        View{
            width: 92 height: Fit
            cost_state_finding := Status{text: "Finding" draw_text.color: mod.tokens.warning}
            cost_state_clear := Status{text: "No finding" draw_text.color: mod.tokens.text}
            cost_state_missing := Status{text: "Not checked" draw_text.color: mod.tokens.text_muted}
        }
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
        cost_amount := Cell{width: 130 align: Align{x: 1.0} draw_text.color: mod.tokens.accent}
        View{
            width: 122 height: 30
            view_cost_resource := mod.widgets.InspectorAction{visible: false width: 122 height: 30 margin: 0 text: "View resource"}
        }
    }

    mod.widgets.CostPanelBase = #(CostPanel::register_widget(vm))
    mod.widgets.CostPanel = set_type_default() do mod.widgets.CostPanelBase{
        width: Fill height: Fill flow: Down spacing: 12
        padding: Inset{left: 24 right: 24 top: 16 bottom: 16}
        draw_bg.color: mod.tokens.bg
        View{
            width: Fill height: Fit flow: Right spacing: 16 align: Align{y: 0.5}
            Label{width: Fit height: Fit text: "Cost" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_title_m}
            cost_summary := Note{text: ""}
        }
        Note{text: "Checks for resources you may be paying for without using. Not checked means the data is missing, not that the resource is fine."}
        View{
            width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
            find_cost_check := mod.widgets.FilterInput{width: Fill height: 36 empty_text: "Find a check, service or resource"}
            cost_findings := mod.widgets.RailCheck{width: Fit text: "Finding"}
            cost_clear := mod.widgets.RailCheck{width: Fit text: "No finding"}
            cost_not_assessed := mod.widgets.RailCheck{width: Fit text: "Not checked"}
            cost_clear_search := mod.widgets.InspectorAction{height: 34 text: "Clear search"}
        }
        cost_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 100}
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
