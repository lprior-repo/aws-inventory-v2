use super::CostRunnersPanel;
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
    let CostRunnersLine = RoundedView{
        width: Fill height: Fit flow: Down spacing: 4
        padding: Inset{left: 20 right: 20 top: 11 bottom: 11}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: theme.radius_s
        View{
            width: Fill height: Fit flow: Right spacing: 18
            cost_runners_title := Cell{draw_text.text_style: theme.font_bold}
            cost_runners_status := Cell{draw_text.color: mod.tokens.accent}
        }
        cost_runners_detail := Note{padding: 0}
    }

    mod.widgets.CostRunnersPanelBase = #(CostRunnersPanel::register_widget(vm))
    mod.widgets.CostRunnersPanel = set_type_default() do mod.widgets.CostRunnersPanelBase{
        width: Fill height: Fill flow: Down spacing: 16
        padding: Inset{left: 24 right: 24 top: 16 bottom: 24}
        draw_bg.color: mod.tokens.bg
        mod.widgets.ScreenHeader{mod.widgets.ScreenTitle{text: "Cost Runners"}}
        View{
            width: Fill height: Fit flow: Right spacing: 16
            mod.widgets.Figure{mod.widgets.FieldKey{text: "SUMMARY"} cost_runners_summary := mod.widgets.FigureValue{}}
        }
        cost_runners_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 160}
        cost_runners_table := View{
            width: Fill height: Fill flow: Down
            cost_runners_list := PortalList{
                width: Fill height: Fill spacing: 4
                scroll_bar: ScrollBar{}
                CostRunnersRow := CachedView{CostRunnersLine{}}
            }
        }
    }
}
