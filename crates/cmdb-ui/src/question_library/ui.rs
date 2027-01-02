use super::QuestionPanel;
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
    let QuestionTab = mod.widgets.ViewTab{height: 32 margin: 0 padding: Inset{left: 14 right: 14 top: 0 bottom: 0} text: ""}
    let QuestionLine = RoundedView{
        width: Fill height: Fit flow: Right spacing: 18
        padding: Inset{left: 20 right: 20 top: 11 bottom: 11}
        align: Align{y: 0.5}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: theme.radius_s
        View{
            width: 320 height: Fit flow: Down spacing: 3
            question_title := Cell{draw_text.text_style: theme.font_bold}
            question_subject := Cell{draw_text.color: mod.tokens.text_secondary}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 3
            question_id := Cell{draw_text.color: mod.tokens.accent}
            question_state := Cell{}
        }
        question_rows_count := Cell{width: 120 align: Align{x: 1.0}}
        question_open := mod.widgets.InspectorAction{width: 120 height: 32 text: "Open"}
    }

    mod.widgets.QuestionPanelBase = #(QuestionPanel::register_widget(vm))
    mod.widgets.QuestionPanel = set_type_default() do mod.widgets.QuestionPanelBase{
        width: Fill height: Fill flow: Down spacing: 16
        padding: Inset{left: 24 right: 24 top: 16 bottom: 24}
        draw_bg.color: mod.tokens.bg
        mod.widgets.ScreenHeader{mod.widgets.ScreenTitle{text: "Questions"}}
        View{
            width: Fill height: Fit flow: Right spacing: 16
            mod.widgets.Figure{mod.widgets.FieldKey{text: "QUESTIONS"} question_total := mod.widgets.FigureValue{}}
            mod.widgets.Figure{mod.widgets.FieldKey{text: "ANSWERED"} question_answered_count := mod.widgets.FigureValue{}}
            mod.widgets.Figure{mod.widgets.FieldKey{text: "ROWS"} question_rows := mod.widgets.FigureValue{}}
        }
        View{
            width: Fill height: 32 flow: Right spacing: 8 align: Align{y: 0.5}
            question_all := QuestionTab{}
            question_answered := QuestionTab{}
            question_not_assessed := QuestionTab{}
            question_failed := QuestionTab{}
            Filler{}
            find_question := mod.widgets.FilterInput{width: 320 height: 32 empty_text: "Search questions"}
        }
        question_empty := Note{visible: false align: Align{x: 0.5 y: 0.5} height: 160}
        question_detail := Note{visible: false width: Fill height: Fit}
        question_table := View{
            width: Fill height: Fill flow: Down
            question_list := PortalList{
                width: Fill height: Fill spacing: 4
                scroll_bar: ScrollBar{}
                QuestionRow := CachedView{QuestionLine{}}
            }
        }
    }
}
